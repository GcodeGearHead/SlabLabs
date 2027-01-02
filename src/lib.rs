//! SlabLabs slicing and export.
//!
//! It asks SolidCraft to section the selected solid or mesh with exact plane
//! intersections, exports each section as millimetre DXF, then writes the
//! selected DXF outputs into the install-approved `exports` folder. Preview
//! geometry is created on SolidCraft's scratch design and discarded by the
//! host; a successful run keeps generated features in an output component.

wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, files};
use exports::craft::plugin::entry::Guest;
use serde_json::{Value, json};

#[derive(Clone)]
struct DxfEntity {
    kind: String,
    layer: String,
    pairs: Vec<(i32, String)>,
}

#[derive(Clone)]
struct DxfPart {
    slice: usize,
    label: String,
    entities: Vec<DxfEntity>,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

#[derive(Clone)]
struct BoundarySegment {
    a: [f64; 2],
    b: [f64; 2],
}

#[derive(Clone)]
struct SliceProfile {
    segments: Vec<BoundarySegment>,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

struct DowelIsland {
    slice_index: usize,
    slice_number: usize,
    island_number: usize,
    names: Vec<String>,
    profile: SliceProfile,
}
struct DowelPlan {
    center: [f64; 2],
    island_indices: Vec<usize>,
}
struct DowelPlacement {
    plans: Vec<DowelPlan>,
    unconnected_islands: Vec<usize>,
    insufficient_islands: Vec<usize>,
}

#[derive(Clone)]
struct Placement {
    part: DxfPart,
    x: f64,
    y: f64,
    rotate: bool,
}

#[derive(Clone, Default)]
struct PackSheet {
    placements: Vec<Placement>,
    row_x: f64,
    row_y: f64,
    row_h: f64,
}

mod assembly;
mod curved;
mod folded;
mod interlock;
mod positioning;
mod profiles;
mod radial;
mod regeneration;
mod sheet_export;
mod subdivision;

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "stack" => profiles::execute(&params),
            _ => Err(invalid("entry", format!("unknown entry `{entry}`"))),
        }
    }
}

impl exports::craft::plugin::dialog_provider::Guest for Plugin {
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        if entry != "stack" {
            return Ok("{}".into());
        }
        let Ok(mut values) = serde_json::from_str::<Value>(&values) else {
            return Ok("{}".into());
        };
        HOST_CALLS.set(0);
        let mut patches = serde_json::Map::new();
        const ASSEMBLY_PREVIEW_NOTE: &str = "NOTE: Assembly previews can take a moment. Wait for the preview to finish before changing steps.";
        patches.insert(
            "assembly_step".into(),
            json!({"hint": ASSEMBLY_PREVIEW_NOTE}),
        );
        patches.insert("review_revision".into(), json!({"visible":false}));
        patches.insert("split_scope".into(), json!({"visible":false}));
        patches.insert("inspect_joint_scope".into(), json!({"visible":false}));
        patches.insert("acknowledge_warnings".into(),json!({"enabled":false,"hint":"Select a valid body and file output to review warnings."}));
        regeneration::defaults(&mut patches);
        let profile_only = profiles::dialog(&mut values, &mut patches);
        profiles::slice_mode_dialog(&mut values, &mut patches);
        if profile_only {
            return Ok(Value::Object(patches).to_string());
        }
        if folded::active(&values) {
            if let Err(error) = folded::dialog(&mut values, &mut patches) {
                patches.entry("folded_cut_edges").or_insert(json!({}))["hint"] =
                    json!(plugin_error_message(&error));
            }
            return Ok(Value::Object(patches).to_string());
        }
        let radial_mode = radial::active(&values);
        let curved_mode = curved::active(&values);
        let standard_mode = !radial_mode && !curved_mode;
        let split_active = values["sheet_sizing"] == "Fixed" && values["split_parts"] == true;
        let joint = values["split_joint"].as_str().unwrap_or("Automatic");
        let advanced = values["split_advanced"] == true;
        for key in [
            "split_direction",
            "split_joint",
            "split_advanced",
            "split_seam",
            "split_override",
            "split_details",
            "split_max_pieces",
            "split_finger_width_mm",
            "split_finger_depth_mm",
            "split_puzzle_head_mm",
            "split_puzzle_neck_mm",
            "split_puzzle_reach_mm",
            "split_alignment_arrows",
        ] {
            let show = if key.starts_with("split_finger") {
                advanced && matches!(joint, "Finger" | "Automatic")
            } else if key.starts_with("split_puzzle") {
                advanced && matches!(joint, "Puzzle" | "Automatic")
            } else if key == "split_alignment_arrows" {
                matches!(joint, "Butt" | "Automatic") || values["split_override"] == "Butt"
            } else if key == "split_max_pieces" {
                advanced
            } else {
                true
            };
            patches.entry(key.to_string()).or_insert(json!({}))["visible"] =
                json!(split_active && show);
        }
        if split_active {
            patches.entry("split_joint").or_insert(json!({}))["hint"] = json!(match joint {
                "Butt" =>
                    "Straight edge-to-edge joint. Stock determines piece sizes. Bonding or support may be required.",
                "Finger" =>
                    "Alternating tabs. Width and depth default to twice the material thickness.",
                "Puzzle" =>
                    "Rounded tabs seat perpendicular to the face. The neck must be narrower than the head.",
                _ =>
                    "Uses material category and feasible joint sizes. Select a joint to require it.",
            });
        }
        let loaded = if values.get("active_material").is_some()
            || values.get("active_stock").is_some()
            || values.get("active_preset").is_some()
        {
            Some(patches.clone())
        } else {
            None
        };
        for key in [
            "spacing_auto_reference_mm",
            "set2_spacing_auto_reference_mm",
        ] {
            patches.entry(key).or_insert(json!({}))["visible"] = json!(false);
        }
        let second_enabled = standard_mode
            && values
                .get("set2_enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        for key in [
            "set2_distribution",
            "set2_slice_count",
            "set2_spacing_mm",
            "set2_rotation_x_deg",
            "set2_rotation_y_deg",
            "set2_rotation_z_deg",
            "set2_spacing_auto_reference_mm",
        ] {
            let active = match key {
                "set2_slice_count" => values["set2_distribution"] == "count",
                "set2_spacing_mm" => values["set2_distribution"] != "count",
                "set2_spacing_auto_reference_mm" => false,
                _ => true,
            };
            patches.entry(key).or_insert(json!({}))["visible"] = json!(second_enabled && active);
        }
        let omit_b = patches.entry("omit_slices_b").or_insert(json!({}));
        omit_b["visible"] = json!(second_enabled);
        omit_b["hint"] = json!("Optional 1-based slice numbers or ranges, for example 2,5-7.");
        patches.entry("omit_slices_a").or_insert(json!({}))["hint"] =
            json!("Optional 1-based slice numbers or ranges, for example 2,5-7.");
        let dowels_enabled = standard_mode
            && !second_enabled
            && values
                .get("connect_slices")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        patches.insert(
            "assembly_interlock_status".into(),
            json!({"visible":standard_mode,"enabled": false, "hint": "Select a body to estimate joint walls or stacked contacts."}),
        );
        let rod = patches.entry("rod_diameter_mm").or_insert(json!({}));
        rod["visible"] = json!(dowels_enabled);
        rod["hint"] = json!(if dowels_enabled {
            "Preview keeps every slice; unreachable slices are red and their numbers appear in the warning."
        } else {
            ""
        });
        let custom_material = preset(&values, "material_profile") == "Custom";
        patches.insert(
            "material_thickness_mm".into(),
            json!({"visible": custom_material}),
        );
        let mode = size_mode(&values);
        patches.insert(
            "size_longest_mm".into(),
            json!({"visible": mode == "Uniform"}),
        );
        for field in SIZE_AXES {
            patches.insert(field.into(), json!({"visible": mode == "Per axis"}));
        }
        let Ok(thickness) = material_thickness(&values) else {
            return Ok(Value::Object(patches).to_string());
        };
        if radial_mode {
            match radial::Config::new(&values, thickness) {
                Ok(config) => {
                    patches.entry("radial_count").or_insert(json!({}))["hint"] = json!(format!(
                        "{:.2}° apart. {:.3} mm inner clearance for this stock.",
                        config.pitch, config.clearance
                    ))
                }
                Err(error) => {
                    patches.entry("radial_exclusions").or_insert(json!({}))["hint"] =
                        json!(plugin_error_message(&error))
                }
            }
        }
        let old = regeneration::previous().unwrap_or(Value::Null);
        let Ok(design) = regeneration::dialog_design(&values, &old) else {
            patches.insert("body".into(),json!({"hint":"Live inspection unavailable. Run checks the source. Generate as new to preserve prior results."}));
            return Ok(Value::Object(patches).to_string());
        };
        let Ok(body) = regeneration::source(&design, &values, &old) else {
            patches.insert("body".into(),json!({"hint":"Source missing or ambiguous. Enter the exact source body name. Previous results are preserved."}));
            return Ok(Value::Object(patches).to_string());
        };
        regeneration::dialog(&values, &mut patches, &old, &design, body);
        if is_mesh_body(body) {
            patches.insert("body".into(), json!({"hint": "In SolidCraft, use Reduce Mesh for a dense mesh, or Convert Mesh with Repair when available. Select the resulting body here."}));
        }
        if values
            .get("hollow_model")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            && is_mesh_body(body)
        {
            patches.insert("hollow_model".into(), json!({"hint": "Hollowing requires a solid body. Convert this mesh to a solid in SolidCraft first."}));
        }
        let Ok((min, max)) = bbox(body) else {
            return Ok(Value::Object(patches).to_string());
        };
        let (min, max) = if let Ok(Some(factors)) = size_factors(&values, body) {
            let half = std::array::from_fn::<_, 3, _>(|axis| {
                (max[axis] - min[axis]) * factors[axis] / 2.0
            });
            let center = bbox_center(min, max);
            (
                std::array::from_fn(|axis| center[axis] - half[axis]),
                std::array::from_fn(|axis| center[axis] + half[axis]),
            )
        } else {
            (min, max)
        };
        if !standard_mode {
            let scope = seam_scope(&design, body, &values).unwrap_or_default();
            if values["split_override"]
                .as_str()
                .is_some_and(|s| s != "Use job")
                && values["split_scope"]
                    .as_str()
                    .is_some_and(|old| !old.is_empty() && old != scope)
            {
                values["split_override"] = json!("Use job");
                patches.entry("split_override").or_insert(json!({}))["value"] = json!("Use job");
            }
            patches.insert("split_scope".into(), json!({"visible":false,"value":scope}));
            let revision = job_revision(&design, body, &values).unwrap_or_default();
            let requested = [
                "export_combined",
                "export_zip",
                "export_individual",
                "export_pdf",
                "export_eps",
                "export_preview_svg",
                "export_assembly",
            ]
            .into_iter()
            .any(|key| values[key] == true);
            let support_hint = if curved_mode {
                "Pick the editable sketch curves in order. Preview checks the slices and how they fit together."
            } else if values["radial_center_support"] == false {
                "Loose ribs require an external fixture."
            } else {
                "Each rib slides inward into the slots on all horizontal slices."
            };
            let hint_field = if curved_mode {
                "curved_spine"
            } else {
                "radial_center_support"
            };
            patches.entry(hint_field).or_insert(json!({}))["hint"] = json!(support_hint);
            review_controls(
                &mut patches,
                &values,
                &revision,
                requested,
                Some(support_hint),
            );
            if radial_mode && let Ok(config) = radial::Config::new(&values, thickness) {
                let fit = number(&values, "fit_tolerance_mm", 0.).unwrap_or(0.);
                let wall = material_wall_minimum(&values, thickness).unwrap_or(0.);
                let hint = match config.horizontal_stations(min[2], max[2], thickness, fit, wall) {
                    Ok(z) if z.len() == 1 => format!("C-1 at model midpoint, Z {:.3} mm.", z[0]),
                    Ok(z) if z.len() > 1 => format!(
                        "C-1 through C-{}, {:.3} mm apart along Z.",
                        z.len(),
                        z[1] - z[0]
                    ),
                    Ok(_) => String::new(),
                    Err(error) => plugin_error_message(&error),
                };
                patches
                    .entry("radial_horizontal_count")
                    .or_insert(json!({}))["hint"] = json!(hint);
                if (0..2)
                    .any(|axis| config.axis[axis] <= min[axis] || config.axis[axis] >= max[axis])
                {
                    patches.entry("radial_axis_x_mm").or_insert(json!({}))["hint"] = json!(
                        "The vertical axis is outside the model bounds. Move X and Y inside the body."
                    );
                }
            }
            return Ok(Value::Object(patches).to_string());
        }
        let direction1 = euler_direction(
            &values,
            "rotation_x_deg",
            "rotation_y_deg",
            "rotation_z_deg",
        )?;
        let (low1, high1) = projected_bounds(min, max, direction1);
        let count_capacity = |values: &Value, key, extent| {
            interlock::count_clearance(values, key, thickness)
                .map_or(0, |shape| slice_count_capacity(extent, thickness, shape))
        };
        let max1 = count_capacity(&values, "distribution", high1 - low1);
        if values["distribution"] != "count" {
            update_auto_spacing(
                &mut patches,
                &mut values,
                "spacing_mm",
                "spacing_auto_reference_mm",
                thickness,
            );
        }
        if !second_enabled {
            let summary = match slice_plan(&values, min, max, direction1, thickness, false) {
                Ok(plan) => {
                    let n = plan.positions.len() - plan.omitted.len();
                    let pitch = plan.spacing.unwrap_or(thickness);
                    json!({"visible":true,"enabled":false,"value":format!("{:.2} mm",n as f64*thickness),
                        "hint":format!("{n} planned layers × {thickness:.4} mm stock. Sampling pitch {pitch:.2} mm. Target {:.2} mm; difference {:+.2} mm. Glue is excluded; empty sections may reduce the actual layer count.",high1-low1,n as f64*thickness-(high1-low1))})
                }
                Err(error) => {
                    json!({"visible":true,"enabled":false,"value":"Review pitch/settings","hint":plugin_error_message(&error)})
                }
            };
            patches.insert("stacked_height".into(), summary);
        }
        patches.entry("slice_count").or_insert(json!({}))["hint"] =
            json!(format!("Maximum possible: {max1} slices"));
        if second_enabled {
            let direction2 = euler_direction(
                &values,
                "set2_rotation_x_deg",
                "set2_rotation_y_deg",
                "set2_rotation_z_deg",
            )?;
            let (low2, high2) = projected_bounds(min, max, direction2);
            let max2 = count_capacity(&values, "set2_distribution", high2 - low2);
            if values["set2_distribution"] != "count" {
                update_auto_spacing(
                    &mut patches,
                    &mut values,
                    "set2_spacing_mm",
                    "set2_spacing_auto_reference_mm",
                    thickness,
                );
            }
            patches.entry("set2_slice_count").or_insert(json!({}))["hint"] =
                json!(format!("Maximum possible: {max2} slices"));
        }
        if let Some(loaded) = loaded {
            for (key, patch) in loaded {
                if let Some(value) = patch.get("value") {
                    let field = patches.entry(key).or_insert(json!({}));
                    field["value"] = value.clone();
                    if patch["enabled"] == false {
                        field["enabled"] = json!(false);
                    }
                }
            }
        }
        if let Some(hint) = stock_hint(&values, min, max) {
            patches.entry("sheet_margin_mm").or_insert(json!({}))["hint"] = json!(hint);
        }
        let mut effective = values.clone();
        for (field, patch) in &patches {
            if let Some(value) = patch.get("value") {
                effective[field] = value.clone();
            }
        }
        if let Ok(kerf) = path_kerf(&effective) {
            let fit = number(&effective, "fit_tolerance_mm", 0.).unwrap_or(0.);
            let mut hint = if effective["compensation_mode"] == "External" {
                "Apply kerf in CAM.".to_owned()
            } else {
                format!(
                    "Path offset {:.3} mm per side. Disable CAM kerf.",
                    kerf / 2.
                )
            };
            let mut opening = None;
            if second_enabled {
                if let (Ok(a), Ok(b)) = (slice_direction(&effective), slice_direction_2(&effective))
                {
                    let v = cross(a, b);
                    let sin = dot(v, v).sqrt();
                    if !parallel_normals(sin) {
                        opening = Some((
                            "Slot",
                            interlock::projected_span(
                                material_thickness(&effective).unwrap_or(thickness),
                                dot(a, b),
                                sin,
                            ),
                        ));
                    }
                }
            } else if effective["connect_slices"] == true {
                opening = Some((
                    "Bore",
                    number(&effective, "rod_diameter_mm", 3.).unwrap_or(3.),
                ));
            }
            if let Some((kind, span)) = opening {
                hint.push_str(&format!(
                    " {kind} {span:.3} mm, fit {fit:+.3} mm, fitted {:.3} mm, path {:.3} mm.",
                    span + fit,
                    span + fit - kerf
                ));
            }
            patches.entry("compensation_mode").or_insert(json!({}))["hint"] = json!(hint);
        }
        let requested = [
            "export_assembly",
            "export_individual",
            "export_combined",
            "export_zip",
            "export_preview_svg",
            "export_pdf",
            "export_eps",
        ]
        .iter()
        .any(|k| effective[*k] == true);
        let scope = seam_scope(&design, body, &effective).unwrap_or_default();
        if split_active
            && values["split_scope"]
                .as_str()
                .and_then(|v| v.split_once(':'))
                .is_some_and(|(previous, _)| {
                    scope
                        .split_once(':')
                        .is_some_and(|(next, _)| previous != next)
                })
        {
            patches.entry("assembly_step").or_insert(json!({}))["value"] = json!(0);
            effective["assembly_step"] = json!(0);
        }
        patches.insert("split_scope".into(), json!({"visible":false,"value":scope}));
        if values["split_override"]
            .as_str()
            .is_some_and(|s| s != "Use job")
            && values["split_scope"]
                .as_str()
                .is_some_and(|old| !old.is_empty() && old != scope)
        {
            patches.insert("split_override".into(),json!({"visible":split_active,"value":"Use job","hint":"The source, seam or layout changed. Review the new pair before overriding it."}));
            effective["split_override"] = json!("Use job");
        }
        if split_active {
            let step = effective["assembly_step"].as_u64().unwrap_or(0);
            let hint = if step > 0 {
                "Seams start at 1. To see the pair, go to Assembly and set Assembly preview step to 0.".into()
            } else {
                (design["deferred"] != true)
                    .then(|| dialog_seam_pair(&effective, body, [min, max], thickness))
                    .flatten()
                    .unwrap_or_else(|| "Pair preview active. Seams start at 1. Two pieces have one seam. Three pieces have two.".into())
            };
            patches.entry("split_seam").or_insert(json!({}))["hint"] = json!(hint);
            if let Some(message) = split_fit_hint(&effective) {
                patches.entry("fit_tolerance_mm").or_insert(json!({}))["hint"] = json!(message);
                patches.entry("assembly_step").or_insert(json!({}))["hint"] =
                    json!(format!("{message} {ASSEMBLY_PREVIEW_NOTE}"));
            }
        }
        let revision = job_revision(&design, body, &effective).unwrap_or_default();
        let summary = if !second_enabled {
            let hint = (design["deferred"] != true)
                .then(|| interlock::stack_hint(&effective, body, [min, max], thickness))
                .flatten()
                .unwrap_or_else(|| "Run checks material overlap between retained layers.".into());
            let hint = if dowels_enabled {
                format!("{hint} Run also checks dowel positions and clearance.")
            } else {
                hint
            };
            patches.insert(
                "assembly_interlock_status".into(),
                json!({"enabled": false, "hint": hint}),
            );
            Some(hint)
        } else {
            let (hint, joints) = (design["deferred"] != true)
                .then(|| interlock::dialog_checks(&effective, body, [min, max], thickness))
                .flatten()
                .unwrap_or_else(|| ("Live section checks are unavailable at these settings. Run checks the cut solids and keeps the model for review.".into(), Vec::new()));
            let scope = joint_inspection_scope(&design, body, &effective);
            joint_inspection_controls(&mut patches, &effective, &scope, &joints);
            patches.insert(
                "assembly_interlock_status".into(),
                json!({"enabled": false, "hint": hint}),
            );
            Some(hint)
        };
        review_controls(
            &mut patches,
            &values,
            &revision,
            requested,
            summary.as_deref(),
        );
        Ok(Value::Object(patches).to_string())
    }
}

fn review_controls(
    patches: &mut serde_json::Map<String, Value>,
    values: &Value,
    revision: &str,
    requested: bool,
    summary: Option<&str>,
) {
    let checked = values["acknowledge_warnings"] == true;
    let previous = values["review_revision"].as_str().unwrap_or_default();
    let stale = checked
        && (!requested || revision.is_empty() || (!previous.is_empty() && previous != revision));
    let stamp = if stale { "expired" } else { revision };
    patches.insert(
        "review_revision".into(),
        json!({"visible":false,"value":stamp}),
    );
    let guidance = if stale {
        "Approval expired. Clear the checkbox, review Messages and tick again."
    } else if checked {
        "Advisories accepted for these settings. Critical errors still block files."
    } else {
        "Check Preview and Messages. Tick only to accept advisory warnings. Critical errors block files."
    };
    let mut hint = guidance.to_string();
    if let Some(summary) = summary {
        hint.push(' ');
        hint.extend(summary.chars().filter(|c| !c.is_control()).take(220));
    } else {
        hint.push_str(
            " See Messages for actual thin sections, unsupported islands and connection warnings.",
        );
    }
    let mut patch = json!({"visible":requested,"enabled":!revision.is_empty(),"hint":hint});
    if stale {
        patch["value"] = json!(false);
    }
    patches.insert("acknowledge_warnings".into(), patch);
}

fn update_auto_spacing(
    patches: &mut serde_json::Map<String, Value>,
    values: &mut Value,
    spacing_key: &str,
    reference_key: &str,
    thickness: f64,
) {
    let spacing = values
        .get(spacing_key)
        .and_then(Value::as_f64)
        .unwrap_or(3.0);
    let reference = values
        .get(reference_key)
        .and_then(Value::as_f64)
        .unwrap_or(-1.0);
    let initial_default = 3.0;
    let automatic = (reference >= 0.0 && (spacing - reference).abs() <= 1e-8)
        || (reference == -1.0 && (spacing - initial_default).abs() <= 1e-8);
    if automatic {
        let next = default_pitch(thickness);
        values[spacing_key] = json!(next);
        values[reference_key] = json!(next);
        patches.entry(spacing_key).or_insert(json!({}))["value"] = json!(next);
        patches.insert(
            reference_key.into(),
            json!({"value": next, "visible": false}),
        );
    } else {
        patches.insert(reference_key.into(), json!({"value": -2, "visible": false}));
    }
    patches.entry(spacing_key).or_insert(json!({}))["hint"] = json!(format!(
        "Centre-to-centre pitch; no added gap. Stock is {thickness:.4} mm. Adjust in 0.01 mm increments; pitch cannot be smaller than stock. Finer stock dimensions round upward to the control grid when defaulting."
    ));
}

fn default_pitch(thickness: f64) -> f64 {
    (thickness * 100. - 1e-8).ceil() / 100.
}

#[derive(Clone)]
struct SliceIsland {
    names: Vec<String>,
    profile: DxfPart,
}
#[derive(Clone)]
struct SliceBody {
    slice_number: usize,
    offset_mm: f64,
    plane_offset_mm: f64,
    profile: Option<DxfPart>,
    islands: Vec<SliceIsland>,
    body_names: Vec<String>,
}
struct MeshGeometry {
    positions: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
    tolerance: f64,
}
#[derive(Clone)]
struct SliceDiagnostic {
    set: char,
    slice_number: usize,
    offset_mm: f64,
    kind: &'static str,
    detail: String,
}

fn preset<'a>(params: &'a Value, field: &str) -> &'a str {
    params
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or("Custom")
}

fn material_thickness(params: &Value) -> Result<f64, PluginError> {
    match preset(params, "material_profile") {
        "Custom" => positive(
            params,
            "material_thickness_mm",
            if folded::active(params) { 0.2 } else { 3.0 },
        ),
        "3 mm" => Ok(3.0),
        "6 mm" => Ok(6.0),
        "9 mm" => Ok(9.0),
        "12 mm" => Ok(12.0),
        "18 mm" => Ok(18.0),
        _ => Err(invalid("material_profile", "unknown thickness profile")),
    }
}

fn material_wall_minimum(params: &Value, thickness: f64) -> Result<f64, PluginError> {
    let minimum = nonnegative(params, "minimum_wall_mm", 0.0)?;
    Ok(if minimum > 0.0 { minimum } else { thickness })
}

fn stock_sheet_size(params: &Value) -> Result<(f64, f64), PluginError> {
    let selection = preset(params, "sheet_preset");
    let manual = params["stock_size_source"] == "Manual dimensions";
    let selection = if selection == "Fixed" {
        if manual {
            "Custom"
        } else {
            params["stock_size_preset"]
                .as_str()
                .unwrap_or("400 × 400 mm")
        }
    } else {
        selection
    };
    let selection = if selection.starts_with("saved:")
        && params["active_stock"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    {
        "Custom"
    } else {
        selection
    };
    match selection {
        "Custom" => Ok((
            positive(params, "sheet_width_mm", 400.0)?,
            positive(params, "sheet_height_mm", 400.0)?,
        )),
        "400 × 400 mm" => Ok((400.0, 400.0)),
        "600 × 400 mm" => Ok((600.0, 400.0)),
        "600 × 600 mm" => Ok((600.0, 600.0)),
        "1220 × 2440 mm" => Ok((1220.0, 2440.0)),
        _ => Err(invalid("sheet_preset", "unknown stock sheet preset")),
    }
}

const SIZE_AXES: [&str; 3] = ["size_x_mm", "size_y_mm", "size_z_mm"];

fn size_mode(params: &Value) -> &str {
    params
        .get("size_mode")
        .and_then(Value::as_str)
        .unwrap_or("Original")
}

fn bbox_center(min: [f64; 3], max: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| min[axis] * 0.5 + max[axis] * 0.5)
}

fn size_factors(params: &Value, body: &Value) -> Result<Option<[f64; 3]>, PluginError> {
    let mode = size_mode(params);
    if mode == "Original" {
        return Ok(None);
    }
    if is_mesh_body(body) {
        return Err(invalid(
            "size_mode",
            "Convert the mesh to a solid in SolidCraft before resizing.",
        ));
    }
    let (min, max) = bbox(body)?;
    let extents = std::array::from_fn::<_, 3, _>(|axis| max[axis] - min[axis]);
    let factors = match mode {
        "Uniform" => {
            let longest = extents.into_iter().fold(0.0, f64::max);
            [positive(params, "size_longest_mm", 100.0)? / longest; 3]
        }
        "Per axis" => [
            positive(params, SIZE_AXES[0], 100.0)? / extents[0],
            positive(params, SIZE_AXES[1], 100.0)? / extents[1],
            positive(params, SIZE_AXES[2], 100.0)? / extents[2],
        ],
        _ => return Err(invalid("size_mode", "unknown model sizing mode")),
    };
    if factors
        .iter()
        .any(|factor| !factor.is_finite() || *factor <= 0.0)
    {
        return Err(invalid(
            "size_mode",
            "body bounds and target sizes must produce finite positive scale factors",
        ));
    }
    Ok(Some(factors))
}

const LINEAR_MM: f64 = 0.001;
const DEFAULT_REPAIR_MM: f64 = 0.01;
const HOST_LIMIT: usize = 5000;
const CLEANUP_RESERVE: usize = 16;

fn validate_inputs(params: &Value) -> Result<(), PluginError> {
    let fields = params
        .as_object()
        .ok_or_else(|| invalid("params", "expected an object"))?;
    for (name, value) in fields {
        if !profiles::inactive_slice_field(name, params)
            && (name.ends_with("_mm") || name.ends_with("_deg"))
            && !value.as_f64().is_some_and(f64::is_finite)
        {
            return Err(invalid(name, "expected a finite number"));
        }
    }
    Ok(())
}

fn seam_scope(design: &Value, body: &Value, p: &Value) -> Result<String, PluginError> {
    let mut options = p.clone();
    if let Some(fields) = options.as_object_mut() {
        fields.retain(|k, _| {
            !k.starts_with("export_")
                && !matches!(
                    k.as_str(),
                    "split_override"
                        | "split_alignment_arrows"
                        | "fit_tolerance_mm"
                        | "assembly_step"
                        | "validate_insertion"
                        | "file_prefix"
                )
        });
    }
    let revision = job_revision(design, body, &options)?;
    Ok(format!(
        "{}:{revision}",
        p["split_seam"].as_u64().unwrap_or(1)
    ))
}
fn joint_inspection_scope(design: &Value, body: &Value, p: &Value) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let distribution = |mode: &str, count: &str, spacing: &str| {
        if p[mode] == "count" {
            json!(["count", integer(p, count, 20).ok()])
        } else {
            json!(["spacing", number(p, spacing, 3.0).ok()])
        }
    };
    let rotation = [
        ("rotation_x_deg", 0.),
        ("rotation_y_deg", 0.),
        ("rotation_z_deg", 90.),
        ("set2_rotation_x_deg", 90.),
        ("set2_rotation_y_deg", 0.),
        ("set2_rotation_z_deg", 0.),
    ]
    .map(|(field, default)| number(p, field, default).ok());
    let hollow = (p["hollow_model"] == true)
        .then(|| json!([p["open_faces"], number(p, "shell_thickness_mm", 2.).ok()]));
    let key = json!([
        design["name"],
        design["revision"],
        body["name"],
        bbox(body).ok(),
        size_factors(p, body).ok().flatten(),
        hollow,
        rotation,
        distribution("distribution", "slice_count", "spacing_mm"),
        distribution("set2_distribution", "set2_slice_count", "set2_spacing_mm"),
        p["omit_slices_a"].as_str().unwrap_or_default(),
        p["omit_slices_b"].as_str().unwrap_or_default(),
        material_thickness(p).ok(),
        path_kerf(p).ok(),
        number(p, "fit_tolerance_mm", 0.).ok(),
        number(p, "repair_limit_mm", 0.01).ok()
    ]);
    let mut hash = DefaultHasher::new();
    key.to_string().hash(&mut hash);
    format!("{:016x}", hash.finish())
}

fn joint_inspection_request<'a>(p: &'a Value, scope: &str) -> Result<Option<&'a str>, ()> {
    let choice = p["inspect_joint"].as_str().unwrap_or_default().trim();
    if choice.is_empty() || choice == "None" || choice == "0" {
        return Ok(None);
    }
    let (previous, key) = choice.split_once('|').unwrap_or((
        p["inspect_joint_scope"].as_str().unwrap_or_default(),
        choice,
    ));
    if !previous.is_empty() && previous != scope {
        return Err(());
    }
    Ok(Some(key))
}

fn inspection_row<'a>(rows: &'a [Value], key: &str) -> Option<&'a Value> {
    if let Ok(number) = key.parse::<usize>() {
        return rows.get(number.checked_sub(1)?);
    }
    rows.iter().find(|row| row["joint_id"] == key)
}

fn inspection_title(row: &Value) -> String {
    let part = |i: usize| row["parts"][i].as_str().unwrap_or("?");
    let number = row["number"].as_u64().unwrap_or(0);
    format!("{number} · {} / {}", part(0), part(1))
}

fn inspection_detail(row: &Value) -> String {
    let title = inspection_title(row);
    let fit = row["fit_allowance_mm"].as_f64().unwrap_or(0.);
    if let Some(reason) = row["reason"].as_str().filter(|reason| !reason.is_empty()) {
        let reason = reason.trim_end_matches('.');
        return format!("{title}. Half-lap, fit {fit:.3} mm. {reason}.");
    }
    let status = if row["status"] == "verified" {
        "Cut verified"
    } else {
        "Estimated. Preview checks both cuts"
    };
    format!("{title}. Half-lap, fit {fit:.3} mm. {status}.")
}

fn joint_inspection_controls(
    patches: &mut serde_json::Map<String, Value>,
    values: &Value,
    scope: &str,
    joints: &[Value],
) {
    let request = joint_inspection_request(values, scope);
    let previous = values["inspect_joint_scope"].as_str().unwrap_or_default();
    let choice = values["inspect_joint"].as_str().unwrap_or_default();
    let stamp = if request.is_err() && !choice.contains('|') {
        previous
    } else {
        scope
    };
    patches.insert(
        "inspect_joint_scope".into(),
        json!({"visible":false,"value":stamp}),
    );
    let guidance = if joints.is_empty() {
        "Type List and Run to see verified joint numbers in Messages. Reopen SlabLabs and enter a number or pair ID."
    } else {
        "Choose a numbered pair to highlight it in Preview. Choose None to clear."
    };
    let hint = match request {
        Err(()) => "The source or slice settings changed. Choose a joint again.".into(),
        Ok(Some(key)) => {
            inspection_row(joints, key).map_or_else(|| guidance.into(), inspection_detail)
        }
        Ok(None) => guidance.into(),
    };
    let mut patch = json!({"hint":hint});
    if request.is_err() {
        patch["value"] = json!("None");
    }
    if !joints.is_empty() {
        let requested_row = request
            .ok()
            .flatten()
            .filter(|_| !choice.contains('|'))
            .and_then(|key| inspection_row(joints, key));
        let mut choices = std::iter::once(json!({"const":"None","title":"None"}))
            .chain(joints.iter().map(|row| {
                let id = row["joint_id"].as_str().unwrap_or_default();
                let value = if requested_row == Some(row) {
                    choice.to_owned()
                } else {
                    format!("{scope}|{id}")
                };
                json!({"const":value,"title":inspection_title(row)})
            }))
            .collect::<Vec<_>>();
        // The host validates submitted values against the hook's choices before running the entry.
        // Keep a stale submission admissible so the inspector can clear it instead of failing the preview.
        if !choice.is_empty() && !choices.iter().any(|option| option["const"] == choice) {
            let title = match request {
                Err(()) => "Previous selection cleared",
                Ok(None) => "None",
                Ok(Some(key)) if key.eq_ignore_ascii_case("list") => "List joints",
                Ok(Some(_)) => "Requested joint",
            };
            choices.push(json!({"const":choice,"title":title}));
        }
        patch["choices"] = json!(choices);
    }
    patches.insert("inspect_joint".into(), patch);
}

fn inspect_joint(
    rows: &[Value],
    p: &Value,
    scope: &str,
    preview: bool,
) -> Result<Value, PluginError> {
    let mut highlighted = Value::Array(Vec::new());
    let mut selected = None;
    let (status, message) = match joint_inspection_request(p, scope) {
        Err(()) => (
            "stale",
            "The source or slice settings changed. Choose a joint again.".into(),
        ),
        Ok(None) => ("cleared", String::new()),
        Ok(Some(key)) if key.eq_ignore_ascii_case("list") => {
            if !preview {
                for row in rows {
                    checkpoint(false)?;
                    craft::plugin::log::log(
                        craft::plugin::log::Level::Info,
                        &inspection_detail(row),
                    );
                }
            }
            (
                "listed",
                format!(
                    "{} numbered joints. Use Inspect joint to choose a pair.",
                    rows.len()
                ),
            )
        }
        Ok(Some(key)) => {
            selected = inspection_row(rows, key);
            match selected {
                Some(row) if row["status"] == "verified" => {
                    if preview {
                        let label = inspection_title(row);
                        run_json(
                            "appearance.assign",
                            json!({
                                "bodies":[row["bodies"][0][0], row["bodies"][1][0]],
                                "color":"#237cff", "name":label
                            }),
                        )?;
                        highlighted = row["parts"].clone();
                    }
                    ("selected", inspection_detail(row))
                }
                Some(row) => ("missing_mate", inspection_detail(row)),
                None => (
                    "missing_mate",
                    "This joint has no matching pair in the current sections.".into(),
                ),
            }
        }
    };
    if !message.is_empty() {
        craft::plugin::log::log(craft::plugin::log::Level::Info, &message);
    }
    Ok(
        json!({"status":status,"selected":selected,"highlighted_parts":highlighted,
        "message":message,"scope":scope,"viewport_selection":"use_numbered_selector"}),
    )
}

fn job_revision(design: &Value, body: &Value, params: &Value) -> Result<String, PluginError> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if design["units"] != "mm" {
        return Err(invalid(
            "body",
            "Confirm model scale and set the document units to mm before slicing.",
        ));
    }
    let revision = design["revision"]
        .as_u64()
        .ok_or_else(|| invalid("body", "Missing document revision. Reopen the design."))?;
    let mut hash = DefaultHasher::new();
    revision.hash(&mut hash);
    design["name"].to_string().hash(&mut hash);
    body.to_string().hash(&mut hash);
    let mut settings = params.clone();
    if let Some(fields) = settings.as_object_mut() {
        fields.retain(|key, _| !profiles::inactive_slice_field(key, params));
        for key in [
            "replace_revision",
            "confirm_replace",
            "review_revision",
            "split_scope",
            "split_details",
            "split_advanced",
            "acknowledge_warnings",
            "assembly_interlock_status",
            "inspect_joint",
            "inspect_joint_scope",
            "spacing_auto_reference_mm",
            "set2_spacing_auto_reference_mm",
            "reset_slice_mode",
            "slice_mode_state",
        ] {
            fields.remove(key);
        }
    }
    settings.to_string().hash(&mut hash);
    Ok(format!("{revision}-{:016x}", hash.finish()))
}

fn preview_mode(reply: &Value) -> Result<bool, PluginError> {
    reply["preview"].as_bool().ok_or_else(|| {
        invalid(
            "plugin.preview",
            "Missing preview state. No output generated.",
        )
    })
}

fn check_budget(used: usize, cancelled: bool) -> Result<(), PluginError> {
    if cancelled {
        return Err(PluginError::Cancelled);
    }
    if used >= HOST_LIMIT - CLEANUP_RESERVE {
        return Err(PluginError::LimitExceeded(
            "SlabLabs host_calls reserve reached. Reduce the slice count or requested outputs."
                .into(),
        ));
    }
    Ok(())
}

thread_local! {
    static HOST_CALLS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}

fn cancel_sketch() {
    HOST_CALLS.set(HOST_CALLS.get() + 1);
    let _ = commands::run("sketch.cancel", "{}");
}

fn checkpoint(force: bool) -> Result<(), PluginError> {
    let used = HOST_CALLS.get();
    check_budget(used, false)?;
    let poll = force || used % 32 == 0;
    let cancelled = poll && craft::plugin::control::cancelled();
    check_budget(used + usize::from(poll), cancelled)?;
    HOST_CALLS.set(used + 1 + usize::from(poll));
    Ok(())
}

fn preview_progress(fraction: f32, message: &str) -> Result<(), PluginError> {
    checkpoint(false)?;
    craft::plugin::control::progress(fraction, message);
    Ok(())
}

fn precise_mm(x: f64) -> bool {
    x.is_finite() && x.abs() * f64::EPSILON <= LINEAR_MM
}

fn linear_match(a: f64, b: f64) -> bool {
    precise_mm(a) && precise_mm(b) && (a - b).abs() <= LINEAR_MM
}

use interlock::EPSILON;

fn path_kerf(params: &Value) -> Result<f64, PluginError> {
    if profiles::cnc_active(params) {
        return Ok(0.);
    }
    let kerf = nonnegative(params, "kerf_mm", 0.)?;
    match params.get("compensation_mode").map(Value::as_str) {
        None | Some(Some("SlabLabs")) => Ok(kerf),
        Some(Some("External")) => Ok(0.),
        _ => Err(invalid("compensation_mode", "Choose SlabLabs or External.")),
    }
}

fn compensated_width(nominal: f64, fit: f64, kerf: f64) -> f64 {
    nominal + fit - kerf
}

fn parallel_normals(sin: f64) -> bool {
    sin.abs() <= 0.01_f64.to_radians().sin()
}

fn repair_pairs(ends: &[[f64; 2]], limit: f64) -> Result<Vec<(usize, usize, f64)>, PluginError> {
    let mut pairs = Vec::new();
    for (i, p) in ends.iter().enumerate() {
        if !p.iter().copied().all(precise_mm) {
            return Err(invalid(
                "section",
                "Endpoint precision exceeds the mm tolerance",
            ));
        }
        let mut candidates = ends
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(j, q)| (j, (p[0] - q[0]).hypot(p[1] - q[1])))
            .filter(|(_, gap)| *gap <= limit);
        let Some((j, gap)) = candidates.next() else {
            return Err(invalid(
                "section",
                format!("Open endpoint has no partner within {limit} mm"),
            ));
        };
        if candidates.next().is_some() {
            return Err(invalid(
                "section",
                "Ambiguous contour repair. Check nearby openings.",
            ));
        }
        if i < j {
            pairs.push((i, j, gap));
        }
    }
    Ok(pairs)
}

fn select_body<'a>(bodies: &'a [Value], requested: Option<&str>) -> Result<&'a Value, PluginError> {
    match requested.filter(|name| !name.trim().is_empty()) {
        Some(name) => {
            let mut matching = bodies.iter().filter(|body| body["name"] == name);
            let body = matching
                .next()
                .ok_or_else(|| invalid("body", format!("body {name} was not found")))?;
            if matching.next().is_some() {
                return Err(invalid(
                    "body",
                    "More than one body has this name. Rename the selected body.",
                ));
            }
            Ok(body)
        }
        None => match bodies {
            [only] => Ok(only),
            [] => Err(invalid("body", "No body available for slicing")),
            _ => Err(invalid(
                "body",
                "enter the body name; this design has more than one body",
            )),
        },
    }
}

struct SlicePlan {
    positions: Vec<f64>,
    spacing: Option<f64>,
    omitted: std::collections::HashSet<usize>,
    capacity: usize,
}

fn slice_plan(
    params: &Value,
    min: [f64; 3],
    max: [f64; 3],
    direction: [f64; 3],
    thickness: f64,
    second: bool,
) -> Result<SlicePlan, PluginError> {
    let (distribution, spacing, count, omit) = if second {
        (
            "set2_distribution",
            "set2_spacing_mm",
            "set2_slice_count",
            "omit_slices_b",
        )
    } else {
        ("distribution", "spacing_mm", "slice_count", "omit_slices_a")
    };
    let (positions, spacing, capacity) = slice_positions(
        params,
        min,
        max,
        direction,
        distribution,
        spacing,
        count,
        thickness,
    )?;
    let omitted = parse_slice_omissions(params, omit, positions.len())?;
    Ok(SlicePlan {
        positions,
        spacing,
        omitted,
        capacity,
    })
}

fn order_stack_islands(islands: &mut [SliceIsland]) {
    islands.sort_by(|a, b| {
        let p = &a.profile;
        let q = &b.profile;
        p.min_x
            .total_cmp(&q.min_x)
            .then_with(|| p.min_y.total_cmp(&q.min_y))
            .then_with(|| p.max_x.total_cmp(&q.max_x))
            .then_with(|| p.max_y.total_cmp(&q.max_y))
            .then_with(|| a.names.cmp(&b.names))
    });
}

fn recover_stack_profile(
    slice: &mut SliceBody,
    family: interlock::Family,
) -> Result<bool, PluginError> {
    let Some(issue) = slice
        .islands
        .iter()
        .find_map(|island| cut_profile_issue(&island.profile))
    else {
        return Ok(false);
    };
    // Resection the whole slice because host bodies need not follow sketch region order.
    let mut actual = slice.clone();
    let origin = family.normal.map(|axis| axis * slice.plane_offset_mm);
    interlock::capture_cut_profiles(&mut actual, family, origin, 'A')?;
    if actual.islands.len() != slice.islands.len() {
        // Crossing fitted curves can report several sketch regions on one solid.
        // Allow this discrepancy only when the resection accounts for each body.
        let shared_outline = slice.islands.iter().enumerate().any(|(i, island)| {
            slice.islands[..i].iter().any(|other| {
                island
                    .profile
                    .entities
                    .iter()
                    .filter(|e| e.layer == "OUTLINE")
                    .any(|edge| {
                        other.profile.entities.iter().any(|e| {
                            e.layer == edge.layer && e.kind == edge.kind && e.pairs == edge.pairs
                        })
                    })
            })
        });
        if !shared_outline || actual.islands.len() != slice.body_names.len() {
            return Err(invalid(
                "section",
                format!(
                    "Cannot verify A-{}: resection found {} islands; expected {} ({issue}). Adjust the slice angle or spacing.",
                    slice.slice_number,
                    actual.islands.len(),
                    slice.islands.len()
                ),
            ));
        }
    }
    slice.islands = actual.islands;
    Ok(true)
}

fn export_findings(result: &serde_json::Map<String, Value>) -> Vec<Value> {
    let mut findings = Vec::new();
    let mut add =
        |severity: &str, code: &str, affected: Value, measurement: Value, remedy: &str| {
            findings.push(
                json!({"revision":result["job_revision"],"severity":severity,"code":code,
            "affected":affected,"measurement":measurement,"remedy":remedy}),
            );
        };
    for d in result["slice_diagnostics"].as_array().into_iter().flatten() {
        let kind = d["kind"].as_str().unwrap_or("invalid");
        let (severity, remedy) = match kind {
            "omitted" => ("information", "Restore the slice if unintended."),
            "section_recovered" => (
                "information",
                "Exact CAD section recovered at the requested rib plane.",
            ),
            "radial_miss" => (
                "critical",
                "Move the axis, reduce stock thickness or explicitly exclude the missed rib.",
            ),
            "thin" => (
                "warning",
                "Reduce stock thickness or change the slice angle.",
            ),
            "empty" => ("information", "Adjust the plane to intersect the body."),
            _ => (
                "critical",
                "Repair the section or change its angle or spacing before export.",
            ),
        };
        add(
            severity,
            kind,
            json!([format!(
                "{}-{}",
                d["set"].as_str().unwrap_or("?"),
                d["slice"]
            )]),
            d.clone(),
            remedy,
        );
    }
    let joints = &result["interlocking"];
    if joints["has_errors"] == true && joints.get("unchecked_crossings").is_none() {
        add(
            "critical",
            "parallel_sets",
            json!(["Slice Direction 2"]),
            Value::Null,
            "Change the angle to create crossing slots.",
        );
    }
    if joints["unchecked_crossings"].as_u64().unwrap_or(0) > 0 {
        add(
            "critical",
            "unchecked_crossings",
            joints["warning_bodies"].clone(),
            joints["unchecked_crossings"].clone(),
            "Reduce crossings and verify every cut.",
        );
    }
    for (field, severity, remedy) in [
        (
            "unjoined_parts",
            "critical",
            "Adjust spacing to give each plate a verified joint.",
        ),
        (
            "disconnected_parts",
            "critical",
            "Change the slice positions to connect the assemblies.",
        ),
        (
            "rejected_crossings",
            "critical",
            "Adjust spacing or fit to restore the missing slot.",
        ),
        (
            "interferences",
            "critical",
            "Resolve overlapping solids by adjusting fit or angles.",
        ),
        (
            "weak_parts",
            "warning",
            "Increase remaining stock around the joint.",
        ),
        (
            "unconnected_islands",
            "warning",
            "Adjust dowel diameter or slice spacing.",
        ),
        (
            "insufficient_hole_islands",
            "warning",
            "Reduce dowel diameter or adjust hole placement.",
        ),
        (
            "unsupported_assembly_islands",
            "warning",
            "Change spacing or support these islands during assembly.",
        ),
        (
            "issues",
            "warning",
            "Review the insertion path and dry-fit before cutting.",
        ),
    ] {
        let items = match field {
            "issues" => &result["insertion"][field],
            _ => result.get(field).unwrap_or(&joints[field]),
        };
        if let Some(items) = items.as_array().filter(|v| !v.is_empty()) {
            let ids = items
                .iter()
                .map(|item| {
                    ["part", "joint_id", "bodies"]
                        .iter()
                        .find_map(|k| item.get(*k))
                        .unwrap_or(item)
                })
                .collect::<Vec<_>>();
            let measurement = match field {
                "unconnected_islands" => Some("No safe aligned dowel path was found."),
                "insufficient_hole_islands" => {
                    Some("Fewer than two holes fit with the required clearance.")
                }
                "unsupported_assembly_islands" => {
                    Some("No material overlap with the preceding retained layer.")
                }
                _ => None,
            }
            .map_or_else(|| json!(items), |detail| json!({"detail":detail}));
            let severity = if field == "issues"
                && (result.get("radial").is_some() || result.get("curved").is_some())
            {
                "critical"
            } else {
                severity
            };
            add(severity, field, json!(ids), measurement, remedy);
        }
    }
    findings
}

fn record_assembly_reorder(result: &mut serde_json::Map<String, Value>, status: Option<&str>) {
    let Some(status) = status else { return };
    let (level, message) = match status {
        "reordered" => (
            craft::plugin::log::Level::Info,
            "A rechecked assembly order is ready.",
        ),
        "already_clear" => (
            craft::plugin::log::Level::Info,
            "The current assembly order passed insertion checks.",
        ),
        "no_order" => (
            craft::plugin::log::Level::Warn,
            "No clear straight-insertion order with one slice set placed first. The original order was kept.",
        ),
        "budget_exhausted" => (
            craft::plugin::log::Level::Warn,
            "Assembly search reached its work limit. The original order was kept.",
        ),
        "replay_failed" => (
            craft::plugin::log::Level::Warn,
            "The proposed order failed replay. The original order was kept.",
        ),
        _ => (
            craft::plugin::log::Level::Warn,
            "Another order needs verified joints and cut profiles. The original order was kept.",
        ),
    };
    result.insert(
        "assembly_reorder".into(),
        json!({"status":status,"message":message}),
    );
    craft::plugin::log::log(level, message);
}

fn review_export(revision: &str, findings: &[Value], params: &Value) -> &'static str {
    if findings.iter().any(|f| f["severity"] == "critical") {
        return "blocked";
    }
    if !findings.iter().any(|f| f["severity"] == "warning") {
        return "clear";
    }
    if params["acknowledge_warnings"] == true
        && !revision.is_empty()
        && params["review_revision"] == revision
        && findings.iter().all(|f| f["revision"] == revision)
    {
        "approved"
    } else {
        "review"
    }
}

fn transfer_outputs(
    outputs: &[(String, Vec<u8>)],
    sheets: &[PackSheet],
    mut write: impl FnMut(&str, &[u8]) -> Result<(), PluginError>,
) -> Result<(), PluginError> {
    for (index, (name, bytes)) in outputs.iter().enumerate() {
        if let Err(error) = write(name, bytes) {
            let inventory = |items: &[(String, Vec<u8>)]| {
                items
                    .iter()
                    .map(|(file, _)| {
                        let sheet = file
                            .rsplit_once("-sheet-")
                            .and_then(|(_, tail)| tail.split_once('.'))
                            .and_then(|(n, _)| n.parse::<usize>().ok());
                        let parts = sheets
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| sheet.is_none_or(|n| n == i + 1))
                            .flat_map(|(_, s)| s.placements.iter().map(|p| p.part.label.as_str()))
                            .collect::<Vec<_>>();
                        format!("{file} [{}]", parts.join(", "))
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            return Err(PluginError::Unsupported(format!(
                "Export incomplete: {}. Completed: {}. Failed or incomplete: {}. Not written: {}. Keep completed files and retry with a fresh prefix.",
                plugin_error_message(&error),
                inventory(&outputs[..index]),
                inventory(&outputs[index..=index]),
                inventory(&outputs[index + 1..])
            )));
        }
    }
    Ok(())
}

fn dialog_seam_pair(
    p: &Value,
    body: &Value,
    [min, max]: [[f64; 3]; 2],
    thickness: f64,
) -> Option<String> {
    if p["set2_enabled"] == true || p["hollow_model"] == true || p["connect_slices"] == true {
        return None;
    }
    let normal = slice_direction(p).ok()?;
    let stations = slice_plan(p, min, max, normal, thickness, false).ok()?;
    let [offset] = stations.positions.as_slice() else {
        return None;
    };
    if stations.omitted.contains(&1) {
        return None;
    }
    let mesh = interlock::dialog_mesh(p, body, 1)?;
    // Only use a mesh-derived hint when the section is known to be exact.
    if !box_sections_repeat(&mesh, normal) {
        return None;
    }
    let axes = plane_axes(normal, number(p, "rotation_z_deg", 90.0).ok()?);
    let slice =
        interlock::mesh_check_slice(&mesh, interlock::Family { normal, axes }, 'A', 1, *offset)?;
    let [island] = slice.islands.as_slice() else {
        return None;
    };
    let mut parent = island.profile.clone();
    parent.label = slice_part_label('A', &slice, 0);
    for entity in &mut parent.entities {
        entity.layer = "OUTLINE".into();
    }
    seam_pair_hint(p, thickness, &parent)
}

fn seam_pair_hint(p: &Value, thickness: f64, parent: &DxfPart) -> Option<String> {
    let (width, height) = stock_sheet_size(p).ok()?;
    let margin = nonnegative(p, "sheet_margin_mm", 5.).ok()?;
    let usable = [width - 2. * margin, height - 2. * margin];
    let rotation = p["material_rotation"] != false && p["stock_rotation"] != false;
    let mut cut = parent.clone();
    offset_paths(&mut cut, path_kerf(p).ok()?).ok()?;
    let (w, h) = placement_size(&cut, false);
    if fits_stock(w, h, usable[0], usable[1], rotation) {
        return None;
    }
    let selected = integer(p, "split_seam", 1).ok()?.max(1);
    let mut config = subdivision::Config::new(p, thickness, usable, rotation).ok()?;
    let nominal = config.plan(parent, 512).ok()?;
    nominal.seams.get(selected - 1)?;
    let plan = if let Some(choice) = p["split_override"].as_str().filter(|s| *s != "Use job") {
        config.override_joint(selected, choice).ok()?;
        config.plan(parent, 512).ok()?
    } else {
        nominal
    };
    let seam = plan.seams.get(selected - 1)?;
    let first = &plan.pieces.get(selected - 1)?.label;
    let second = &plan.pieces.get(selected)?.label;
    Some(format!("Active pair: {first} and {second} ({})", seam.id))
}

fn split_fit_hint(p: &Value) -> Option<&'static str> {
    if p["fit_tolerance_mm"].as_f64()? >= 0. {
        return None;
    }
    let fitted = |key: &str| matches!(p[key].as_str(), Some("Finger" | "Puzzle"));
    Some(
        if fitted("split_override") || (fitted("split_joint") && p["split_override"] != "Butt") {
            "WARNING — Negative fit causes interference on Finger and Puzzle seams. Set fit to 0 mm for nominal sizing."
        } else if p["split_joint"] == "Butt" {
            "Butt edges stay straight. Fit tolerance has no effect on a Butt seam."
        } else {
            "WARNING — Negative fit can cause interference on Finger or Puzzle seams. Check Messages for affected steps."
        },
    )
}

fn split_stage(steps: &[Value], step: usize) -> (usize, Vec<&str>) {
    let started = &steps[..step.min(steps.len())];
    let completed = started.iter().filter(|s| s["parent"].is_null()).count();
    let Some(parent) = started.last().and_then(|s| s["parent"].as_str()) else {
        return (completed, vec![]);
    };
    let children = started
        .iter()
        .filter(|s| s["parent"] == parent)
        .filter_map(|s| s["part"].as_str())
        .collect();
    (completed, children)
}

fn preview_piece(
    piece: &DxfPart,
    family: interlock::Family,
    station: f64,
    thickness: f64,
    current: bool,
) -> Result<(), PluginError> {
    let name = regeneration::label(format!("Assembly {}", piece.label));
    let sketch = format!("{name} Profile");
    let origin = family.normal.map(|x| x * station);
    run_json(
        "sketch.create",
        json!({"plane":{"origin":origin,"x_dir":family.axes.0,"y_dir":family.axes.1},"name":sketch}),
    )?;
    // The part is already in its original section frame. Cancel the DXF writer's sheet translation.
    let mut sheet = PackSheet::default();
    sheet.placements.push(Placement {
        x: piece.min_x,
        y: piece.min_y,
        rotate: false,
        part: piece.clone(),
    });
    let dxf = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::Cut);
    let extrusion = (|| {
        run_json(
            "sketch.insert_dxf",
            json!({"text":dxf,"fixed":false,"group":false}),
        )?;
        let profiles = if piece.entities.iter().any(|e| e.layer == "HOLES") {
            let detail = run_json("sketch.inspect", json!({"sketch":sketch}))?;
            json!(material_profile_indices(&detail)?)
        } else {
            json!("all")
        };
        run_json(
            "solid.extrude",
            json!({"sketch":sketch,"profiles":profiles,"distance":thickness,
            "direction":"symmetric","operation":"new","name":name,"body_name":name}),
        )
    })()
    .inspect_err(|_| cancel_sketch())?;
    let bodies = extrusion["created_bodies"]
        .as_array()
        .filter(|v| !v.is_empty())
        .cloned()
        .unwrap_or_else(|| vec![json!(name)]);
    run_json(
        "browser.visibility",
        json!({"visible":false,"items":[sketch]}),
    )?;
    run_json(
        "appearance.assign",
        json!({"bodies":bodies,"color":if current{"#009b91"}else{"#90a4bc"},"name":format!("Preview {}",piece.label)}),
    )?;
    Ok(())
}

fn run_stack(params: &Value) -> Result<String, PluginError> {
    HOST_CALLS.set(0);
    if folded::active(params) {
        return folded::execute(params);
    }
    let mut resolved = params.clone();
    if !radial::active(params) && !curved::active(params) {
        let thickness = material_thickness(params)?;
        let mut patches = serde_json::Map::new();
        if resolved["distribution"] != "count" {
            update_auto_spacing(
                &mut patches,
                &mut resolved,
                "spacing_mm",
                "spacing_auto_reference_mm",
                thickness,
            );
        }
        if resolved["set2_enabled"] == true && resolved["set2_distribution"] != "count" {
            update_auto_spacing(
                &mut patches,
                &mut resolved,
                "set2_spacing_mm",
                "set2_spacing_auto_reference_mm",
                thickness,
            );
        }
    }
    let params = &resolved;
    validate_inputs(params)?;
    let repair_limit = nonnegative(params, "repair_limit_mm", DEFAULT_REPAIR_MM)?;
    if repair_limit > 0.2 {
        return Err(invalid(
            "repair_limit_mm",
            "maximum repair distance is 0.2 mm",
        ));
    }
    if params["output_action"] == "Cancel" {
        return Ok(json!({"cancelled":true,"files":[]}).to_string());
    }
    if params["regeneration"] == "Automatic" {
        return Err(invalid(
            "regeneration",
            "Automatic changes require an edit-capable listener. Use Manual.",
        ));
    }
    let preview = preview_mode(&run_json("plugin.preview", json!({}))?)?;
    if preview {
        preview_progress(0.05, "Building assembly preview… Preparing the source")?;
    }
    // The host discards failed edits and scratch previews. Never delete prior bodies by name.
    let thickness = material_thickness(params)?;
    let wall_minimum = material_wall_minimum(params, thickness)?;
    let cnc = interlock::CncTool::from_params(params)?;
    let radial = if radial::active(params) {
        Some(radial::Config::new(params, thickness)?)
    } else {
        None
    };
    let curved = if curved::active(params) {
        Some(curved::Config::new(params)?)
    } else {
        None
    };
    let variable_frames = radial.is_some() || curved.is_some();
    let second_enabled = !variable_frames
        && params
            .get("set2_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let connect_slices = !variable_frames
        && !second_enabled
        && params
            .get("connect_slices")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let rod_diameter = if connect_slices {
        positive(params, "rod_diameter_mm", 3.0)?
    } else {
        3.0
    };
    let kerf = path_kerf(params)?;
    let fit_tolerance = number(params, "fit_tolerance_mm", 0.0)?;
    let hole_diameter = rod_diameter + fit_tolerance;
    let cut_hole = compensated_width(rod_diameter, fit_tolerance, kerf);
    if connect_slices && (!cut_hole.is_finite() || cut_hole <= EPSILON) {
        return Err(invalid(
            "fit_tolerance_mm",
            "dowel diameter plus fit tolerance minus kerf must be finite and greater than zero",
        ));
    }
    if let Some(tool) = cnc.filter(|_| connect_slices) {
        tool.check_width("Dowel hole", cut_hole)?;
    }
    let direction1 = if let Some(config) = &radial {
        config.family(1).normal
    } else if curved.is_some() {
        [0., 0., 1.]
    } else {
        slice_direction(params)?
    };
    let direction2 = if second_enabled {
        Some(slice_direction_2(params)?)
    } else {
        None
    };
    let prefix = safe_prefix(
        params
            .get("file_prefix")
            .and_then(Value::as_str)
            .unwrap_or("slice"),
    );

    let design = regeneration::inspect()?;
    let old = regeneration::previous()?;
    let body = regeneration::source(&design, params, &old)?;
    let job = regeneration::Job::begin(params, &old, &design, body, preview)?;
    let mut body_name = job.source.clone();
    let revision = job_revision(&design, body, params)?;
    let inspection_scope = second_enabled.then(|| joint_inspection_scope(&design, body, params));
    if params["sheet_sizing"] == "Fixed"
        && params["split_parts"] == true
        && params["split_override"]
            .as_str()
            .is_some_and(|s| s != "Use job")
    {
        let scope = seam_scope(&design, body, params)?;
        if params["split_scope"]
            .as_str()
            .is_some_and(|old| !old.is_empty() && old != scope)
        {
            return Err(invalid(
                "split_override",
                "The selected seam changed. Reset to Use job and review the new pair.",
            ));
        }
    }
    bbox(body)?;
    let scale = size_factors(params, body)?;
    let (curved_stations, spline_support) = curved
        .as_ref()
        .map(|config| {
            let (min, max) = bbox(body)?;
            curved::stations(
                params,
                config,
                scale.unwrap_or([1.; 3]),
                bbox_center(min, max),
                (thickness + fit_tolerance.max(0.)) / 2.
                    + wall_minimum
                    + cnc.map_or(0., interlock::CncTool::relief_reach)
                    + LINEAR_MM,
            )
        })
        .transpose()?
        .unwrap_or_default();
    let direction1 = curved_stations
        .first()
        .map_or(direction1, |station| station.family.normal);
    let hollowed = params
        .get("hollow_model")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut generated_features = Vec::new();
    if hollowed || scale.is_some() {
        let name = regeneration::label("SlabLabs working copy".into());
        let copy = run_json(
            "solid.move",
            json!({"copy":true,"bodies":[body_name],"body_name":name,"name":name,"translate":[0,0,0]}),
        )?;
        body_name = copy["created_bodies"][0]
            .as_str()
            .ok_or_else(|| invalid("body", "Could not isolate a working copy."))?
            .to_owned();
        generated_features.push(name);
    }
    if hollowed {
        if is_mesh_body(body) {
            return Err(invalid(
                "hollow_model",
                "Hollowing requires a solid body. Convert this mesh to a solid in SolidCraft, then run the plugin again.",
            ));
        }
        let faces = params
            .get("open_faces")
            .and_then(Value::as_array)
            .filter(|faces| !faces.is_empty())
            .ok_or_else(|| invalid("open_faces", "pick at least one face to remove"))?;
        let mut face_points = Vec::with_capacity(faces.len());
        for face in faces {
            let selected_body = face
                .get("body")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("open_faces", "a picked face is missing its body"))?;
            if selected_body != job.source {
                return Err(invalid(
                    "open_faces",
                    "pick faces from the body selected for slicing",
                ));
            }
            let point = face
                .get("point")
                .and_then(Value::as_array)
                .filter(|point| {
                    point.len() == 3
                        && point
                            .iter()
                            .all(|coordinate| coordinate.as_f64().is_some_and(f64::is_finite))
                })
                .ok_or_else(|| invalid("open_faces", "a picked face is missing its world point"))?;
            face_points.push(Value::Array(point.clone()));
        }
        let shell_thickness = positive(params, "shell_thickness_mm", 2.0)?;
        let shell = regeneration::label("SlabLabs working shell".into());
        run_json(
            "solid.shell",
            json!({
                "faces": face_points,
                "thickness": shell_thickness,
                "direction": "inside",
                "body":body_name,"name":shell
            }),
        )?;
        generated_features.push(shell);
    }
    let expected_size = if let Some(factors) = scale {
        let (min, max) = bbox(body)?;
        let scale_name = regeneration::label("SlabLabs working scale".into());
        let mut scale_params = json!({
            "bodies": [&body_name],
            "origin": bbox_center(min, max),
            "name": scale_name
        });
        if size_mode(params) == "Uniform" {
            scale_params["factor"] = json!(factors[0]);
        } else {
            scale_params["factors"] = json!(factors);
        }
        run_json("solid.scale", scale_params)?;
        generated_features.push(scale_name);
        Some(std::array::from_fn::<_, 3, _>(|axis| {
            (max[axis] - min[axis]) * factors[axis]
        }))
    } else {
        None
    };
    let design = if hollowed || scale.is_some() {
        run_json(
            "document.inspect",
            json!({"bodies": true, "measure": true, "timeline": false}),
        )?
    } else {
        design
    };
    let bodies = design
        .get("bodies")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("body", "SolidCraft did not return prepared body bounds"))?;
    let body = select_body(bodies, Some(&body_name))?;
    let (min, max) = bbox(body)?;
    let model_size = std::array::from_fn::<_, 3, _>(|axis| max[axis] - min[axis]);
    if let Some(expected) = expected_size {
        if model_size
            .iter()
            .zip(expected)
            .any(|(actual, target)| !linear_match(*actual, target))
        {
            return Err(invalid(
                "size_mode",
                "SolidCraft did not produce the requested world dimensions for this body",
            ));
        }
    }
    let first = if let Some(config) = &radial {
        SlicePlan {
            positions: (1..=config.count).map(|i| config.angle(i)).collect(),
            spacing: None,
            omitted: Default::default(),
            capacity: 64,
        }
    } else if curved.is_some() {
        SlicePlan {
            positions: curved_stations
                .iter()
                .map(|station| station.distance)
                .collect(),
            spacing: None,
            omitted: Default::default(),
            capacity: 64,
        }
    } else {
        slice_plan(params, min, max, direction1, thickness, false)?
    };
    let support_frame = spline_support.unwrap_or(radial::CENTER);
    let support_bounds = projected_bounds(min, max, support_frame.normal);
    let horizontal_positions = if let Some(config) = &radial {
        config.horizontal_stations(min[2], max[2], thickness, fit_tolerance, wall_minimum)?
    } else if let (Some(config), Some(_)) = (&curved, spline_support) {
        config.support_positions(support_bounds, thickness, fit_tolerance, wall_minimum)?
    } else {
        Vec::new()
    };
    let has_horizontal = !horizontal_positions.is_empty();
    let second = if has_horizontal {
        Some(SlicePlan {
            positions: horizontal_positions.clone(),
            spacing: None,
            omitted: Default::default(),
            capacity: ((support_bounds.1 - support_bounds.0) / thickness)
                .floor()
                .min(64.) as usize,
        })
    } else {
        direction2
            .map(|direction| slice_plan(params, min, max, direction, thickness, true))
            .transpose()?
    };
    let max_slices = [
        first.capacity,
        second.as_ref().map_or(0, |plan| plan.capacity),
    ];
    let SlicePlan {
        positions: positions1,
        spacing: effective1,
        omitted: omitted1,
        ..
    } = first;
    let (positions2, effective2, omitted2) = second
        .map(|plan| (plan.positions, plan.spacing, plan.omitted))
        .unwrap_or_default();
    if omitted1.len() == positions1.len() {
        return Err(invalid(
            "omit_slices_a",
            "Set A: All planned slices are omitted. Retain at least one slice.",
        ));
    }
    if second_enabled && omitted2.len() == positions2.len() {
        return Err(invalid(
            "omit_slices_b",
            "Set B: All planned slices are omitted. Retain at least one slice.",
        ));
    }
    let mesh_value = run_json("model.mesh", json!({"body":&body_name,"tolerance":0.05}))?;
    let components = run_json("component.list", json!({"bodies":true,"compact":false}))?;
    let mesh = mesh_geometry(&mesh_value, &components, min, max)?;
    let slice_center = bbox_center(min, max);
    let (slice_axis_low, slice_axis_high) = projected_bounds(min, max, direction1);
    let axes1 = if let Some(config) = &radial {
        config.family(1).axes
    } else if let Some(station) = curved_stations.first() {
        station.family.axes
    } else {
        plane_axes(direction1, number(params, "rotation_z_deg", 90.0)?)
    };
    let axes2 = if let Some(direction) = direction2 {
        plane_axes(direction, number(params, "set2_rotation_z_deg", 0.0)?)
    } else {
        axes1
    };
    let mut sketches = Vec::new();

    let mut slice_diagnostics = Vec::new();
    let family1 = interlock::Family {
        normal: direction1,
        axes: axes1,
    };
    let family2 = direction2.map(|normal| interlock::Family {
        normal,
        axes: axes2,
    });
    let joint_geometry = match family2 {
        Some(family) => {
            interlock::JointGeometry::new(family1, family, thickness, kerf, fit_tolerance)?
        }
        None => None,
    };
    let create_editable_layout = params
        .get("create_editable_layout")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let export_individual = params
        .get("export_individual")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_combined = params
        .get("export_combined")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_zip = params
        .get("export_zip")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_preview_svg = params
        .get("export_preview_svg")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_pdf = params
        .get("export_pdf")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_eps = params
        .get("export_eps")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let export_assembly = params["export_assembly"].as_bool().unwrap_or(false);
    let split_enabled = params["sheet_sizing"] == "Fixed" && params["split_parts"] == true;
    let reorder_requested = second_enabled && params["find_assembly_order"] == true;
    let check_paths = variable_frames
        || export_assembly
        || reorder_requested
        || params["validate_insertion"].as_bool().unwrap_or(false)
        || (split_enabled && fit_tolerance < 0.);
    let sheet_exports_requested = [
        export_individual,
        export_combined,
        export_zip,
        export_preview_svg,
        export_pdf,
        export_eps,
    ]
    .into_iter()
    .any(|enabled| enabled);
    let layout_requested = create_editable_layout
        || export_assembly
        || sheet_exports_requested
        || (split_enabled && (preview || check_paths));
    let preview_step = if preview {
        integer(params, "assembly_step", 0)?
    } else {
        0
    };
    let capture_layout = (!preview
        || preview_step > 0
        || sheet_exports_requested
        || export_assembly
        || params["sheet_sizing"] == "Fixed")
        && layout_requested;
    let capture_profiles = capture_layout || preview || !second_enabled || joint_geometry.is_some();
    let report_stages = preview && (variable_frames || positions1.len() + positions2.len() > 10);
    if report_stages {
        preview_progress(0.25, "Building assembly preview… Creating slices")?;
    }
    let mut set1 = if let Some(config) = &radial {
        radial::create_sections(
            config,
            &body_name,
            &mesh,
            is_mesh_body(body),
            thickness,
            repair_limit,
            preview,
            &mut sketches,
            &mut generated_features,
            &mut slice_diagnostics,
        )?
    } else if curved.is_some() {
        curved::create_sections(
            &curved_stations,
            &body_name,
            &mesh,
            is_mesh_body(body),
            thickness,
            repair_limit,
            &mut sketches,
            &mut generated_features,
        )?
    } else {
        create_slice_set(
            &body_name,
            &mesh,
            1,
            direction1,
            axes1,
            &positions1,
            thickness,
            capture_profiles,
            hollowed,
            &omitted1,
            repair_limit,
            &mut sketches,
            &mut generated_features,
            &mut slice_diagnostics,
            None,
            (preview && !second_enabled && !connect_slices && !hollowed && !split_enabled)
                .then_some(preview_step),
        )?
    };
    let mut set2 = if has_horizontal {
        let (mode, field) = if spline_support.is_some() {
            ("Spline", "curved_support")
        } else {
            ("Radial", "radial_center_support")
        };
        horizontal_positions
            .iter()
            .enumerate()
            .map(|(index, &z)| {
                radial::create_support_slice(
                    &body_name,
                    &mesh,
                    is_mesh_body(body),
                    support_frame,
                    mode,
                    field,
                    index + 1,
                    z,
                    thickness,
                    repair_limit,
                    &mut sketches,
                    &mut generated_features,
                )
            })
            .collect::<Result<Vec<_>, _>>()?
    } else if let Some(direction2) = direction2 {
        // When both sets use the same oriented planes and stock thickness, a
        // coincident slice is the same solid and section profile. Reuse that
        // result instead of spending several host calls on duplicate geometry.
        let reusable = (direction1 == direction2 && axes1 == axes2).then_some(set1.as_slice());
        create_slice_set(
            &body_name,
            &mesh,
            2,
            direction2,
            axes2,
            &positions2,
            thickness,
            capture_profiles,
            hollowed,
            &omitted2,
            repair_limit,
            &mut sketches,
            &mut generated_features,
            &mut slice_diagnostics,
            reusable,
            None,
        )?
    } else {
        Vec::new()
    };
    let mut recovered_parts = Vec::new();
    if !variable_frames && !second_enabled {
        for slice in &mut set1 {
            if capture_layout && !connect_slices && recover_stack_profile(slice, family1)? {
                recovered_parts
                    .extend((0..slice.islands.len()).map(|i| slice_part_label('A', slice, i)));
            }
            order_stack_islands(&mut slice.islands);
        }
    }
    if !variable_frames && (!set1.is_empty() || !set2.is_empty()) {
        diagnose_thin_slices(
            &set1,
            &set2,
            axes1,
            axes2,
            thickness,
            &mut slice_diagnostics,
        )?;
    }
    let labels_by_set = if radial.is_some() {
        ['R', 'C']
    } else if curved.is_some() {
        ['S', 'C']
    } else {
        ['A', 'B']
    };
    let sections = |sets: [&[SliceBody]; 2]| {
        let mut labels = Vec::new();
        for (set, slices) in labels_by_set.into_iter().zip(sets) {
            for slice in slices {
                let count = if slice.islands.is_empty() {
                    slice.body_names.len()
                } else {
                    slice.islands.len()
                };
                for index in 0..count {
                    labels.push(slice_part_label(set, slice, index));
                }
            }
        }
        let mut result = serde_json::Map::new();
        result.insert("slice_sets".into(), json!([sets[0].len(), sets[1].len()]));
        result.insert(
            "planned_slices".into(),
            json!([positions1.len(), positions2.len()]),
        );
        result.insert("max_slices".into(), json!(max_slices));
        result.insert("job_revision".into(), json!(revision));
        result.insert("body".into(), json!(job.source));
        result.insert("regeneration".into(), job.status());
        result.insert(
            "slice_diagnostics".into(),
            json!(slice_diagnostics_json(&slice_diagnostics)),
        );
        result.insert("units".into(), json!("mm"));
        result.insert(
            "stack_labels".into(),
            if second_enabled || variable_frames {
                json!([])
            } else {
                json!(&labels)
            },
        );
        result.insert("part_labels".into(), json!(labels));
        if let Some(config) = &radial {
            let mut radial = config.settings(sets[0]);
            let horizontal = sets[1].iter().map(|slice|
                json!({"id":format!("C-{}", slice.slice_number),"z_mm":slice.plane_offset_mm})
            ).collect::<Vec<_>>();
            radial["center_slice"] = if horizontal.len() == 1 {
                horizontal[0].clone()
            } else {
                Value::Null
            };
            radial["horizontal_slices"] = json!(horizontal);
            result.insert("radial".into(), radial);
        }
        if curved.is_some() {
            result.insert("curved".into(), json!({"stations":curved_stations.iter().enumerate().map(|(i,s)|
                json!({"id":format!("S-{}",i+1),"origin_mm":s.origin,"distance_mm":s.distance,
                    "tangent_xyz":s.family.normal,"right_xyz":s.family.axes.0,"up_xyz":s.family.axes.1}))
                .collect::<Vec<_>>(),"support_plates":sets[1].iter().map(|plate|json!({
                    "id":format!("C-{}",plate.slice_number),"offset_mm":plate.plane_offset_mm}))
                .collect::<Vec<_>>()}));
        }
        result
    };
    if set1.is_empty() || (second_enabled && set2.is_empty()) {
        let mut warning = slice_diagnostic_summary(&slice_diagnostics);
        if second_enabled {
            let missing = match (set1.is_empty(), set2.is_empty()) {
                (true, true) => "Sets A and B",
                (true, _) => "Set A",
                _ => "Set B",
            };
            warning = format!(
                "{missing} missing usable sections. Adjust angles, spacing or omissions. {warning}"
            );
        }
        if preview {
            let mut result = sections([&set1, &set2]);
            result.insert("preview".into(), json!(true));
            result.insert("warning".into(), json!(warning));
            if let Some(scope) = &inspection_scope {
                result.insert("joint_list".into(), json!([]));
                result.insert(
                    "joint_inspection".into(),
                    inspect_joint(&[], params, scope, true)?,
                );
            }
            return Ok(Value::Object(result).to_string());
        }
        return Err(PluginError::Unsupported(if warning.is_empty() {
            "No slices were generated.".into()
        } else {
            warning
        }));
    }
    let mut interlock_warning = String::new();
    if report_stages {
        preview_progress(0.55, "Building assembly preview… Checking joints and fit")?;
    }
    use interlock::PerpendicularPlates;
    let mut connections = if has_horizontal {
        let layout = match &radial {
            Some(config) => PerpendicularPlates::Radial(config),
            None => PerpendicularPlates::Spline(&curved_stations, support_frame),
        };
        interlock::cut_perpendicular_slots(
            &mut set1,
            &mut set2,
            layout,
            thickness,
            kerf,
            fit_tolerance,
            wall_minimum,
            cnc,
            preview,
            &mut sketches,
            &mut generated_features,
        )?
    } else {
        Vec::new()
    };
    let mut interlock_errors = false;
    let mut joint_list = Vec::new();
    let mut interlocking = if let (Some(geometry), Some(family2)) = (&joint_geometry, family2) {
        let report = interlock::cut_slots(
            [&mut set1, &mut set2],
            [family1, family2],
            geometry,
            thickness,
            wall_minimum,
            capture_layout || check_paths || cnc.is_some(),
            cnc,
            &mut sketches,
            &mut generated_features,
        )?;
        let unjoined = report
            .unjoined
            .iter()
            .map(|(label, _)| label)
            .collect::<Vec<_>>();
        let mut bodies = report
            .unjoined
            .iter()
            .flat_map(|(_, names)| names.iter())
            .cloned()
            .collect::<Vec<_>>();
        bodies.sort_unstable();
        bodies.dedup();
        interlock_errors = report.has_errors();
        joint_list =
            interlock::inspection_rows(report.inspection_joints, &report.rejected, fit_tolerance);
        connections = report.connections;
        let notice = [
            (!report.disconnected.is_empty()).then(|| {
                let parts = report.disconnected.iter().map(|(part, _)| part.as_str()).take(12).collect::<Vec<_>>().join(", ");
                format!("{} part(s) form separate assemblies: {parts}.", report.disconnected.len())
            }),
            (!unjoined.is_empty()).then(|| {
                let shown = unjoined
                    .iter()
                    .take(12)
                    .map(|name| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra = unjoined.len().saturating_sub(12);
                let rest = if extra == 0 {
                    String::new()
                } else {
                    format!(" and {extra} more")
                };
                format!(
                    "No verified half-lap joint for {} part(s): {shown}{rest}.",
                    unjoined.len()
                )
            }),
            report.rejected.first().map(|crossing| {
                let id = crossing["joint_id"].as_str().unwrap_or("unknown joint");
                let reason = crossing["reason"].as_str().unwrap_or("unknown reason");
                format!(
                    "{} unverified crossing(s). First: {id} ({reason}).",
                    report.rejected.len()
                )
            }),
            report.interferences.first().map(|overlap| {
                let a = overlap["bodies"][0][0].as_str().unwrap_or("unknown part");
                let b = overlap["bodies"][1][0].as_str().unwrap_or("unknown part");
                let volume = overlap["volume_mm3"].as_f64().unwrap_or(0.0);
                format!(
                    "{} solid interference(s). Largest: {a} with {b} ({volume:.1} mm³).",
                    report.interferences.len()
                )
            }),
            report.weak_parts.first().map(|web| {
                let part = web["part"].as_str().unwrap_or("unknown part");
                let detail = interlock::weak_wall_detail(web);
                format!("{} wall warning(s) on generated geometry. First: {part}, {detail}. Increase the material beside the slot or change the slice spacing.", report.weak_parts.len())
            }),
            (report.unchecked_crossings > 0).then(|| {
                format!(
                    "{} crossing(s) could not be checked for solid interference.",
                    report.unchecked_crossings
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        if !notice.is_empty() {
            interlock_warning = format!("{notice} Review the affected parts before fabrication.");
        }
        let surviving: std::collections::HashSet<_> = set1
            .iter()
            .chain(&set2)
            .flat_map(|slice| slice.body_names.iter().map(String::as_str))
            .collect();
        let mut warning_bodies = bodies.clone();
        warning_bodies.extend(report.unchecked_bodies);
        warning_bodies.extend(report.disconnected.iter().map(|(_, body)| body.clone()));
        warning_bodies.extend(
            report
                .weak_parts
                .iter()
                .filter_map(|web| web["body"].as_str().map(str::to_string)),
        );
        warning_bodies.extend(
            report
                .rejected
                .iter()
                .chain(&report.interferences)
                .flat_map(|crossing| {
                    crossing["bodies"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|set| set.as_array().into_iter().flatten())
                        .filter_map(Value::as_str)
                        .filter(|name| surviving.contains(name))
                        .map(str::to_string)
                }),
        );
        warning_bodies.sort_unstable();
        warning_bodies.dedup();
        highlight_interlock_warnings(&warning_bodies)?;
        Some(json!({
            "joints": report.joints,
            "joint_ids": report.joint_ids,
            "rejected_joints": report.rejected.len(),
            "rejected_crossings": report.rejected,
            "unjoined_parts": unjoined,
            "unjoined_bodies": bodies,
            "warning_bodies": warning_bodies,
            "interferences": report.interferences,
            "disconnected_parts": report.disconnected.iter().map(|(part, _)| part).collect::<Vec<_>>(),
            "weak_parts": report.weak_parts,
            "has_errors": interlock_errors,
            "unchecked_crossings": report.unchecked_crossings,
            "slot_width_mm": geometry.width-kerf,
            "projected_width_mm": geometry.width-fit_tolerance,
            "fitted_width_mm": geometry.width,
            "warning": (!interlock_warning.is_empty()).then_some(&interlock_warning),
        }))
    } else if second_enabled {
        interlock_errors = true;
        interlock_warning = "Parallel slice directions produce no interlocking slots. Change the angle of Slice Direction 2.".into();
        let mut warning_bodies = set1
            .iter()
            .chain(&set2)
            .flat_map(|slice| slice.body_names.iter().cloned())
            .collect::<Vec<_>>();
        warning_bodies.sort_unstable();
        warning_bodies.dedup();
        highlight_interlock_warnings(&warning_bodies)?;
        Some(
            json!({"joints": 0, "has_errors": true, "warning_bodies": warning_bodies, "warning": interlock_warning}),
        )
    } else {
        None
    };
    let inspection = inspection_scope
        .as_ref()
        .map(|scope| inspect_joint(&joint_list, params, scope, preview))
        .transpose()?;
    let inspecting_pair = inspection.as_ref().is_some_and(|result| {
        result["highlighted_parts"]
            .as_array()
            .is_some_and(|parts| !parts.is_empty())
    });
    let preview_step = if inspecting_pair { 0 } else { preview_step };
    let mut plan = if let Some(config) = &radial {
        assembly::radial_plan(&set1, &set2, &connections, config)
    } else if curved.is_some() {
        assembly::curved_plan(&set1, &set2, &curved_stations, &connections)
    } else if preview || check_paths {
        assembly::plan([&set1, &set2], &connections, second_enabled)
    } else {
        Vec::new()
    };
    let families = [
        family1,
        has_horizontal
            .then_some(support_frame)
            .or(family2)
            .unwrap_or(family1),
    ];
    let mut previous_order = None;
    let mut reorder_status = None;
    let insertion = if let Some(config) = &radial {
        let checked = assembly::validate_radial(&mut plan, config, thickness)?;
        if !preview && checked["clear"] != true {
            return Err(invalid(
                "section",
                format!("Radial assembly failed: {}", checked["issues"]),
            ));
        }
        Some(checked)
    } else if curved.is_some() {
        let checked = if let Some(support) = spline_support {
            assembly::validate_spline_interlock(&mut plan, support, model_size, thickness)?
        } else {
            assembly::validate_curved(&mut plan, &sketches, model_size, thickness)?
        };
        if !preview && checked["clear"] != true {
            return Err(invalid(
                "curved_count",
                format!("Curved assembly failed: {}", checked["issues"]),
            ));
        }
        Some(checked)
    } else if check_paths {
        let mut result = assembly::validate(&mut plan, families, second_enabled, thickness);
        if reorder_requested {
            use assembly::OrderFailure;
            reorder_status = Some(if interlock_errors {
                "unavailable"
            } else if result["clear"] == true {
                "already_clear"
            } else {
                checkpoint(false)?;
                match assembly::alternative(&plan, families, thickness, assembly::ORDER_WORK_LIMIT)
                {
                    Ok((candidate, replay)) => {
                        if split_enabled {
                            previous_order =
                                Some((std::mem::replace(&mut plan, candidate), result));
                        } else {
                            plan = candidate;
                        }
                        result = replay;
                        "reordered"
                    }
                    Err(OrderFailure::NoOrder) => "no_order",
                    Err(OrderFailure::Budget) => "budget_exhausted",
                    Err(OrderFailure::Unavailable) => "unavailable",
                    Err(OrderFailure::ReplayFailed) => "replay_failed",
                }
            });
        }
        if let Some(issues) = result["issues"].as_array().filter(|v| !v.is_empty()) {
            let first = &issues[0];
            let message = format!(
                "{} insertion step(s) need review. Step {} ({}): {}.",
                issues.len(),
                first["step"],
                first["part"].as_str().unwrap_or_default(),
                first["reason"].as_str().unwrap_or_default()
            );
            interlock_warning = format!("{message} {interlock_warning}");
            if let Some(report) = &mut interlocking {
                interlock_errors = true;
                report["has_errors"] = json!(true);
                report["warning"] = json!(interlock_warning);
            }
        }
        Some(result)
    } else {
        None
    };
    if !interlock_warning.is_empty() {
        checkpoint(false)?;
        craft::plugin::log::log(craft::plugin::log::Level::Warn, &interlock_warning);
    }
    let unsupported_islands = if second_enabled || variable_frames {
        Vec::new()
    } else {
        unsupported_assembly_islands(&set1)
    };
    let dowel_center = [dot(slice_center, axes1.0), dot(slice_center, axes1.1)];
    let dowel_islands = if connect_slices {
        flatten_dowel_islands(&set1)?
    } else {
        Vec::new()
    };
    let dowel_placement = if connect_slices {
        plan_dowels(
            &dowel_islands,
            &set1,
            thickness,
            wall_minimum.max(thickness),
            hole_diameter,
            dowel_center,
        )?
    } else {
        DowelPlacement {
            plans: Vec::new(),
            unconnected_islands: Vec::new(),
            insufficient_islands: Vec::new(),
        }
    };
    if connect_slices {
        cut_dowel_holes(
            &dowel_placement.plans,
            &dowel_islands,
            direction1,
            axes1,
            slice_axis_low,
            slice_axis_high,
            hole_diameter,
            &mut sketches,
            &mut generated_features,
        )?;
    }
    let warning_islands: Vec<usize> = dowel_placement
        .unconnected_islands
        .iter()
        .chain(dowel_placement.insufficient_islands.iter())
        .copied()
        .collect();
    let mut disconnected_names: Vec<String> = warning_islands
        .iter()
        .filter_map(|i| dowel_islands.get(*i))
        .flat_map(|island| island.names.clone())
        .collect();
    disconnected_names.sort();
    disconnected_names.dedup();
    if preview && !disconnected_names.is_empty() {
        run_json(
            "appearance.assign",
            json!({"bodies":disconnected_names,"color":"#ff3030","name":"Dowel indexing warning"}),
        )?;
    }

    if !unsupported_islands.is_empty() {
        let labels: std::collections::HashSet<_> = unsupported_islands.iter().collect();
        let mut bodies = Vec::new();
        for slice in &set1 {
            for (index, island) in slice.islands.iter().enumerate() {
                if labels.contains(&slice_part_label('A', slice, index)) {
                    bodies.extend(island.names.iter().cloned());
                }
            }
        }
        bodies.sort();
        bodies.dedup();
        if !bodies.is_empty() {
            run_json(
                "appearance.assign",
                json!({"bodies":bodies,"color":"#ff0000","name":"Assembly warning: no overlap with preceding layer"}),
            )?;
        }
    }

    let Value::Object(mut run_result) = json!({
        "directions": [direction1, has_horizontal.then_some(support_frame.normal).or(direction2)], "distributions": [params.get("distribution"), if second_enabled { params.get("set2_distribution") } else { None }],
        "effective_spacing_mm": [effective1,effective2], "material_thickness_mm": thickness,
        "model_size_mm": model_size,
        "dowel_diameter_mm": if connect_slices { Some(rod_diameter) } else { None }, "compensation_mode":if cnc.is_some() {"External"} else {params["compensation_mode"].as_str().unwrap_or("SlabLabs")},
        "kerf_mm": if cnc.is_some() {0.} else {nonnegative(params,"kerf_mm",0.)?}, "path_kerf_mm":kerf, "fit_tolerance_mm": fit_tolerance, "dowel_cut_diameter_mm": connect_slices.then_some(cut_hole), "fitted_dowel_diameter_mm":connect_slices.then_some(hole_diameter), "dowel_holes": dowel_placement.plans.len(),
        "unconnected_slices": unconnected_slice_numbers(&dowel_placement.unconnected_islands,&dowel_islands), "unconnected_islands": island_labels(&dowel_placement.unconnected_islands,&dowel_islands), "insufficient_hole_islands": island_labels(&dowel_placement.insufficient_islands,&dowel_islands), "unsupported_assembly_islands": unsupported_islands, "warning": combined_warning(&slice_diagnostics, &dowel_placement, &dowel_islands, &unsupported_islands, &interlock_warning),
        "insertion": insertion, "interlocking": interlocking
    }) else {
        unreachable!()
    };
    run_result.extend(sections([&set1, &set2]));
    if !second_enabled && radial.is_none() && curved.is_none() {
        let target = projected_bounds(min, max, direction1);
        let height = set1.len() as f64 * thickness;
        let span = set1
            .first()
            .zip(set1.last())
            .map_or(0., |(a, b)| b.offset_mm - a.offset_mm + thickness);
        run_result.insert("stacked_height".into(),json!({"layers":set1.len(),"stock_thickness_mm":thickness,"assembled_mm":height,"target_mm":target.1-target.0,"difference_mm":height-(target.1-target.0),"sampled_span_mm":span,"glue_included":false}));
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            &format!(
                "Assembled stack: {} layers × {thickness:.4} mm = {height:.2} mm; target {:.2} mm, difference {:+.2} mm. Glue is excluded.",
                set1.len(),
                target.1 - target.0,
                height - (target.1 - target.0)
            ),
        );
    }
    if let Some(tool) = cnc {
        let joints = run_result["interlocking"]["joints"]
            .as_u64()
            .map_or(connections.len(), |count| count as usize);
        run_result.insert("cnc".into(), tool.summary(joints));
    }
    if let Some(config) = &radial {
        if !config.center_support {
            let warning = run_result["warning"].as_str().unwrap_or_default();
            run_result["warning"] = json!(format!(
                "Fixture required to hold loose ribs around the axis at X {:.3}, Y {:.3} mm. {warning}",
                config.axis[0], config.axis[1]
            ));
        }
    }
    if let Some(inspection) = inspection {
        run_result.insert("joint_list".into(), json!(joint_list));
        run_result.insert("joint_inspection".into(), inspection);
    }
    let mut findings = export_findings(&run_result);
    for (code, indices) in [
        ("unconnected_islands", &dowel_placement.unconnected_islands),
        (
            "insufficient_hole_islands",
            &dowel_placement.insufficient_islands,
        ),
    ] {
        if let Some(finding) = findings.iter_mut().find(|f| f["code"] == code) {
            let labels: Vec<_> = indices
                .iter()
                .map(|&index| {
                    let island = &dowel_islands[index];
                    slice_part_label('A', &set1[island.slice_index], island.island_number - 1)
                })
                .collect();
            finding["affected"] = json!(labels);
        }
    }
    let structural: Vec<_> = findings
        .iter()
        .filter(|finding| {
            matches!(
                finding["code"].as_str().unwrap_or_default(),
                "weak_parts"
                    | "unsupported_assembly_islands"
                    | "unconnected_islands"
                    | "insufficient_hole_islands"
                    | "unjoined_parts"
                    | "disconnected_parts"
            )
        })
        .collect();
    if !sheet_exports_requested && !export_assembly && !second_enabled {
        for finding in &structural {
            let parts = finding["affected"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .take(12)
                .collect::<Vec<_>>()
                .join(", ");
            let detail = finding["measurement"]["detail"]
                .as_str()
                .unwrap_or_default();
            let remedy = finding["remedy"].as_str().unwrap_or_default();
            craft::plugin::log::log(
                craft::plugin::log::Level::Warn,
                &format!("{parts}. {detail} {remedy}"),
            );
        }
    }
    run_result.insert("structural_diagnostics".into(), json!(structural));
    if (params["profile_action"] == "Apply" && params["profile_kind"] != "stock")
        || params.get("active_material").is_some()
        || params.get("active_preset").is_some()
    {
        let missing: Vec<_> = ["minimum_wall_mm", "minimum_feature_mm", "minimum_piece_mm"]
            .into_iter()
            .filter(|k| params[*k].as_f64().unwrap_or_default() == 0.)
            .collect();
        if !missing.is_empty() {
            findings.push(json!({"revision":revision,"severity":"warning","code":"unverified_material_limits","affected":[params.get("active_material").or_else(||params.get("active_preset")).unwrap_or(&params["profile_name"])],"measurement":missing,"remedy":"Check unspecified material limits against a physical sample before cutting."}));
        }
    }
    let review_status = review_export(&revision, &findings, params);
    job.require_valid_replacement(review_status)?;
    if sheet_exports_requested || export_assembly {
        for finding in findings.iter().filter(|f| f["severity"] != "information") {
            let detail = &finding["measurement"];
            let summary = if let Some(detail) = detail["detail"].as_str() {
                format!("{}: {detail}", finding["affected"])
            } else {
                detail.to_string()
            };
            let message = format!(
                "{} ({}): {}. {}",
                finding["severity"].as_str().unwrap(),
                finding["code"].as_str().unwrap(),
                summary,
                finding["remedy"].as_str().unwrap()
            );
            let mut remaining = message.as_str();
            while !remaining.is_empty() {
                let mut end = remaining.len().min(960);
                while !remaining.is_char_boundary(end) {
                    end -= 1;
                }
                checkpoint(false)?;
                craft::plugin::log::log(craft::plugin::log::Level::Warn, &remaining[..end]);
                remaining = &remaining[end..];
            }
        }
        let message = match review_status {
            "review"=>Some("Files withheld. Review Messages, then tick I acknowledge these warnings under Export for the current settings.".to_string()),
            "blocked"=>Some(
                "Critical findings block all files. Correct them and preview again.".to_string(),
            ),
            _ => None,
        };
        if let Some(message) = message {
            checkpoint(false)?;
            craft::plugin::log::log(craft::plugin::log::Level::Warn, &message);
            run_result.insert("export_blocked".into(), json!(message));
        }
    }
    run_result.insert("findings".into(), json!(findings));
    run_result.insert("export_review".into(), json!({"status":review_status}));
    let deferred_reorder = previous_order.is_some();
    if !deferred_reorder {
        record_assembly_reorder(&mut run_result, reorder_status);
    }
    let add_steps = |result: &mut serde_json::Map<String, Value>,
                     plan: &[assembly::Part],
                     sheets: &[PackSheet]| {
        if !check_paths && preview_step == 0 && result.get("split_seams").is_none() {
            return;
        }
        let reports = result
            .get("split_seams")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let steps = assembly::expand_steps(plan, sheets, families, &reports, fit_tolerance);
        if check_paths && !reports.is_empty() {
            assembly::insertion_steps(result, &steps);
        }
        if preview_step > 0 && !steps.is_empty() {
            let current = &steps[preview_step.min(steps.len()) - 1];
            result.get_mut("assembly").unwrap()["current_step"] = current.clone();
            let location = current["sheet"].as_u64().map_or_else(String::new, |sheet| {
                format!(
                    " · Sheet {sheet:03} · Turn {}° clockwise",
                    current["turn_clockwise_deg"]
                )
            });
            let slots = current["slots"]
                .as_array()
                .unwrap()
                .iter()
                .map(|slot| {
                    format!(
                        "{} → {}",
                        slot["number"],
                        slot["mate"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let message = format!(
                "Step {} of {} · {}{location} · Approach XYZ {} · {}{}",
                current["step"],
                steps.len(),
                current["part"].as_str().unwrap_or_default(),
                current["direction_xyz"],
                current["warning"]
                    .as_str()
                    .unwrap_or_else(|| current["status"].as_str().unwrap_or_default()),
                if slots.is_empty() {
                    String::new()
                } else {
                    format!(" · Slots {slots}")
                }
            );
            craft::plugin::log::log(
                craft::plugin::log::Level::Info,
                &message.chars().take(450).collect::<String>(),
            );
        }
        result.insert(
            "assembly_steps".into(),
            json!(steps.iter().map(|s| &s["part"]).collect::<Vec<_>>()),
        );
        result.insert("assembly_map".into(), Value::Array(steps));
    };
    if preview {
        if report_stages {
            preview_progress(0.80, "Building assembly preview… Showing the selected step")?;
        }
        let mut hidden_bodies = vec![body_name.clone()];
        if job.source != body_name {
            hidden_bodies.push(job.source.clone())
        }
        let assembly = {
            let step = preview_step;
            let parts: Vec<_> = plan
                .iter()
                .map(|part| (&part.label, &part.island.names))
                .collect();
            let visible = if step == 0 {
                parts.len()
            } else {
                step.min(parts.len())
            };
            let visible_bodies: std::collections::HashSet<_> = parts[..visible]
                .iter()
                .flat_map(|(_, names)| names.iter())
                .collect();
            if !deferred_reorder {
                hidden_bodies.extend(
                    parts[visible..]
                        .iter()
                        .flat_map(|(_, names)| names.iter())
                        .filter(|name| !visible_bodies.contains(*name))
                        .cloned(),
                );
            }
            hidden_bodies.sort();
            hidden_bodies.dedup();
            Some(json!({
                "visible_parts": parts[..visible].iter().map(|(label, _)| label).collect::<Vec<_>>(),
                "total_parts": parts.len(),
                "current_part": (step > 0).then(|| parts[..visible].last().map(|p| p.0)),
            }))
        };
        run_json(
            "browser.visibility",
            json!({"visible": false, "items": hidden_bodies}),
        )?;
        if !sketches.is_empty() {
            run_json(
                "browser.visibility",
                json!({"visible": false, "items": sketches}),
            )?;
        }
        checkpoint(true)?;
        commands::run("view.fit", "{}")?;
        run_result.insert("preview".into(), json!(true));
        run_result.insert("assembly".into(), json!(assembly));
        if !capture_layout {
            add_steps(&mut run_result, &plan, &[]);
            return Ok(Value::Object(run_result).to_string());
        }
        if report_stages {
            preview_progress(0.90, "Building assembly preview… Laying out the sheets")?;
        }
    }

    let mut export_blocked = matches!(review_status, "blocked" | "review")
        && (sheet_exports_requested || export_assembly);
    let mut export_assembly = export_assembly && !export_blocked;
    run_result.insert("component".into(), json!(job.output));
    run_result.insert("export_formats".into(), json!({"assembly": export_assembly, "individual": !export_blocked && export_individual, "combined": !export_blocked && export_combined, "zip": !export_blocked && export_zip, "preview_svg": !export_blocked && export_preview_svg, "pdf": !export_blocked && export_pdf, "eps": !export_blocked && export_eps}));
    if !(split_enabled && layout_requested)
        && !create_editable_layout
        && !export_assembly
        && (!sheet_exports_requested || export_blocked)
    {
        add_steps(&mut run_result, &plan, &[]);
        let output_id = finish_slices(generated_features, sketches, &job.output)?;
        run_result.extend([
            ("sections_written".into(), json!(0)),
            ("sheets".into(), json!(0)),
            ("files".into(), json!([])),
            ("output".into(), json!("slice model only")),
        ]);
        hide_source(&body_name)?;
        if job.source != body_name {
            hide_source(&job.source)?;
        }
        job.commit(output_id, None)?;
        return Ok(Value::Object(run_result).to_string());
    }

    let (requested_sheet_width, requested_sheet_height) = stock_sheet_size(params)?;
    let margin = nonnegative(params, "sheet_margin_mm", 5.0)?;
    let part_spacing = nonnegative(params, "part_spacing_mm", 1.0)?.max(nonnegative(
        params,
        "minimum_clearance_mm",
        0.,
    )?);
    let rotation = params["material_rotation"] != false && params["stock_rotation"] != false;
    let usable_width = requested_sheet_width - 2.0 * margin;
    let usable_height = requested_sheet_height - 2.0 * margin;
    if usable_width <= 0.0 || usable_height <= 0.0 {
        return Err(invalid(
            "sheet_margin_mm",
            "the sheet margins leave no usable stock area",
        ));
    }

    let mut parts = Vec::new();
    let split = if params["sheet_sizing"] == "Fixed" && params["split_parts"] == true {
        Some(subdivision::Config::new(
            params,
            thickness,
            [usable_width, usable_height],
            rotation,
        )?)
    } else {
        None
    };
    let mut guide_only = std::collections::BTreeMap::new();
    let mut preview_parts = std::collections::BTreeMap::new();
    let mut split_reports: Vec<Value> = Vec::new();
    let selected = integer(params, "split_seam", 1)?.max(1);
    let choice = params["split_override"].as_str().unwrap_or("Use job");
    let mut override_applied = false;
    let mut fitted_areas = std::collections::BTreeMap::new();
    let positioning = positioning::active(params);
    let mut nominal_parts = std::collections::BTreeMap::new();

    for (set_slices, set_index) in [&set1, &set2].into_iter().zip(labels_by_set) {
        for (slice_index, slice) in set_slices.iter().enumerate() {
            if slice.profile.is_none() {
                return Err(PluginError::Unsupported(format!(
                    "Section geometry for {}-{} was not captured",
                    set_index, slice.slice_number
                )));
            }
            if slice.islands.is_empty() {
                return Err(invalid(
                    "section",
                    format!(
                        "Missing {set_index}-{}. Repair the profile or adjust spacing.",
                        slice.slice_number
                    ),
                ));
            }
            for (island_index, island) in slice.islands.iter().enumerate() {
                let mut part = island.profile.clone();
                part.slice = slice.slice_number;
                part.label = slice_part_label(set_index, slice, island_index);
                if part.entities.is_empty() {
                    return Err(invalid(
                        "section",
                        format!("Empty cut path for {}. Repair the outline.", part.label),
                    ));
                }
                if connect_slices && set_index == 'A' {
                    for plan in &dowel_placement.plans {
                        if plan.island_indices.iter().any(|i| {
                            dowel_islands[*i].slice_index == slice_index
                                && dowel_islands[*i].island_number == island_index + 1
                        }) {
                            part.entities
                                .push(circle_entity(plan.center, hole_diameter));
                        }
                    }
                }
                fitted_areas.insert(part.label.clone(), part_material_area(&part));
                let label_profile = profile_segments(&part)?;
                let fitted = split.as_ref().map(|_| part.clone());
                if positioning {
                    nominal_parts.insert(part.label.clone(), part.clone());
                }
                offset_paths(&mut part, kerf)?;
                if let (Some(config), Some(parent)) = (&split, fitted) {
                    let (w, h) = placement_size(&part, false);
                    if !fits_stock(w, h, usable_width, usable_height, rotation) {
                        let local = selected.saturating_sub(split_reports.len());
                        let make = |cfg: &subdivision::Config| {
                            cfg.plan(&parent, 2048)
                                .map_err(|why| invalid("split_parts", why))
                        };
                        let mut proposal = make(config);
                        let chosen = local > 0
                            && proposal
                                .as_ref()
                                .map_or(local == 1, |a| local <= a.seams.len());
                        if chosen && choice != "Use job" {
                            let mut forced = subdivision::Config::new(
                                params,
                                thickness,
                                [usable_width, usable_height],
                                rotation,
                            )?;
                            forced.override_joint(local, choice)?;
                            proposal=make(&forced).map_err(|_|invalid("split_override",format!("{} seam {local} cannot use {choice}. Check usable stock, grain, limits and compensation or choose Use job.",parent.label)));
                            override_applied = true;
                        }
                        let mut proposal = proposal?;
                        let mut reports = proposal.prepare(params, &mut guide_only)?;
                        if positioning {
                            for (leaf, nominal) in proposal.pieces.iter().zip(&proposal.fitted) {
                                nominal_parts.insert(leaf.label.clone(), nominal.clone());
                            }
                        }
                        if cnc.is_some() && reports.iter().any(|seam| seam["joint"] != "Butt") {
                            return Err(invalid(
                                "split_joint",
                                format!(
                                    "{}: CNC corner relief covers interlocking slice slots. Choose Butt or larger stock for this split part.",
                                    parent.label
                                ),
                            ));
                        }
                        if chosen {
                            let mut alternatives = vec![];
                            for other in ["Butt", "Finger", "Puzzle"] {
                                if reports[local - 1]["joint"] == other {
                                    continue;
                                }
                                let mut alt = subdivision::Config::new(
                                    params,
                                    thickness,
                                    [usable_width, usable_height],
                                    rotation,
                                )?;
                                alt.override_joint(local, other)?;
                                let note = match alt.plan(&parent, 512) {
                                    Ok(test) => {
                                        let (x, y) = placement_size(&test.pieces[local - 1], false);
                                        format!("{other} fits ({x:.2} × {y:.2} mm first mate)")
                                    }
                                    Err(msg) if msg.contains("interrupted") => {
                                        format!("{other} search interrupted")
                                    }
                                    Err(_) => format!(
                                        "{other} rejected for {:.2} mm seam on {usable_width:.2} × {usable_height:.2} mm usable stock. Check joint dimensions, grain and protected edges.",
                                        proposal.seams[local - 1].length
                                    ),
                                };
                                alternatives.push(note);
                            }
                            reports[local - 1]["alternatives"] = json!(alternatives);
                        }
                        if preview && (preview_step > 0 || chosen) {
                            let family = if set_index == 'C' {
                                support_frame
                            } else if set_index == 'S' {
                                curved_stations[slice.slice_number - 1].family
                            } else if let Some(config) = &radial {
                                config.family(slice.slice_number)
                            } else if set_index == 'A' {
                                family1
                            } else {
                                family2.unwrap_or(family1)
                            };
                            for (leaf, mut fitted) in proposal.pieces.iter().zip(proposal.fitted) {
                                fitted.label = leaf.label.clone();
                                preview_parts.insert(
                                    leaf.label.clone(),
                                    (fitted, family, slice.plane_offset_mm),
                                );
                            }
                        }
                        split_reports.extend(reports);
                        fitted_areas.remove(&parent.label);
                        for (leaf, area) in proposal.pieces.into_iter().zip(proposal.areas) {
                            fitted_areas.insert(leaf.label.clone(), area);
                            parts.push(leaf);
                        }
                        continue;
                    }
                }
                let (label_center, label_height) =
                    if let Some(label) = interior_label(&part.label, &label_profile) {
                        label
                    } else {
                        let label_width = label_width_mm(&part.label, MIN_LABEL_HEIGHT);
                        let center = [
                            part.max_x + 2.0 + label_width / 2.0,
                            part.min_y - 2.0 - MIN_LABEL_HEIGHT / 2.0,
                        ];
                        part.max_x = center[0] + label_width / 2.0;
                        part.min_y = center[1] - MIN_LABEL_HEIGHT / 2.0;
                        (center, MIN_LABEL_HEIGHT)
                    };
                part.entities
                    .push(text_entity(&part.label, label_center, label_height));
                parts.push(part);
            }
        }
    }
    if !split_reports.is_empty() {
        if choice != "Use job" && !override_applied {
            return Err(invalid(
                "split_seam",
                "Override has no matching seam. Reset to Use job.",
            ));
        }
        let selected_report = split_reports.get(selected - 1).ok_or_else(|| {
            invalid(
                "split_seam",
                if split_reports.len()==1 {
                    "This split has two pieces and only one seam. Select 1. Use smaller stock for more seams.".to_owned()
                } else {format!("Select a seam from 1 to {}.", split_reports.len())},
            )
        })?;
        let mut summary = format!(
            "{} split pieces · {} seam{} · #{} {}",
            split_reports.len()
                + split_reports
                    .iter()
                    .filter(|r| r["id"].as_str().unwrap().ends_with("-J1"))
                    .count(),
            split_reports.len(),
            if split_reports.len() == 1 { "" } else { "s" },
            selected,
            selected_report["detail"].as_str().unwrap()
        );
        if split_reports.iter().any(|r| r["review"] == true) {
            summary.push_str(" Review required. Check limits, joint support and fit.")
        }
        if split_reports.iter().any(|r| r["joint"] == "Butt") && !summary.contains("Bonding") {
            summary.push_str(" Butt joints may need bonding or support.")
        }
        if split_reports.iter().any(|r| r["warning"] != "") {
            summary.push_str(" Some arrow pairs omitted for clearance.")
        }
        let log = |line: &str| craft::plugin::log::log(craft::plugin::log::Level::Info, line);
        log(&summary);
        for alt in selected_report["alternatives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            log(alt.as_str().unwrap())
        }
        if params["split_details"] == true {
            for (i, r) in split_reports.iter().enumerate() {
                checkpoint(false)?;
                log(&format!("#{} {}", i + 1, r["detail"].as_str().unwrap()));
            }
        }
        run_result.get_mut("findings").unwrap().as_array_mut().unwrap().push(json!({"severity":"warning","code":"split_review","affected":split_reports.iter().map(|s|&s["id"]).collect::<Vec<_>>(),"revision":revision,"measurement":{"detail":summary},"remedy":"Check mating edges and material limits before export."}));
        run_result.insert("split_summary".into(), json!(summary));
        run_result.insert("split_seams".into(), json!(split_reports));
        run_result.insert("parent_labels".into(), run_result["part_labels"].clone());
        run_result.insert(
            "part_labels".into(),
            json!(parts.iter().map(|p| &p.label).collect::<Vec<_>>()),
        );
        if sheet_exports_requested || params["export_assembly"] == true {
            let approved = params["acknowledge_warnings"] == true
                && params["review_revision"] == revision
                && !revision.is_empty();
            if !approved || export_blocked {
                job.require_valid_replacement("review")?;
                export_blocked = true;
                export_assembly = false;
                if review_status != "blocked" {
                    run_result.insert("export_review".into(), json!({"status":"review"}));
                    run_result.insert("export_blocked".into(),json!("Review split mates in Preview, then acknowledge warnings under Export. No files written."));
                    craft::plugin::log::log(
                        craft::plugin::log::Level::Warn,
                        "Split files withheld. Inspect numbered mates and acknowledge warnings under Export.",
                    );
                }
                for v in run_result
                    .get_mut("export_formats")
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .values_mut()
                {
                    *v = json!(false)
                }
            } else {
                run_result.insert("export_review".into(), json!({"status":"approved"}));
            }
        }
    }
    if parts.is_empty() {
        return Err(PluginError::Unsupported(
            "no non-empty section profiles were found".into(),
        ));
    }
    if positioning {
        let report = positioning::add_faces(
            &mut parts,
            &set1,
            &nominal_parts,
            params["positioning_underside"] == true,
        )?;
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            &if report["segments"] == 0
                && report["underside"]["segments"].as_u64().unwrap_or(0) == 0
            {
                "Positioning: no interior upper-slice edges to mark. Existing cut edges already locate coincident outlines; overhanging edges cannot be engraved on this piece.".into()
            } else {
                format!(
                    "Positioning: {} top marks, {} underside marks. Engrave only; underside files require a registered left/right sheet flip before cutting parts free.",
                    report["segments"],
                    report["underside"]["segments"].as_u64().unwrap_or(0)
                )
            },
        );
        run_result.insert("positioning".into(), report);
    }
    let (sheet_width, sheet_height) = fit_stock(
        params,
        &parts,
        (requested_sheet_width, requested_sheet_height),
        margin,
        rotation,
    )?;
    run_result.insert(
        "sheet_sizing".into(),
        params
            .get("sheet_sizing")
            .cloned()
            .unwrap_or(json!("Automatic")),
    );
    run_result.insert(
        "requested_sheet_size_mm".into(),
        json!([requested_sheet_width, requested_sheet_height]),
    );
    run_result.insert("sheet_size_mm".into(), json!([sheet_width, sheet_height]));
    let usable_width = sheet_width - 2.0 * margin;
    let usable_height = sheet_height - 2.0 * margin;
    let nesting_method = params
        .get("nesting_method")
        .and_then(Value::as_str)
        .unwrap_or("rectangles");
    let mut sheets = pack_parts(
        parts,
        usable_width,
        usable_height,
        margin,
        part_spacing,
        rotation,
    )?;
    let rectangle_sheet_count = sheets.len();
    let nesting_fallback = match nesting_method {
        "rectangles" => None,
        "contours" => compact_sheets(
            &mut sheets,
            usable_width,
            usable_height,
            margin,
            part_spacing,
            rotation,
        ),
        _ => return Err(invalid("nesting_method", "unknown nesting method")),
    };
    if variable_frames
        && !preview
        && !assembly::replay_split_steps(&plan, families, &split_reports, fit_tolerance)
    {
        return Err(invalid(
            "split_parts",
            "Split pieces do not have a verified seating sequence. Check the joint fit or use larger stock.",
        ));
    }
    if let Some((original, original_insertion)) = previous_order {
        if !assembly::replay_split_steps(&plan, families, &split_reports, fit_tolerance) {
            plan = original;
            run_result.insert("insertion".into(), original_insertion);
            interlock_errors = true;
            run_result.get_mut("interlocking").unwrap()["has_errors"] = json!(true);
            reorder_status = Some("replay_failed");
            if run_result["export_review"]["status"] == "clear" {
                job.require_valid_replacement("review")?;
                run_result.insert("export_review".into(), json!({"status":"review"}));
            }
        }
        record_assembly_reorder(&mut run_result, reorder_status);
    }
    add_steps(&mut run_result, &plan, &sheets);
    if !split_reports.is_empty() && run_result["insertion"]["clear"] == false {
        let issues = &run_result["insertion"]["issues"];
        let warning = if let Some(issue) = issues
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["seam"].is_string()))
        {
            format!(
                "Assembly warning. Step {} · {} at {}. {}",
                issue["step"],
                issue["part"].as_str().unwrap_or_default(),
                issue["seam"].as_str().unwrap_or_default(),
                issue["reason"].as_str().unwrap_or_default()
            )
        } else {
            format!("Stop and review assembly. {issues}")
        };
        let previous = run_result["warning"].as_str().unwrap_or_default();
        run_result.insert("warning".into(), json!(format!("{warning} {previous}")));
        craft::plugin::log::log(
            craft::plugin::log::Level::Warn,
            &warning.chars().take(900).collect::<String>(),
        );
    }
    if preview && !inspecting_pair && (!split_reports.is_empty() || deferred_reorder) {
        let steps = run_result["assembly_map"].as_array().unwrap();
        let seam = split_reports.get(selected - 1);
        let (visible, children) = if preview_step == 0
            && let Some(seam) = seam
        {
            (
                0,
                seam["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect(),
            )
        } else if preview_step > 0 {
            split_stage(steps, preview_step)
        } else {
            (plan.len(), Vec::new())
        };
        let shown: std::collections::HashSet<_> = plan
            .iter()
            .take(visible)
            .flat_map(|p| &p.island.names)
            .collect();
        let hide: Vec<_> = plan
            .iter()
            .skip(visible)
            .flat_map(|p| &p.island.names)
            .filter(|n| !shown.contains(n))
            .collect();
        if !hide.is_empty() {
            run_json("browser.visibility", json!({"items":hide,"visible":false}))?;
        }
        for (i, id) in children.iter().enumerate() {
            let (piece, family, station) = preview_parts.get(*id).ok_or_else(|| {
                invalid(
                    "assembly_step",
                    "Missing child profile for the current step.",
                )
            })?;
            preview_piece(piece, *family, *station, thickness, i + 1 == children.len())?;
        }
        let labels = plan
            .iter()
            .take(visible)
            .map(|p| p.label.as_str())
            .chain(children)
            .collect::<Vec<_>>();
        let labels = json!(labels);
        let n = steps.len();
        let a = run_result.get_mut("assembly").unwrap();
        a["total_parts"] = json!(n);
        a["current_part"] = a["current_step"]["part"].clone();
        a["visible_parts"] = labels;
        if preview_step == 0
            && let Some(seam) = seam
        {
            a["selected_seam"] = seam["id"].clone();
            a["current_part"] = seam["pieces"][1].clone();
        }
        commands::run("view.fit", "{}")?;
    }
    if preview {
        run_result.remove("component");
        run_result.remove("export_formats");
        return Ok(Value::Object(run_result).to_string());
    }
    let mut rectangular_parts = Vec::new();
    if nesting_method == "contours" && rectangle_sheet_count > 1 {
        for placement in sheets.iter().flat_map(|sheet| &sheet.placements) {
            if contour_outline(&placement.part).is_none() {
                rectangular_parts.push(&placement.part.label);
            }
        }
    }
    let stock_area = sheet_width * sheet_height;
    let sheet_usage: Vec<_> = sheets
        .iter()
        .map(|sheet| {
            sheet.placements.iter().try_fold(0.0, |area, placement| {
                Some(area + (*fitted_areas.get(&placement.part.label)?)?)
            })
        })
        .collect();
    let total_area = sheet_usage.iter().copied().sum::<Option<f64>>();
    let total_stock_area = stock_area * sheets.len() as f64;
    let layout = sheet_export::Layout::new(&sheets, sheet_width, sheet_height)?;
    layout.check_inventory(run_result["part_labels"].as_array().unwrap())?;
    let bottom_sheets = positioning::mirrored_sheets(&sheets, sheet_width);
    let bottom_layout = if sheets.iter().flat_map(|s| &s.placements).any(|p| {
        p.part
            .entities
            .iter()
            .any(|e| e.layer == positioning::BOTTOM)
    }) {
        Some(sheet_export::Layout::for_face(
            &bottom_sheets,
            sheet_width,
            sheet_height,
            true,
        )?)
    } else {
        None
    };
    let individual_files = || {
        let mut files = sheets
            .iter()
            .enumerate()
            .map(|(i, _)| {
                (
                    format!("{prefix}-sheet-{:03}.dxf", i + 1),
                    layout
                        .sheet_dxf(
                            i,
                            utilization_percent(sheet_usage[i], stock_area),
                            SheetDxfContent::All,
                        )
                        .into_bytes(),
                )
            })
            .collect::<Vec<_>>();
        if let Some(bottom) = &bottom_layout {
            for (i, sheet) in sheets.iter().enumerate() {
                if sheet.placements.iter().any(|p| {
                    p.part
                        .entities
                        .iter()
                        .any(|e| e.layer == positioning::BOTTOM)
                }) {
                    files.push((
                        format!("{prefix}-sheet-{:03}-underside.dxf", i + 1),
                        bottom
                            .sheet_dxf(
                                i,
                                utilization_percent(sheet_usage[i], stock_area),
                                SheetDxfContent::Underside,
                            )
                            .into_bytes(),
                    ));
                }
            }
        }
        files
    };
    let mut outputs = Vec::new();
    if export_assembly {
        let mut guide = assembly::guide_steps(
            &plan,
            &sheets,
            families,
            second_enabled,
            thickness,
            connect_slices.then_some(rod_diameter),
            run_result["warning"].as_str().unwrap_or_default(),
            interlock_errors || run_result["insertion"]["clear"] == false,
            &guide_only,
            run_result["assembly_map"].as_array().unwrap(),
        );
        if bottom_layout.is_some() {
            guide = guide.replace("</body>", "<p>Optional underside positioning: engrave the separate *-underside.dxf POSITIONING_BOTTOM layer after a registered left/right flip of the whole sheet (x = sheet width - x). Use a jig or stock-edge registration; keep parts attached until both faces are marked. Bottom preview grey contours are references, not cutting paths. Glue thickness is excluded from assembled height.</p></body>");
        }
        outputs.push((format!("{prefix}-assembly.html"), guide.into_bytes()));
    }
    let archive = if !export_blocked && (export_individual || export_zip) {
        let files = individual_files();
        let archive = export_zip.then(|| zip_store(&files));
        if export_individual {
            outputs.extend(files);
        }
        archive
    } else {
        None
    };
    if !export_blocked && export_combined {
        outputs.push((
            format!("{prefix}-all-sheets.dxf"),
            layout.combined_dxf(direction1, direction2, &sheet_usage),
        ));
        if let Some(bottom) = &bottom_layout {
            outputs.push((
                format!("{prefix}-underside.dxf"),
                bottom.combined_dxf(direction1, direction2, &sheet_usage),
            ));
        }
    }
    if let Some(bytes) = archive {
        outputs.push((format!("{prefix}.zip"), bytes));
    }
    if !export_blocked && (export_preview_svg || export_pdf || export_eps) {
        if export_preview_svg {
            outputs.push((
                format!("{prefix}-layout.svg"),
                layout.svg(margin, &sheet_usage),
            ));
        }
        if export_pdf {
            outputs.push((format!("{prefix}-all-sheets.pdf"), layout.pdf()?));
        }
        if export_eps {
            outputs.extend(
                layout
                    .eps()
                    .enumerate()
                    .map(|(i, bytes)| (format!("{prefix}-sheet-{:03}.eps", i + 1), bytes)),
            );
        }
        if let Some(bottom) = &bottom_layout {
            if export_preview_svg {
                outputs.push((
                    format!("{prefix}-underside-layout.svg"),
                    bottom.svg(margin, &sheet_usage),
                ));
            }
            if export_pdf {
                outputs.push((format!("{prefix}-underside-all-sheets.pdf"), bottom.pdf()?));
            }
            if export_eps {
                outputs.extend(
                    bottom
                        .eps()
                        .enumerate()
                        .map(|(i, b)| (format!("{prefix}-sheet-{:03}-underside.eps", i + 1), b)),
                );
            }
        }
    }
    let output_id = finish_slices(generated_features, sketches, &job.output)?;
    let nested_layout = if create_editable_layout {
        Some(create_nested_sheet_layout(
            &layout,
            &sheet_usage,
            stock_area,
            sheet_width,
            min,
            max,
        )?)
    } else {
        None
    };
    hide_source(&body_name)?;
    if job.source != body_name {
        hide_source(&job.source)?;
    }
    job.commit(output_id, nested_layout.as_ref())?;
    check_budget(HOST_CALLS.get().saturating_add(outputs.len() * 2), false)?;
    transfer_outputs(&outputs, &sheets, |name, bytes| {
        checkpoint(true)?;
        files::write_file("exports", name, bytes)
    })?;
    let Value::Object(export_result) = json!({
        "sections_written": parts_count(&sheets), "sheets": sheets.len(),
        "nested_layout": nested_layout,
        "recovered_sheet_parts": recovered_parts,
        "sheet_margin_mm": margin, "part_spacing_mm": part_spacing, "rotation_allowed":rotation,
        "nesting_method": nesting_method,
        "nesting_fallback": nesting_fallback,
        "nesting_rectangular_parts": rectangular_parts,
        "rectangle_sheet_count": rectangle_sheet_count,
        "nesting_sheets_saved": rectangle_sheet_count - sheets.len(),
        "material_utilization": {
            "part_area_mm2": total_area,
            "stock_area_mm2": total_stock_area,
            "percent": utilization_percent(total_area, total_stock_area),
            "per_sheet": sheet_usage.iter().enumerate().map(|(i, area)| json!({
                "sheet": i + 1,
                "part_area_mm2": area,
                "stock_area_mm2": stock_area,
                "percent": utilization_percent(*area, stock_area)
            })).collect::<Vec<_>>(),
        },
        "empty_sections_skipped": slice_diagnostics.iter().filter(|d| d.kind == "empty").count(), "files": outputs.iter().map(|(name,_)| name).collect::<Vec<_>>(),
        "output": "independent cross-section slices nested on user-sized stock sheets"
    }) else {
        unreachable!()
    };
    run_result.extend(export_result);
    if export_assembly {
        let status = if interlock_errors || run_result["insertion"]["clear"] == false {
            "Review only. Resolve interlock errors before assembly."
        } else {
            "Ready for dry fit."
        };
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            &format!("Saved exports/{prefix}-assembly.html. {status}"),
        );
    }
    Ok(Value::Object(run_result).to_string())
}

const OUTPUT_COMPONENT: &str = "SlabLabs Output";

fn hide_source(body: &str) -> Result<(), PluginError> {
    checkpoint(true)?;
    run_json(
        "browser.visibility",
        json!({"visible": false, "items": [body]}),
    )?;
    Ok(())
}

fn finish_slices(
    generated_features: Vec<String>,
    sketches: Vec<String>,
    output: &str,
) -> Result<u64, PluginError> {
    let component = run_json("component.create", json!({"name":output,"activate":false}))?;
    let mut features = generated_features;
    features.extend(sketches.iter().cloned());
    if !features.is_empty() {
        run_json(
            "component.move_features",
            json!({"features":features,"component":component["component"]}),
        )?;
    }
    component["component"]
        .as_u64()
        .ok_or_else(|| invalid("output_action", "Missing slice component identity."))
}

const INTERLOCK_WARNING_APPEARANCE: &str = "Interlock warning";

fn highlight_interlock_warnings(bodies: &[String]) -> Result<(), PluginError> {
    if !bodies.is_empty() {
        run_json(
            "appearance.assign",
            json!({"bodies":bodies,"color":"#ff0000","name":INTERLOCK_WARNING_APPEARANCE}),
        )?;
    }
    Ok(())
}

fn slice_count_capacity(
    extent: f64,
    thickness: f64,
    clearance: interlock::CountClearance,
) -> usize {
    if extent < thickness {
        return 0;
    }
    ((extent - 2. * clearance.edge).max(0.) / clearance.pitch).floor() as usize + 1
}

fn slice_positions(
    params: &Value,
    min: [f64; 3],
    max: [f64; 3],
    direction: [f64; 3],
    distribution_key: &str,
    spacing_key: &str,
    count_key: &str,
    thickness: f64,
) -> Result<(Vec<f64>, Option<f64>, usize), PluginError> {
    let (low, high) = projected_bounds(min, max, direction);
    let extent = high - low;
    if !extent.is_finite() || extent < thickness {
        return Err(invalid(
            "material_thickness_mm",
            format!("the model is shorter than one full material layer along {distribution_key}"),
        ));
    }
    match params
        .get(distribution_key)
        .and_then(Value::as_str)
        .unwrap_or("spacing")
    {
        "spacing" => {
            let spacing = positive(params, spacing_key, default_pitch(thickness))?;
            if spacing + 1e-8 < thickness {
                return Err(invalid(
                    spacing_key,
                    format!(
                        "Pitch must be at least the {thickness:.4} mm stock thickness; a smaller pitch would overlap layers. Correct measured stock thickness if needed."
                    ),
                ));
            }
            let intervals = ((extent - thickness) / spacing + 1e-8).floor();
            if intervals >= HOST_LIMIT as f64 {
                return Err(invalid(
                    spacing_key,
                    "too many planes for the host_calls budget. Increase spacing.",
                ));
            }
            let n = intervals as usize + 1;
            let occupied = thickness + spacing * n.saturating_sub(1) as f64;
            let first = low + (extent - occupied) / 2.0 + thickness / 2.0;
            Ok((
                evenly_from(first, spacing, n),
                Some(spacing),
                (extent / thickness).floor() as usize,
            ))
        }
        "count" => {
            let requested = integer(
                params,
                count_key,
                if params["set2_enabled"] == true {
                    5
                } else {
                    20
                },
            )?;
            if requested == 0 {
                return Err(invalid(count_key, "choose at least one slice"));
            }
            let clearance = interlock::count_clearance(params, distribution_key, thickness)?;
            let fit = slice_count_capacity(extent, thickness, clearance);
            let n = requested.min(fit);
            if n > HOST_LIMIT {
                return Err(invalid(
                    count_key,
                    "too many planes for the host_calls budget. Reduce count.",
                ));
            }
            if n == 1 {
                Ok((vec![low + (high - low) / 2.0], None, fit))
            } else {
                let pitch = (extent - 2. * clearance.edge) / (n - 1) as f64;
                Ok((
                    evenly_from(low + clearance.edge, pitch, n),
                    Some(pitch),
                    fit,
                ))
            }
        }
        _ => Err(invalid(distribution_key, "choose `spacing` or `count`")),
    }
}

fn mesh_geometry(
    value: &Value,
    component_tree: &Value,
    bbox_min: [f64; 3],
    bbox_max: [f64; 3],
) -> Result<MeshGeometry, PluginError> {
    let positions = value
        .get("positions")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid(
                "body",
                "SolidCraft did not return mesh vertices for section checks",
            )
        })?;
    let triangles = value
        .get("triangles")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid(
                "body",
                "SolidCraft did not return mesh triangles for section checks",
            )
        })?;
    let mut positions = positions
        .iter()
        .map(|p| vec3(p))
        .collect::<Result<Vec<_>, _>>()?;
    let triangles = triangles
        .iter()
        .map(|tri| {
            let a = tri.as_array().ok_or_else(|| {
                invalid("body", "mesh triangle must contain three vertex indices")
            })?;
            if a.len() != 3 {
                return Err(invalid(
                    "body",
                    "mesh triangle must contain three vertex indices",
                ));
            }
            let mut ids = [0usize; 3];
            for (i, value) in a.iter().enumerate() {
                ids[i] = value
                    .as_u64()
                    .ok_or_else(|| invalid("body", "mesh triangle has an invalid vertex index"))?
                    as usize;
                if ids[i] >= positions.len() {
                    return Err(invalid("body", "mesh triangle refers to a missing vertex"));
                }
            }
            Ok(ids)
        })
        .collect::<Result<Vec<_>, PluginError>>()?;
    if positions.is_empty() || triangles.is_empty() {
        return Err(invalid(
            "body",
            "the selected body has no mesh triangles to section",
        ));
    }
    let component = value
        .get("component")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid("body", "SolidCraft did not identify the mesh component"))?;
    let transforms = component_world_transforms(component_tree, component)?;
    let transform = transforms
        .into_iter()
        .min_by(|a, b| {
            let score = |m: &[[f64; 4]; 4]| {
                let (lo, hi) = transformed_mesh_bounds(&positions, m);
                (0..3)
                    .map(|i| (lo[i] - bbox_min[i]).abs() + (hi[i] - bbox_max[i]).abs())
                    .sum::<f64>()
            };
            score(a).total_cmp(&score(b))
        })
        .unwrap_or(identity_matrix());
    for point in &mut positions {
        *point = transform_point(&transform, *point);
    }
    Ok(MeshGeometry {
        positions,
        triangles,
        tolerance: 0.05,
    })
}

type Matrix4 = [[f64; 4]; 4]; // column-major, matching component.list's transform

fn component_world_transforms(tree: &Value, target: u64) -> Result<Vec<Matrix4>, PluginError> {
    let components = tree
        .get("components")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("body", "SolidCraft did not return component placements"))?;
    let mut output = Vec::new();
    fn walk(
        components: &[Value],
        current: u64,
        target: u64,
        world: Matrix4,
        path: &mut Vec<u64>,
        output: &mut Vec<Matrix4>,
    ) {
        if current == target {
            output.push(world);
        }
        if path.contains(&current) {
            return;
        }
        path.push(current);
        if let Some(component) = components
            .iter()
            .find(|c| c.get("id").and_then(Value::as_u64) == Some(current))
        {
            if let Some(children) = component.get("children").and_then(Value::as_array) {
                for child in children {
                    let Some(id) = child.get("component").and_then(Value::as_u64) else {
                        continue;
                    };
                    let Some(local) = child.get("transform").and_then(matrix4) else {
                        continue;
                    };
                    walk(
                        components,
                        id,
                        target,
                        multiply_matrix(&world, &local),
                        path,
                        output,
                    );
                }
            }
        }
        path.pop();
    }
    walk(
        components,
        0,
        target,
        identity_matrix(),
        &mut Vec::new(),
        &mut output,
    );
    if output.is_empty() {
        return Err(invalid(
            "body",
            format!("mesh component {target} has no placement in the design"),
        ));
    }
    Ok(output)
}

fn matrix4(value: &Value) -> Option<Matrix4> {
    let columns = value.as_array()?;
    if columns.len() != 4 {
        return None;
    }
    let mut out = [[0.0; 4]; 4];
    for (column, c) in columns.iter().enumerate() {
        let values = c.as_array()?;
        if values.len() != 4 {
            return None;
        }
        for (row, v) in values.iter().enumerate() {
            out[column][row] = v.as_f64()?;
        }
    }
    Some(out)
}

fn identity_matrix() -> Matrix4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn multiply_matrix(a: &Matrix4, b: &Matrix4) -> Matrix4 {
    let mut out = [[0.0; 4]; 4];
    for col in 0..4 {
        for row in 0..4 {
            out[col][row] = (0..4).map(|k| a[k][row] * b[col][k]).sum();
        }
    }
    out
}

fn transform_point(matrix: &Matrix4, point: [f64; 3]) -> [f64; 3] {
    let p = [point[0], point[1], point[2], 1.0];
    let mut out = [0.0; 3];
    for row in 0..3 {
        out[row] = (0..4).map(|col| matrix[col][row] * p[col]).sum();
    }
    out
}

fn transformed_mesh_bounds(points: &[[f64; 3]], matrix: &Matrix4) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for point in points {
        let p = transform_point(matrix, *point);
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    (min, max)
}

// Host section fitting refuses a plane that misses the mesh. Check triangle
// crossings first so empty layers never invoke a failing command and abort the
// whole plugin transaction. A tiny offset avoids planes coincident with mesh
// vertices and edges, where otherwise-valid sections can be numerically
// degenerate.
fn avoid_mesh_vertex_plane(mesh: &MeshGeometry, normal: [f64; 3], offset: f64) -> f64 {
    let epsilon = (mesh.tolerance * 1e-4).max(1e-6);
    let touches_vertex = mesh
        .positions
        .iter()
        .any(|point| (dot(*point, normal) - offset).abs() <= epsilon);
    if mesh_plane_crosses_triangles(mesh, normal, offset) && !touches_vertex {
        return offset;
    }
    for step in 1..=16 {
        let delta = epsilon * step as f64;
        for candidate in [offset + delta, offset - delta] {
            let touches_vertex = mesh
                .positions
                .iter()
                .any(|point| (dot(*point, normal) - candidate).abs() <= epsilon);
            if !touches_vertex && mesh_plane_crosses_triangles(mesh, normal, candidate) {
                return candidate;
            }
        }
    }
    offset
}

fn mesh_plane_crosses_triangles(mesh: &MeshGeometry, normal: [f64; 3], offset: f64) -> bool {
    let epsilon = (mesh.tolerance * 1e-6).max(1e-7);
    mesh.triangles.iter().any(|tri| {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for index in tri {
            let d = dot(mesh.positions[*index], normal) - offset;
            low = low.min(d);
            high = high.max(d);
        }
        low < -epsilon && high > epsilon
    })
}

// Stitch triangle-plane intersections without bridging open or branched contours.
fn mesh_section_loops(
    mesh: &MeshGeometry,
    normal: [f64; 3],
    axes: ([f64; 3], [f64; 3]),
    offset: f64,
) -> Option<Vec<Vec<[f64; 2]>>> {
    // Triangle intersections need stricter matching than nominal dimensional checks.
    const JOIN_MM: f64 = 1e-5;
    let distances: Vec<_> = mesh
        .positions
        .iter()
        .map(|&point| dot(point, normal) - offset)
        .collect();
    let mut points = Vec::<[f64; 2]>::new();
    let mut neighbors = Vec::<Vec<usize>>::new();
    let mut cells = std::collections::BTreeMap::<(i64, i64), Vec<usize>>::new();
    for triangle in &mesh.triangles {
        let distances = triangle.map(|index| distances[index]);
        if distances.iter().all(|d| *d >= 0.0) || distances.iter().all(|d| *d <= 0.0) {
            continue;
        }
        let mut edge = Vec::with_capacity(2);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (distances[i] < 0.0) == (distances[j] < 0.0) {
                continue;
            }
            let a = mesh.positions[triangle[i]];
            let b = mesh.positions[triangle[j]];
            let fraction = distances[i] / (distances[i] - distances[j]);
            let world = std::array::from_fn(|axis| a[axis] + fraction * (b[axis] - a[axis]));
            let point = [dot(world, axes.0), dot(world, axes.1)];
            if !point.iter().copied().all(precise_mm) {
                return None;
            }
            let x = (point[0] / JOIN_MM).floor() as i64;
            let y = (point[1] / JOIN_MM).floor() as i64;
            let existing = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (x.saturating_add(dx), y.saturating_add(dy))))
                .filter_map(|cell| cells.get(&cell))
                .flatten()
                .copied()
                .find(|&index| distance2(points[index], point) <= JOIN_MM * JOIN_MM);
            let index = existing.unwrap_or_else(|| {
                let index = points.len();
                points.push(point);
                neighbors.push(Vec::with_capacity(2));
                cells.entry((x, y)).or_default().push(index);
                index
            });
            edge.push(index);
        }
        let [a, b] = edge.as_slice() else { return None };
        if a != b && !neighbors[*a].contains(b) {
            neighbors[*a].push(*b);
            neighbors[*b].push(*a);
        }
    }
    if neighbors
        .iter()
        .any(|links| !links.is_empty() && links.len() != 2)
    {
        return None;
    }
    let mut loops = Vec::new();
    let mut visited = vec![false; points.len()];
    for start in 0..points.len() {
        if visited[start] || neighbors[start].is_empty() {
            continue;
        }
        let mut contour = vec![points[start]];
        visited[start] = true;
        let (mut previous, mut next) = (start, neighbors[start][0]);
        while next != start {
            if visited[next] {
                return None;
            }
            visited[next] = true;
            contour.push(points[next]);
            let links = &neighbors[next];
            (previous, next) = (
                next,
                if links[0] == previous {
                    links[1]
                } else {
                    links[0]
                },
            );
        }
        if contour.len() < 3 {
            return None;
        }
        loops.push(contour);
    }
    (!loops.is_empty()).then_some(loops)
}

fn parse_slice_omissions(
    params: &Value,
    key: &str,
    count: usize,
) -> Result<std::collections::HashSet<usize>, PluginError> {
    let Some(value) = params.get(key) else {
        return Ok(std::collections::HashSet::new());
    };
    let Some(text) = value.as_str() else {
        return Err(invalid(
            key,
            "enter slice numbers as a comma-separated list, such as `2,5-7`",
        ));
    };
    let mut omitted = std::collections::HashSet::new();
    if text.trim().is_empty() {
        return Ok(omitted);
    }
    for token in text.split(',') {
        let token = token.trim();
        if token.is_empty() {
            return Err(invalid(
                key,
                "empty entries are not valid; use numbers or ranges such as `2,5-7`",
            ));
        }
        let (first, last) = if let Some((a, b)) = token.split_once('-') {
            let first = a
                .trim()
                .parse::<usize>()
                .map_err(|_| invalid(key, format!("`{token}` is not a valid slice range")))?;
            let last = b
                .trim()
                .parse::<usize>()
                .map_err(|_| invalid(key, format!("`{token}` is not a valid slice range")))?;
            (first, last)
        } else {
            let n = token
                .parse::<usize>()
                .map_err(|_| invalid(key, format!("`{token}` is not a valid slice number")))?;
            (n, n)
        };
        if first == 0 || last == 0 || first > last || last > count {
            return Err(invalid(
                key,
                format!("`{token}` must be an ascending range within 1-{count}"),
            ));
        }
        omitted.extend(first..=last);
    }
    Ok(omitted)
}

fn slice_diagnostics_json(diagnostics: &[SliceDiagnostic]) -> Vec<Value> {
    diagnostics.iter().map(|d|json!({"set":d.set.to_string(),"slice":d.slice_number,"offset_mm":d.offset_mm,"kind":d.kind,"detail":d.detail})).collect()
}

fn slice_diagnostic_summary(diagnostics: &[SliceDiagnostic]) -> String {
    let reportable: Vec<&SliceDiagnostic> = diagnostics
        .iter()
        .filter(|d| !matches!(d.kind, "omitted" | "section_recovered"))
        .collect();
    let omitted = diagnostics.iter().filter(|d| d.kind == "omitted").count();
    if reportable.is_empty() && omitted == 0 {
        return String::new();
    }
    let empty = reportable.iter().filter(|d| d.kind == "empty").count();
    let invalid = reportable.iter().filter(|d| d.kind == "invalid").count();
    let thin = reportable.iter().filter(|d| d.kind == "thin").count();
    let radial_miss = reportable
        .iter()
        .filter(|d| d.kind == "radial_miss")
        .count();
    let mut counts = Vec::new();
    if empty > 0 {
        counts.push(format!("{empty} empty section(s) skipped"));
    }
    if invalid > 0 {
        counts.push(format!("{invalid} invalid section(s) skipped"));
    }
    if thin > 0 {
        counts.push(format!("{thin} thin profile(s) flagged"));
    }
    if radial_miss > 0 {
        counts.push(format!("{radial_miss} radial rib(s) missed"));
    }
    if omitted > 0 {
        counts.push(format!("{omitted} slice(s) omitted by request"));
    }
    if reportable.is_empty() {
        return format!("Slice diagnostics: {}.", counts.join(", "));
    }
    let details = reportable
        .iter()
        .take(6)
        .map(|d| {
            if d.kind == "radial_miss" {
                return d.detail.clone();
            }
            format!(
                "{}-{} {} at {:.3} mm: {}",
                d.set, d.slice_number, d.kind, d.offset_mm, d.detail
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let remaining = reportable.len().saturating_sub(6);
    format!(
        "Slice diagnostics: {}. {}{}",
        counts.join(", "),
        details,
        if remaining > 0 {
            format!("; and {remaining} more")
        } else {
            String::new()
        }
    )
}

fn combined_warning(
    diagnostics: &[SliceDiagnostic],
    dowels: &DowelPlacement,
    islands: &[DowelIsland],
    unsupported: &[String],
    interlock: &str,
) -> String {
    [
        slice_diagnostic_summary(diagnostics),
        dowel_warning(dowels, islands),
        interlock.to_string(),
        if unsupported.is_empty() {
            String::new()
        } else {
            format!(
                "No material overlap with the preceding assembly layer: {}.",
                unsupported.join(", ")
            )
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn slice_part_label(set: char, slice: &SliceBody, island_index: usize) -> String {
    let number = slice.slice_number;
    if slice.islands.len() > 1 {
        format!("{set}-{number}.{}", island_index + 1)
    } else {
        format!("{set}-{number}")
    }
}

fn unsupported_assembly_islands(slices: &[SliceBody]) -> Vec<String> {
    let mut unsupported = Vec::new();
    let mut preceding: Vec<Option<SliceProfile>> = Vec::new();
    for slice in slices {
        let profiles: Vec<_> = slice
            .islands
            .iter()
            .map(|island| profile_segments(&island.profile).ok())
            .collect();
        if !preceding.is_empty() && preceding.iter().all(Option::is_some) {
            for (index, profile) in profiles.iter().enumerate() {
                if let Some(profile) = profile {
                    if !preceding
                        .iter()
                        .flatten()
                        .any(|other| profiles_overlap(profile, other))
                    {
                        unsupported.push(slice_part_label('A', slice, index));
                    }
                }
            }
        }
        preceding = profiles;
    }
    unsupported
}

fn profiles_overlap(a: &SliceProfile, b: &SliceProfile) -> bool {
    let low = a.min_y.max(b.min_y);
    let high = a.max_y.min(b.max_y);
    if low >= high || a.min_x.max(b.min_x) >= a.max_x.min(b.max_x) {
        return false;
    }

    fn crossings(profile: &SliceProfile, y: f64) -> Vec<f64> {
        let mut xs = Vec::new();
        for edge in &profile.segments {
            if (edge.a[1] > y) != (edge.b[1] > y) {
                let t = (y - edge.a[1]) / (edge.b[1] - edge.a[1]);
                xs.push(edge.a[0] + t * (edge.b[0] - edge.a[0]));
            }
        }
        xs.sort_unstable_by(f64::total_cmp);
        xs
    }

    let overlap_at = |y| {
        let a = crossings(a, y);
        let b = crossings(b, y);
        let mut a = a.chunks_exact(2).peekable();
        let mut b = b.chunks_exact(2).peekable();
        while let (Some(left), Some(right)) = (a.peek(), b.peek()) {
            if left[0].max(right[0]) < left[1].min(right[1]) {
                return true;
            }
            if left[1] < right[1] {
                a.next();
            } else {
                b.next();
            }
        }
        false
    };

    let mut levels = vec![low, high];
    levels.extend(
        a.segments
            .iter()
            .chain(&b.segments)
            .flat_map(|edge| [edge.a[1], edge.b[1]])
            .filter(|y| low < *y && *y < high),
    );
    levels.sort_unstable_by(f64::total_cmp);
    levels.dedup();
    if levels
        .windows(2)
        .any(|ys| overlap_at((ys[0] + ys[1]) / 2.0))
    {
        return true;
    }

    // A strict boundary crossing can create overlap between sampled scanlines.
    a.segments.iter().any(|left| {
        b.segments.iter().any(|right| {
            let c = orientation(left.a, left.b, right.a);
            let d = orientation(left.a, left.b, right.b);
            let a = orientation(right.a, right.b, left.a);
            let b = orientation(right.a, right.b, left.b);
            c * d < 0.0 && a * b < 0.0
        })
    })
}

fn diagnose_thin_slices(
    set1: &[SliceBody],
    set2: &[SliceBody],
    axes1: ([f64; 3], [f64; 3]),
    axes2: ([f64; 3], [f64; 3]),
    thickness: f64,
    diagnostics: &mut Vec<SliceDiagnostic>,
) -> Result<(), PluginError> {
    let design = run_json(
        "document.inspect",
        json!({"bodies":true,"measure":true,"timeline":false}),
    )?;
    let bodies = design
        .get("bodies")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid(
                "body",
                "SolidCraft did not return generated slice bounds for diagnostics",
            )
        })?;
    for (slices, axes, set_label) in [(set1, axes1, 'A'), (set2, axes2, 'B')] {
        for slice in slices {
            let mut min_width = f64::INFINITY;
            for name in &slice.body_names {
                let Some(body) = bodies
                    .iter()
                    .find(|b| b.get("name").and_then(Value::as_str) == Some(name))
                else {
                    continue;
                };
                let Ok((min, max)) = bbox(body) else { continue };
                let (width, height) = projected_box_spans(min, max, axes);
                min_width = min_width.min(width.min(height));
            }
            if min_width.is_finite() && min_width + 1e-6 < thickness {
                diagnostics.push(SliceDiagnostic{set:set_label,slice_number:slice.slice_number,offset_mm:slice.offset_mm,kind:"thin",detail:format!("minimum projected profile span is {:.3} mm, below the {:.3} mm material thickness (bounding-box estimate)",min_width,thickness)});
            }
        }
    }
    Ok(())
}

fn projected_box_spans(min: [f64; 3], max: [f64; 3], axes: ([f64; 3], [f64; 3])) -> (f64, f64) {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for x in [min[0], max[0]] {
        for y in [min[1], max[1]] {
            for z in [min[2], max[2]] {
                let p = [x, y, z];
                for (i, axis) in [axes.0, axes.1].iter().enumerate() {
                    let v = dot(p, *axis);
                    low[i] = low[i].min(v);
                    high[i] = high[i].max(v);
                }
            }
        }
    }
    (high[0] - low[0], high[1] - low[1])
}

// A closed box has two triangles on each of its six bounding planes.
fn box_sections_repeat(mesh: &MeshGeometry, normal: [f64; 3]) -> bool {
    if mesh.triangles.len() != 12 || !normal.iter().any(|v| v.abs() > 1. - 1e-14) {
        return false;
    }
    let mut faces = [0; 6];
    let bounds = [0, 1, 2].map(|i| {
        mesh.positions
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
                [lo.min(p[i]), hi.max(p[i])]
            })
    });
    for tri in &mesh.triangles {
        let points = tri.map(|idx| mesh.positions[idx]);
        let mut face = None;
        for axis in 0..3 {
            let [lo, hi] = bounds[axis];
            if hi - lo <= LINEAR_MM
                || points
                    .iter()
                    .any(|p| (p[axis] - lo).abs().min((p[axis] - hi).abs()) > 1e-8)
            {
                return false;
            }
            if points
                .iter()
                .all(|p| (p[axis] - points[0][axis]).abs() < 1e-8)
            {
                face = Some(2 * axis + usize::from((points[0][axis] - hi).abs() < 1e-8));
            }
        }
        let Some(face) = face else {
            return false;
        };
        faces[face] += 1;
    }
    faces == [2; 6]
}

fn create_slice_set(
    source: &str,
    mesh: &MeshGeometry,
    set: usize,
    normal: [f64; 3],
    axes: ([f64; 3], [f64; 3]),
    positions: &[f64],
    thickness: f64,
    capture: bool,
    hollowed: bool,
    omitted: &std::collections::HashSet<usize>,
    repair_limit: f64,
    sketches: &mut Vec<String>,
    generated_features: &mut Vec<String>,
    diagnostics: &mut Vec<SliceDiagnostic>,
    reusable: Option<&[SliceBody]>,
    stack_preview_step: Option<usize>,
) -> Result<Vec<SliceBody>, PluginError> {
    let mut slices: Vec<SliceBody> = Vec::new();
    let mut fine_mesh = None;
    let repeat = stack_preview_step.is_some() && box_sections_repeat(mesh, normal);
    let mut previous_parts = 0;
    for (i, offset) in positions.iter().enumerate() {
        let slice_number = i + 1;
        let set_label = if set == 1 { 'A' } else { 'B' };
        if omitted.contains(&slice_number) {
            diagnostics.push(SliceDiagnostic {
                set: set_label,
                slice_number,
                offset_mm: *offset,
                kind: "omitted",
                detail: "Omitted by request.".into(),
            });
            continue;
        }
        let name = regeneration::label(format!("Stack Set {set} Slice {:03}", i + 1));
        if let Some(existing) =
            reusable.and_then(|slices| slices.iter().find(|slice| slice.offset_mm == *offset))
        {
            let mut reused = existing.clone();
            reused.slice_number = slice_number;
            slices.push(reused);
            continue;
        }
        let safe_offset = avoid_mesh_vertex_plane(mesh, normal, *offset);
        if !mesh_plane_crosses_triangles(mesh, normal, safe_offset) {
            diagnostics.push(SliceDiagnostic {
                set: set_label,
                slice_number,
                offset_mm: *offset,
                kind: "empty",
                detail:
                    "The requested layer does not cross the model surface; empty slice skipped."
                        .into(),
            });
            continue;
        }
        let hidden = stack_preview_step.is_some_and(|step| step > 0 && previous_parts >= step);
        // Reuse the first exact section within a box preview.
        if repeat && !slices.is_empty() && slices[0].islands.len() == 1 {
            let first = &slices[0].islands[0].profile;
            if let Some(edges) = contour_outline(first).filter(|e| {
                e.len() == 4
                    && first.entities.len() == 4
                    && part_width(first).min(part_height(first)) >= thickness
            }) {
                let mut layer = slices[0].clone();
                layer.slice_number = slice_number;
                layer.offset_mm = *offset;
                layer.plane_offset_mm = safe_offset;
                layer.body_names.clear();
                if !hidden {
                    let points = edges.iter().map(|edge| edge.a).collect::<Vec<_>>();
                    let (_, _, names) = create_slice(
                        source,
                        normal,
                        axes,
                        safe_offset,
                        thickness,
                        &name,
                        false,
                        false,
                        slice_number,
                        repair_limit,
                        sketches,
                        generated_features,
                        Some(&[points]),
                        false,
                    )?
                    .ok_or_else(|| invalid("assembly_step", format!("Unable to preview {name}")))?;
                    layer.body_names = names;
                }
                layer.islands[0].names.clone_from(&layer.body_names);
                previous_parts += layer.islands.len();
                slices.push(layer);
                continue;
            }
        }
        let mut result = create_slice(
            source,
            normal,
            axes,
            safe_offset,
            thickness,
            &name,
            capture,
            hollowed,
            slice_number,
            repair_limit,
            sketches,
            generated_features,
            None,
            hidden,
        );
        if matches!(&result, Ok(None)) || result.as_ref().is_err_and(is_invalid_section_error) {
            let recovery_mesh = if hollowed && capture {
                if fine_mesh.is_none() {
                    let (min, max) = transformed_mesh_bounds(&mesh.positions, &identity_matrix());
                    let value = run_json("model.mesh", json!({"body":source,"tolerance":0.005}))?;
                    let components =
                        run_json("component.list", json!({"bodies":true,"compact":false}))?;
                    fine_mesh = Some(mesh_geometry(&value, &components, min, max)?);
                }
                fine_mesh.as_ref().unwrap()
            } else {
                mesh
            };
            if let Some(loops) = mesh_section_loops(recovery_mesh, normal, axes, safe_offset) {
                result = create_slice(
                    source,
                    normal,
                    axes,
                    safe_offset,
                    thickness,
                    &name,
                    capture,
                    hollowed,
                    slice_number,
                    repair_limit,
                    sketches,
                    generated_features,
                    Some(&loops),
                    hidden,
                );
            }
        }
        match result {
            Ok(Some((profile, islands, body_names))) => {
                previous_parts += islands.len();
                slices.push(SliceBody {
                    slice_number,
                    offset_mm: *offset,
                    plane_offset_mm: safe_offset,
                    profile,
                    islands,
                    body_names,
                });
            }
            Ok(None) => diagnostics.push(SliceDiagnostic {
                set: set_label,
                slice_number,
                offset_mm: *offset,
                kind: "missing_profile",
                detail: "The section plane produced no closed profile; slice skipped.".into(),
            }),
            Err(error) if is_invalid_section_error(&error) => diagnostics.push(SliceDiagnostic {
                set: set_label,
                slice_number,
                offset_mm: *offset,
                kind: "invalid",
                detail: plugin_error_message(&error),
            }),
            Err(error) => return Err(error),
        }
    }
    Ok(slices)
}

fn create_slice(
    source: &str,
    normal: [f64; 3],
    axes: ([f64; 3], [f64; 3]),
    offset: f64,
    thickness: f64,
    name: &str,
    capture: bool,
    hollowed: bool,
    index: usize,
    repair_limit: f64,
    sketches: &mut Vec<String>,
    generated_features: &mut Vec<String>,
    mesh_loops: Option<&[Vec<[f64; 2]>]>,
    profiles_only: bool,
) -> Result<Option<(Option<DxfPart>, Vec<SliceIsland>, Vec<String>)>, PluginError> {
    let origin = [normal[0] * offset, normal[1] * offset, normal[2] * offset];
    let profile = format!("{name} Profile");
    let created_sketch = run_json(
        "sketch.create",
        json!({"plane":{"origin":origin,"x_dir":axes.0,"y_dir":axes.1},"name":profile}),
    )?;
    if let Some(loops) = mesh_loops {
        for points in loops {
            if let Err(error) = run_json(
                "sketch.line",
                json!({"points": points, "closed": true, "infer": false}),
            ) {
                cancel_sketch();
                return Err(error);
            }
        }
    } else {
        let fitted = match run_json("sketch.fit_curves_to_section", json!({"body":source})) {
            Ok(v) => v,
            Err(e) if is_empty_section_error(&e) => {
                cancel_sketch();
                return Ok(None);
            }
            Err(e) => {
                cancel_sketch();
                return Err(e);
            }
        };
        if fitted
            .pointer("/created/curves")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0)
            == 0
        {
            cancel_sketch();
            return Ok(None);
        }
        if let Err(e) = repair_section_profile(&profile, repair_limit) {
            cancel_sketch();
            return Err(e);
        }
    }
    let detail = if capture || hollowed {
        match run_json("sketch.inspect", json!({"sketch":profile})) {
            Ok(detail) => Some(detail),
            Err(e) => {
                cancel_sketch();
                return Err(e);
            }
        }
    } else {
        None
    };
    let material_profiles = if hollowed {
        match detail
            .as_ref()
            .ok_or_else(|| invalid("section", "SolidCraft returned no section profile details"))
            .and_then(material_profile_indices)
        {
            Ok(indices) => Some(indices),
            Err(e) => {
                cancel_sketch();
                return Err(e);
            }
        }
    } else {
        None
    };
    let (section, island_parts) = if capture {
        match sketch_profile_parts(
            detail.as_ref().unwrap(),
            index,
            material_profiles.as_deref(),
            false,
        ) {
            Ok(parts) => parts,
            Err(e) => {
                cancel_sketch();
                return Err(e);
            }
        }
    } else {
        (None, Vec::new())
    };
    if capture && (section.is_none() || island_parts.is_empty()) {
        cancel_sketch();
        return Err(invalid(
            "section",
            format!("{name} has no closed material profile"),
        ));
    }
    if profiles_only
        && island_parts.iter().all(|part| {
            part_width(part).min(part_height(part))
                > thickness + 2. * SPLINE_FLATNESS_MM + LINEAR_MM
                && cut_profile_issue(part).is_none()
        })
    {
        // A later hidden part still needs its exact outline for order, fit and nesting.
        // Build thin candidates so diagnostics can use the host's measured solid bounds.
        run_json("sketch.cancel", json!({}))?;
        let islands = island_parts
            .into_iter()
            .map(|profile| SliceIsland {
                profile,
                names: Vec::new(),
            })
            .collect();
        return Ok(Some((section, islands, Vec::new())));
    }
    let spline_section = detail.as_ref().is_some_and(|detail| {
        detail["curves"]
            .as_array()
            .is_some_and(|curves| curves.iter().any(|curve| curve["type"] == "spline"))
    });
    if hollowed
        && spline_section
        && island_parts
            .iter()
            .any(|part| cut_profile_issue(part).is_some())
    {
        // Intersecting fitted curves can introduce spurious regions in a hollow
        // section. Rebuild the slice from the original shell's closed mesh loops.
        cancel_sketch();
        return Err(invalid(
            "section",
            format!("{name} has ambiguous hollow spline boundaries"),
        ));
    }
    let extrusion_profiles =
        material_profiles.map_or_else(|| json!("all"), |indices| json!(indices));
    let mut extrude_params = json!({"sketch":profile,"profiles":extrusion_profiles,"distance":thickness,"direction":"symmetric","operation":"new","name":name,"body_name":name});
    if hollowed || spline_section {
        extrude_params["exact_regions"] = json!(true);
    }
    let extruded = match run_json("solid.extrude", extrude_params) {
        Ok(v) => v,
        Err(e) => {
            cancel_sketch();
            if is_invalid_section_error(&e) {
                // A failed extrusion can finish its sketch before the kernel
                // refuses the solid. Clear that sketch before retrying.
                if let Some(id) = created_sketch["sketch"].as_u64() {
                    run_json(
                        "selection.delete",
                        json!({"items":[{"type":"feature","id":id}]}),
                    )?;
                }
            }
            return Err(e);
        }
    };
    let mut body_names: Vec<String> = extruded
        .get("created_bodies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if body_names.is_empty() {
        body_names.push(name.to_string());
    }
    let islands: Vec<SliceIsland> = if island_parts.len() == body_names.len() {
        island_parts
            .into_iter()
            .zip(body_names.iter())
            .map(|(profile, body)| SliceIsland {
                names: vec![body.clone()],
                profile,
            })
            .collect()
    } else if !island_parts.is_empty() {
        island_parts
            .into_iter()
            .map(|profile| SliceIsland {
                names: body_names.clone(),
                profile,
            })
            .collect()
    } else {
        section
            .clone()
            .map(|profile| {
                vec![SliceIsland {
                    names: body_names.clone(),
                    profile,
                }]
            })
            .unwrap_or_default()
    };
    sketches.push(profile);
    generated_features.push(name.to_string());
    Ok(Some((section, islands, body_names)))
}

fn is_empty_section_error(error: &PluginError) -> bool {
    let message = match error {
        PluginError::CommandFailed(failure) => format!("{} {}", failure.command, failure.reason),
        PluginError::InvalidInput(failure) | PluginError::InvalidManifest(failure) => {
            format!("{} {}", failure.field, failure.reason)
        }
        PluginError::Unsupported(message)
        | PluginError::PermissionDenied(message)
        | PluginError::LimitExceeded(message)
        | PluginError::Trap(message) => message.clone(),
        PluginError::Cancelled => return false,
    };
    let message = message.to_ascii_lowercase();
    message.contains("projects to nothing") || message.contains("project to nothing")
}

fn is_invalid_section_error(error: &PluginError) -> bool {
    match error {
        PluginError::InvalidInput(failure) => {
            failure.field.eq_ignore_ascii_case("section")
                || (failure.field.eq_ignore_ascii_case("sketch")
                    && ["profile", "curve", "open", "region"]
                        .iter()
                        .any(|needle| failure.reason.to_ascii_lowercase().contains(needle)))
        }
        PluginError::Unsupported(message) => {
            let m = message.to_ascii_lowercase();
            m.contains("section profile")
                || m.contains("no closed solid profile")
                || m.contains("invalid section")
                || m.contains("non-manifold section")
        }
        PluginError::CommandFailed(failure) => [
            "sketch.fit_curves_to_section",
            "sketch.loose_ends",
            "sketch.inspect",
            "sketch.constraint.coincident",
            "solid.extrude",
        ]
        .contains(&failure.command.as_str()),
        _ => false,
    }
}

fn plugin_error_message(error: &PluginError) -> String {
    match error {
        PluginError::CommandFailed(failure) => format!("{}: {}", failure.command, failure.reason),
        PluginError::InvalidInput(failure) | PluginError::InvalidManifest(failure) => {
            format!("{}: {}", failure.field, failure.reason)
        }
        PluginError::Unsupported(message)
        | PluginError::PermissionDenied(message)
        | PluginError::LimitExceeded(message)
        | PluginError::Trap(message) => message.clone(),
        PluginError::Cancelled => "operation cancelled".into(),
    }
}

fn repair_section_profile(sketch: &str, limit: f64) -> Result<(), PluginError> {
    let loose = run_json("sketch.loose_ends", json!({"sketch":sketch}))?;
    let list = |key: &str| {
        loose[key]
            .as_array()
            .ok_or_else(|| invalid("section", format!("Missing {key} endpoint data")))
    };
    let open = list("open")?;
    let untied = list("untied")?;
    if open.is_empty() && untied.is_empty() {
        return Ok(());
    }
    let mut ids = Vec::new();
    let mut ends = Vec::new();
    for end in open {
        ids.push(
            end["point"]
                .as_str()
                .ok_or_else(|| invalid("section", "Missing endpoint ID"))?,
        );
        ends.push(point_xy(end).ok_or_else(|| invalid("section", "Missing endpoint coordinates"))?);
    }
    let pairs = repair_pairs(&ends, limit)?;
    if !untied.is_empty() {
        run_json("sketch.loose_ends.tie", json!({"sketch":sketch}))?;
    }
    for &(i, j, _) in &pairs {
        run_json(
            "sketch.constraint.coincident",
            json!({"sketch":sketch,"a":ids[i],"b":ids[j]}),
        )?;
    }
    let remaining = run_json("sketch.loose_ends", json!({"sketch":sketch}))?;
    if ["open", "untied"]
        .iter()
        .any(|key| !remaining[*key].as_array().is_some_and(Vec::is_empty))
    {
        return Err(invalid(
            "section",
            format!("Section profile {sketch} still has loose ends after repair within {limit} mm"),
        ));
    }
    checkpoint(false)?;
    let gaps: Vec<_> = pairs
        .iter()
        .map(|(_, _, gap)| format!("{gap:.6}"))
        .collect();
    craft::plugin::log::log(
        craft::plugin::log::Level::Info,
        &format!(
            "{sketch}: tied {} touching endpoints, closed gaps in mm: [{}]",
            untied.len(),
            gaps.join(", ")
        ),
    );
    Ok(())
}

fn point_xy(point: &Value) -> Option<[f64; 2]> {
    for key in ["position", "coordinates", "at", "xy"] {
        if let Some(a) = point.get(key).and_then(Value::as_array) {
            if a.len() >= 2 {
                if let (Some(x), Some(y)) = (a[0].as_f64(), a[1].as_f64()) {
                    return Some([x, y]);
                }
            }
        }
        if let Some(o) = point.get(key) {
            if let (Some(x), Some(y)) = (
                o.get("x").and_then(Value::as_f64),
                o.get("y").and_then(Value::as_f64),
            ) {
                return Some([x, y]);
            }
        }
    }
    if let (Some(x), Some(y)) = (
        point.get("x").and_then(Value::as_f64),
        point.get("y").and_then(Value::as_f64),
    ) {
        return Some([x, y]);
    }
    None
}

fn distance2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn sketch_profile_parts(
    detail: &Value,
    slice: usize,
    material_profiles: Option<&[usize]>,
    recover_trimmed: bool,
) -> Result<(Option<DxfPart>, Vec<DxfPart>), PluginError> {
    let curves = detail
        .get("curves")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("section", "SolidCraft returned no sketch curves"))?;
    let profile_groups = detail
        .get("profiles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut all_outer_ids = std::collections::HashSet::new();
    let mut all_hole_ids = std::collections::HashSet::new();
    let mut islands = Vec::new();
    for (index, group) in profile_groups.iter().enumerate() {
        let profile_index = group
            .get("index")
            .and_then(Value::as_u64)
            .map_or(index, |value| value as usize);
        if material_profiles.is_some_and(|indices| !indices.contains(&profile_index)) {
            continue;
        }
        let mut outer_ids = std::collections::HashSet::new();
        let mut hole_ids = std::collections::HashSet::new();
        if let Some(ids) = group.get("curves") {
            collect_curve_ids(ids, &mut outer_ids);
        }
        if let Some(ids) = group.get("holes") {
            collect_curve_ids(ids, &mut hole_ids);
        }
        all_outer_ids.extend(outer_ids.iter().cloned());
        all_hole_ids.extend(hole_ids.iter().cloned());
        let mut island = part_from_curve_ids(curves, slice, &outer_ids, &hole_ids)?;
        if recover_trimmed {
            if let Some(issue) = island
                .as_ref()
                .map_or(Some("missing edges"), cut_profile_issue)
            {
                island = trimmed_section_profile(curves, group, slice)?;
                if island
                    .as_ref()
                    .is_none_or(|part| cut_profile_issue(part).is_some())
                {
                    return Err(invalid(
                        "section",
                        format!("Slice {slice} profile {profile_index}: {issue}"),
                    ));
                }
            }
        }
        if let Some(island) = island {
            islands.push(island);
        }
    }
    let section = if recover_trimmed {
        None
    } else {
        part_from_curve_ids(curves, slice, &all_outer_ids, &all_hole_ids)?
    };
    if islands.is_empty() {
        if let Some(part) = section.clone() {
            islands.push(part);
        }
    }
    Ok((section, islands))
}

fn cut_profile_issue(part: &DxfPart) -> Option<&'static str> {
    if !part.entities.iter().any(|e| e.layer == "OUTLINE") {
        return Some("missing outer edges");
    }
    for layer in ["OUTLINE", "HOLES"] {
        let Ok(edges) = boundary_segments(
            part.entities
                .iter()
                .filter(|e| e.layer == layer && e.kind != "CIRCLE"),
        ) else {
            return Some("unsupported edges");
        };
        if let Err(issue) = sheet_export::cut_rings(edges) {
            return Some(issue);
        }
    }
    part_material_area(part)
        .is_none()
        .then_some("invalid material area")
}

fn trimmed_section_profile(
    curves: &[Value],
    group: &Value,
    slice: usize,
) -> Result<Option<DxfPart>, PluginError> {
    let entities = (|| {
        let outer = group["outer_pieces"].as_array()?;
        let holes = group["hole_pieces"].as_array()?;
        if holes.len() != group["holes"].as_array()?.len() {
            return None;
        }
        let mut entities = Vec::new();
        let loops = std::iter::once((Some(outer), "OUTLINE"))
            .chain(holes.iter().map(|hole| (hole.as_array(), "HOLES")));
        for (pieces, layer) in loops {
            let mut segments = Vec::new();
            for piece in pieces? {
                let id = piece["curve"].as_str()?;
                let curve = curves
                    .iter()
                    .find(|curve| curve["id"].as_str() == Some(id))?;
                let point = |key: &str| Some([piece[key][0].as_f64()?, piece[key][1].as_f64()?]);
                let a = point("start")?;
                let b = point("end")?;
                match curve["type"].as_str()? {
                    "line" => {
                        if distance2(a, b) > 1e-10 {
                            segments.push(BoundarySegment { a, b });
                        }
                    }
                    "spline" => {
                        let points = spline_polyline(curve, Some([a, b]))?;
                        segments.extend(
                            points
                                .windows(2)
                                .map(|p| BoundarySegment { a: p[0], b: p[1] }),
                        );
                    }
                    _ => return None,
                }
            }
            if segments.len() < 3
                || (0..segments.len())
                    .any(|i| distance2(segments[i].b, segments[(i + 1) % segments.len()].a) > 1e-10)
            {
                return None;
            }
            let mut pairs = vec![(90, segments.len().to_string()), (70, "1".into())];
            for BoundarySegment { a: [x, y], .. } in segments {
                pairs.push((10, x.to_string()));
                pairs.push((20, y.to_string()));
            }
            entities.push(DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: layer.into(),
                pairs,
            });
        }
        Some(entities)
    })();
    entities.map_or(Ok(None), |entities| section_part(entities, slice))
}

fn part_from_curve_ids(
    curves: &[Value],
    slice: usize,
    outer_ids: &std::collections::HashSet<String>,
    hole_ids: &std::collections::HashSet<String>,
) -> Result<Option<DxfPart>, PluginError> {
    let mut entities = Vec::new();
    for curve in curves {
        if curve
            .get("construction")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        if let Some(id) = curve.get("id").and_then(Value::as_str) {
            let layer = if hole_ids.contains(id) {
                "HOLES"
            } else if outer_ids.contains(id) {
                "OUTLINE"
            } else {
                continue;
            };
            entities.push(sketch_curve_entity(curve, layer)?);
        }
    }
    if entities.len() != outer_ids.union(hole_ids).count() {
        return Err(invalid(
            "section",
            format!("Slice {slice} profile is missing referenced edges"),
        ));
    }
    section_part(entities, slice)
}

fn section_part(entities: Vec<DxfEntity>, slice: usize) -> Result<Option<DxfPart>, PluginError> {
    let mut bounds = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for entity in &entities {
        include_entity_bounds(entity, &mut bounds)?;
    }
    if entities.is_empty() || !bounds.0.is_finite() {
        return Ok(None);
    }
    Ok(Some(DxfPart {
        slice,
        label: String::new(),
        entities,
        min_x: bounds.0,
        min_y: bounds.1,
        max_x: bounds.2,
        max_y: bounds.3,
    }))
}

fn collect_curve_ids(value: &Value, ids: &mut std::collections::HashSet<String>) {
    match value {
        Value::String(s) => {
            ids.insert(s.clone());
        }
        Value::Array(values) => {
            for value in values {
                collect_curve_ids(value, ids);
            }
        }
        _ => {}
    }
}

fn material_profile_indices(detail: &Value) -> Result<Vec<usize>, PluginError> {
    let groups = detail
        .get("profiles")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid(
                "section",
                "SolidCraft returned no section profiles for hollow slicing",
            )
        })?;
    if groups.is_empty() {
        return Err(invalid(
            "section",
            "SolidCraft returned no section profiles for hollow slicing",
        ));
    }
    let outer_ids: Vec<std::collections::HashSet<String>> = groups
        .iter()
        .map(|group| {
            let mut ids = std::collections::HashSet::new();
            if let Some(curves) = group.get("curves") {
                collect_curve_ids(curves, &mut ids);
            }
            ids
        })
        .collect();
    let mut parents = vec![None; groups.len()];
    for (child, loop_ids) in outer_ids.iter().enumerate() {
        for (parent, group) in groups.iter().enumerate() {
            if child == parent {
                continue;
            }
            let Some(holes) = group.get("holes").and_then(Value::as_array) else {
                continue;
            };
            if holes.iter().any(|hole| {
                let mut ids = std::collections::HashSet::new();
                collect_curve_ids(hole, &mut ids);
                ids == *loop_ids
            }) {
                parents[child] = Some(parent);
                break;
            }
        }
    }
    let mut selected = Vec::new();
    for i in 0..groups.len() {
        let mut depth = 0usize;
        let mut parent = parents[i];
        let mut seen = std::collections::HashSet::new();
        while let Some(index) = parent {
            if !seen.insert(index) {
                break;
            }
            depth += 1;
            parent = parents[index];
        }
        if depth % 2 == 0 {
            selected.push(
                groups[i]
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or(i as u64) as usize,
            );
        }
    }
    if selected.is_empty() {
        return Err(invalid(
            "section",
            "SolidCraft returned no material regions for hollow slicing",
        ));
    }
    Ok(selected)
}

fn sketch_curve_entity(curve: &Value, layer: &str) -> Result<DxfEntity, PluginError> {
    let kind = curve.get("type").and_then(Value::as_str).unwrap_or("");
    let point = |key: &str| -> Result<[f64; 2], PluginError> {
        let a = curve
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("section", format!("section {kind} has no {key}")))?;
        if a.len() < 2 {
            return Err(invalid(
                "section",
                format!("section {kind} has an invalid {key}"),
            ));
        }
        Ok([
            a[0].as_f64()
                .ok_or_else(|| invalid("section", "invalid section coordinate"))?,
            a[1].as_f64()
                .ok_or_else(|| invalid("section", "invalid section coordinate"))?,
        ])
    };
    let num = |key: &str| {
        curve
            .get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| invalid("section", format!("section {kind} has no {key}")))
    };
    let entity = match kind {
        "line" => {
            let a = point("start_at")?;
            let b = point("end_at")?;
            DxfEntity {
                kind: "LINE".into(),
                layer: layer.into(),
                pairs: vec![
                    (10, a[0].to_string()),
                    (20, a[1].to_string()),
                    (11, b[0].to_string()),
                    (21, b[1].to_string()),
                ],
            }
        }
        "circle" => {
            let c = point("center_at")?;
            DxfEntity {
                kind: "CIRCLE".into(),
                layer: layer.into(),
                pairs: vec![
                    (10, c[0].to_string()),
                    (20, c[1].to_string()),
                    (40, num("radius")?.abs().to_string()),
                ],
            }
        }
        "arc" => {
            let c = point("center_at")?;
            let start = point("start_at")?;
            let end = point("end_at")?;
            let clockwise = curve
                .get("clockwise")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let a0 = (start[1] - c[1]).atan2(start[0] - c[0]);
            let a1 = (end[1] - c[1]).atan2(end[0] - c[0]);
            let mut magnitude = if clockwise {
                (a0 - a1).rem_euclid(std::f64::consts::TAU)
            } else {
                (a1 - a0).rem_euclid(std::f64::consts::TAU)
            };
            if magnitude < 1e-10 {
                magnitude = std::f64::consts::TAU;
            }
            let sweep = if clockwise { -magnitude } else { magnitude };
            let radius = num("radius")?.abs();
            let steps = ((sweep.abs().to_degrees() / 5.0).ceil() as usize).max(1);
            let mut pairs = Vec::with_capacity((steps + 1) * 2 + 2);
            pairs.extend([(90, (steps + 1).to_string()), (70, "0".into())]);
            for i in 0..=steps {
                let angle = a0 + sweep * i as f64 / steps as f64;
                pairs.push((10, (c[0] + radius * angle.cos()).to_string()));
                pairs.push((20, (c[1] + radius * angle.sin()).to_string()));
            }
            DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: layer.into(),
                pairs,
            }
        }
        "ellipse" => {
            let c = point("center_at")?;
            let major = point("major_at")?;
            let rx = (major[0] - c[0]).hypot(major[1] - c[1]);
            let ry = num("minor_radius")?.abs();
            if rx <= 1e-12 || ry <= 1e-12 {
                return Err(invalid("section", "section ellipse has zero radius"));
            }
            let theta = (major[1] - c[1]).atan2(major[0] - c[0]);
            let steps = 96usize;
            let mut pairs = vec![(90, steps.to_string()), (70, "1".into())];
            for i in 0..steps {
                let t = std::f64::consts::TAU * i as f64 / steps as f64;
                let x = c[0] + rx * t.cos() * theta.cos() - ry * t.sin() * theta.sin();
                let y = c[1] + rx * t.cos() * theta.sin() + ry * t.sin() * theta.cos();
                pairs.push((10, x.to_string()));
                pairs.push((20, y.to_string()));
            }
            DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: layer.into(),
                pairs,
            }
        }
        "spline" => {
            let points = spline_polyline(curve, None).ok_or_else(|| {
                PluginError::Unsupported(
                    "Section spline cannot be converted within 0.005 mm. Expected a nonperiodic spline with valid fit or control data.".into(),
                )
            })?;
            let mut pairs = vec![(90, points.len().to_string()), (70, "0".into())];
            for [x, y] in points {
                pairs.push((10, x.to_string()));
                pairs.push((20, y.to_string()));
            }
            DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: layer.into(),
                pairs,
            }
        }
        other => {
            return Err(PluginError::Unsupported(format!(
                "Sheet export cannot convert section curve type `{other}`"
            )));
        }
    };
    Ok(entity)
}

const SPLINE_FLATNESS_MM: f64 = 0.0025;

fn spline_polyline(curve: &Value, trim: Option<[[f64; 2]; 2]>) -> Option<Vec<[f64; 2]>> {
    let spline = curved::Spline::from_curve(curve, |[x, y]| [x, y, 0.])?;
    let xy = |point| {
        let [x, y, _] = curved::cartesian(point);
        [x, y]
    };
    let mut range = [0., 1.];
    let mut reverse = false;
    if let Some([a, b]) = trim {
        let first = xy(*spline.points.first()?);
        let last = xy(*spline.points.last()?);
        let close = |p, q| distance2(p, q) <= 1e-16;
        if close(a, last) && close(b, first) && !close(first, last) {
            reverse = true;
        } else if !(close(a, first) && close(b, last)) {
            // The host can report free-form trims as arc-length fractions.
            // Locate endpoints in knot space only on a monotone coordinate.
            let points: Vec<_> = spline.points.iter().copied().map(xy).collect();
            let axis = (0..2).find(|&axis| {
                first[axis] != last[axis]
                    && (points.windows(2).all(|p| p[0][axis] <= p[1][axis])
                        || points.windows(2).all(|p| p[0][axis] >= p[1][axis]))
            })?;
            let increasing = first[axis] < last[axis];
            let at = |t| xy(spline.at(t, false));
            for (i, end) in [a, b].into_iter().enumerate() {
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..48 {
                    let mid = lo + (hi - lo) / 2.0;
                    if (at(mid)[axis] < end[axis]) == increasing {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let t = lo + (hi - lo) / 2.0;
                if distance2(at(t), end) > SPLINE_FLATNESS_MM.powi(2) {
                    return None;
                }
                range[i] = t;
            }
            if range[0] > range[1] {
                reverse = true;
                range.swap(0, 1);
            }
        }
    }

    let mut vertices = Vec::new();
    for (lo, hi, mut controls) in spline.bezier_spans() {
        let [a, b] = [range[0].max(lo), range[1].min(hi)];
        if a >= b {
            continue;
        }
        if b < hi {
            (controls, _) = split_spline_span(controls, (b - lo) / (hi - lo));
        }
        if a > lo {
            (_, controls) = split_spline_span(controls, (a - lo) / (b - lo));
        }
        let start = xy(controls[0]);
        if let Some(&last) = vertices.last() {
            if distance2(last, start) > 1e-16 {
                return None;
            }
        } else {
            vertices.push(start);
        }
        flatten_spline_span(controls, &mut vertices, 0)?;
    }
    if vertices.len() < 2 {
        return None;
    }
    if let Some([a, b]) = trim {
        if reverse {
            vertices.reverse();
        }
        vertices[0] = a;
        *vertices.last_mut()? = b;
    }
    Some(vertices)
}

fn split_spline_span(mut level: Vec<[f64; 4]>, t: f64) -> (Vec<[f64; 4]>, Vec<[f64; 4]>) {
    let mut left = vec![level[0]];
    let mut right = vec![level[level.len() - 1]];
    for n in (1..level.len()).rev() {
        for i in 0..n {
            level[i] =
                std::array::from_fn(|axis| level[i][axis] * (1. - t) + level[i + 1][axis] * t);
        }
        left.push(level[0]);
        right.push(level[n - 1]);
    }
    right.reverse();
    (left, right)
}

fn flatten_spline_span(
    controls: Vec<[f64; 4]>,
    vertices: &mut Vec<[f64; 2]>,
    depth: usize,
) -> Option<()> {
    if depth > 16 || vertices.len() >= 8192 {
        return None;
    }
    let xy = |point| {
        let [x, y, _] = curved::cartesian(point);
        [x, y]
    };
    let a = xy(controls[0]);
    let b = xy(*controls.last()?);
    let chord = BoundarySegment { a, b };
    // A positive-weight rational Bézier lies in the convex hull of its Cartesian controls.
    if controls
        .iter()
        .all(|&point| point_segment_distance2(xy(point), &chord) <= SPLINE_FLATNESS_MM.powi(2))
    {
        vertices.push(b);
        return Some(());
    }
    let (left, right) = split_spline_span(controls, 0.5);
    flatten_spline_span(left, vertices, depth + 1)?;
    flatten_spline_span(right, vertices, depth + 1)
}

fn circle_entity(center: [f64; 2], diameter: f64) -> DxfEntity {
    DxfEntity {
        kind: "CIRCLE".into(),
        layer: "HOLES".into(),
        pairs: vec![
            (10, center[0].to_string()),
            (20, center[1].to_string()),
            (40, (diameter / 2.0).to_string()),
        ],
    }
}

fn text_entity(text: &str, at: [f64; 2], height: f64) -> DxfEntity {
    DxfEntity {
        kind: "TEXT".into(),
        layer: "PART_IDS".into(),
        pairs: vec![
            (10, at[0].to_string()),
            (20, at[1].to_string()),
            (40, height.to_string()),
            (1, text.into()),
            (72, "1".into()),
            (73, "2".into()),
            (11, at[0].to_string()),
            (21, at[1].to_string()),
        ],
    }
}

fn label_width_mm(text: &str, height: f64) -> f64 {
    text.chars().count() as f64 * height * 0.65
}

const MIN_LABEL_HEIGHT: f64 = 0.75;
const MAX_LABEL_HEIGHT: f64 = 5.0;

fn preferred_label_height(profile: &SliceProfile) -> f64 {
    ((profile.max_x - profile.min_x).min(profile.max_y - profile.min_y) * 0.08)
        .clamp(MIN_LABEL_HEIGHT, MAX_LABEL_HEIGHT)
}

fn interior_label(text: &str, profile: &SliceProfile) -> Option<([f64; 2], f64)> {
    let center = [
        (profile.min_x + profile.max_x) / 2.0,
        (profile.min_y + profile.max_y) / 2.0,
    ];
    let desired = preferred_label_height(profile);
    if label_fits(text, center, desired, profile) {
        return Some((center, desired));
    }
    let half_w = label_width_mm(text, MIN_LABEL_HEIGHT) / 2.0 + 1.0;
    let half_h = MIN_LABEL_HEIGHT / 2.0 + 1.0;
    let left = profile.min_x + half_w;
    let bottom = profile.min_y + half_h;
    let width = profile.max_x - half_w - left;
    let height = profile.max_y - half_h - bottom;
    if width < 0.0 || height < 0.0 {
        return None;
    }
    let mut candidates = Vec::new();
    const STEPS: usize = 20;
    for row in 0..=STEPS {
        for col in 0..=STEPS {
            candidates.push([
                left + width * col as f64 / STEPS as f64,
                bottom + height * row as f64 / STEPS as f64,
            ]);
        }
    }
    candidates.push(center);
    candidates.sort_by(|a, b| distance2(*a, center).total_cmp(&distance2(*b, center)));
    let mut height = desired;
    loop {
        if let Some(&at) = candidates
            .iter()
            .find(|&&at| label_fits(text, at, height, profile))
        {
            return Some((at, height));
        }
        if height <= MIN_LABEL_HEIGHT {
            return None;
        }
        height = (height * 0.8).max(MIN_LABEL_HEIGHT);
    }
}

fn label_fits(text: &str, center: [f64; 2], height: f64, profile: &SliceProfile) -> bool {
    let half_w = label_width_mm(text, height) / 2.0 + 0.5;
    let half_h = height / 2.0 + 0.5;
    let min = [center[0] - half_w, center[1] - half_h];
    let max = [center[0] + half_w, center[1] + half_h];
    for corner in [
        [min[0], min[1]],
        [min[0], max[1]],
        [max[0], min[1]],
        [max[0], max[1]],
        center,
    ] {
        if !profile_contains(profile, corner, 0.5) {
            return false;
        }
    }
    for segment in &profile.segments {
        if point_in_rect(segment.a, min, max)
            || point_in_rect(segment.b, min, max)
            || segment_crosses_rect(segment.a, segment.b, min, max)
        {
            return false;
        }
    }
    true
}

fn point_in_rect(p: [f64; 2], min: [f64; 2], max: [f64; 2]) -> bool {
    p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1]
}

fn segment_crosses_rect(a: [f64; 2], b: [f64; 2], min: [f64; 2], max: [f64; 2]) -> bool {
    let edges = [
        ([min[0], min[1]], [max[0], min[1]]),
        ([max[0], min[1]], [max[0], max[1]]),
        ([max[0], max[1]], [min[0], max[1]]),
        ([min[0], max[1]], [min[0], min[1]]),
    ];
    edges.iter().any(|(c, d)| segments_intersect(a, b, *c, *d))
}

fn orientation(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segments_intersect(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    fn on_segment(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> bool {
        p[0] >= a[0].min(b[0]) - 1e-9
            && p[0] <= a[0].max(b[0]) + 1e-9
            && p[1] >= a[1].min(b[1]) - 1e-9
            && p[1] <= a[1].max(b[1]) + 1e-9
    }
    let (o1, o2, o3, o4) = (
        orientation(a, b, c),
        orientation(a, b, d),
        orientation(c, d, a),
        orientation(c, d, b),
    );
    if o1 * o2 < 0.0 && o3 * o4 < 0.0 {
        return true;
    }
    (o1.abs() < 1e-9 && on_segment(a, b, c))
        || (o2.abs() < 1e-9 && on_segment(a, b, d))
        || (o3.abs() < 1e-9 && on_segment(c, d, a))
        || (o4.abs() < 1e-9 && on_segment(c, d, b))
}

fn include_entity_bounds(
    entity: &DxfEntity,
    b: &mut (f64, f64, f64, f64),
) -> Result<(), PluginError> {
    let val = |code| {
        entity
            .pairs
            .iter()
            .find(|p| p.0 == code)
            .and_then(|p| p.1.parse::<f64>().ok())
    };
    let mut point = |x: f64, y: f64| {
        b.0 = b.0.min(x);
        b.1 = b.1.min(y);
        b.2 = b.2.max(x);
        b.3 = b.3.max(y);
    };
    match entity.kind.as_str() {
        "LINE" => {
            for (x, y) in [(10, 20), (11, 21)] {
                point(
                    val(x).ok_or_else(|| invalid("export", "DXF LINE has no x coordinate"))?,
                    val(y).ok_or_else(|| invalid("export", "DXF LINE has no y coordinate"))?,
                );
            }
        }
        "ARC" => {
            let cx = val(10).ok_or_else(|| invalid("export", "DXF ARC has no centre"))?;
            let cy = val(20).ok_or_else(|| invalid("export", "DXF ARC has no centre"))?;
            let r = val(40)
                .ok_or_else(|| invalid("export", "DXF ARC has no radius"))?
                .abs();
            let a0 = val(50).unwrap_or(0.0).to_radians();
            let a1 = val(51).unwrap_or(360.0).to_radians();
            let sweep = (a1 - a0).rem_euclid(std::f64::consts::TAU);
            let mut angles = vec![a0, a0 + sweep];
            for k in 0..4 {
                let a = k as f64 * std::f64::consts::FRAC_PI_2;
                if (a - a0).rem_euclid(std::f64::consts::TAU) <= sweep + 1e-10 {
                    angles.push(a);
                }
            }
            for a in angles {
                point(cx + r * a.cos(), cy + r * a.sin());
            }
        }
        "CIRCLE" => {
            let cx = val(10).ok_or_else(|| invalid("export", "DXF CIRCLE has no centre"))?;
            let cy = val(20).ok_or_else(|| invalid("export", "DXF CIRCLE has no centre"))?;
            let r = val(40)
                .ok_or_else(|| invalid("export", "DXF CIRCLE has no radius"))?
                .abs();
            point(cx - r, cy - r);
            point(cx + r, cy + r);
        }
        "LWPOLYLINE" => {
            let mut vertices: Vec<(f64, f64, f64)> = Vec::new();
            let mut i = 0;
            while i < entity.pairs.len() {
                if entity.pairs[i].0 == 10
                    && i + 1 < entity.pairs.len()
                    && entity.pairs[i + 1].0 == 20
                {
                    let x = entity.pairs[i].1.parse::<f64>().unwrap_or(0.0);
                    let y = entity.pairs[i + 1].1.parse::<f64>().unwrap_or(0.0);
                    let bulge = entity
                        .pairs
                        .get(i + 2)
                        .filter(|p| p.0 == 42)
                        .and_then(|p| p.1.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    vertices.push((x, y, bulge));
                    point(x, y);
                    i += if bulge != 0.0 { 3 } else { 2 };
                } else {
                    i += 1;
                }
            }
            if vertices.len() > 1 {
                for j in 0..vertices.len() {
                    let (x0, y0, bulge) = vertices[j];
                    let (x1, y1, _) = vertices[(j + 1) % vertices.len()];
                    if bulge.abs() < 1e-12 {
                        continue;
                    }
                    let dx = x1 - x0;
                    let dy = y1 - y0;
                    let chord = (dx * dx + dy * dy).sqrt();
                    if chord < 1e-12 {
                        continue;
                    }
                    let radius = chord * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
                    let offset = chord * (1.0 - bulge * bulge) / (4.0 * bulge);
                    let cx = (x0 + x1) / 2.0 - dy / chord * offset;
                    let cy = (y0 + y1) / 2.0 + dx / chord * offset;
                    point(cx - radius, cy - radius);
                    point(cx + radius, cy + radius);
                }
            }
        }
        other => {
            return Err(invalid(
                "export",
                format!("unsupported DXF section entity {other}"),
            ));
        }
    }
    Ok(())
}

fn flatten_dowel_islands(slices: &[SliceBody]) -> Result<Vec<DowelIsland>, PluginError> {
    let mut result = Vec::new();
    for (slice_index, slice) in slices.iter().enumerate() {
        for (island_index, island) in slice.islands.iter().enumerate() {
            result.push(DowelIsland {
                slice_index,
                slice_number: slice.slice_number,
                island_number: island_index + 1,
                names: island.names.clone(),
                profile: profile_segments(&island.profile)?,
            });
        }
    }
    Ok(result)
}

fn plan_dowels(
    islands: &[DowelIsland],
    slices: &[SliceBody],
    thickness: f64,
    wall_minimum: f64,
    hole_diameter: f64,
    model_center: [f64; 2],
) -> Result<DowelPlacement, PluginError> {
    let clearance = wall_minimum + hole_diameter / 2.0;
    if islands.is_empty() {
        return Err(PluginError::Unsupported(
            "Could not capture disconnected section islands for dowel placement".into(),
        ));
    }
    let mut plans = Vec::new();
    let mut covered = vec![false; islands.len()];
    add_dowel_plan(model_center, islands, clearance, &mut plans, &mut covered);
    for (i, island) in islands.iter().enumerate() {
        if covered[i] {
            continue;
        }
        let profile = &island.profile;
        let target = [
            (profile.min_x + profile.max_x) / 2.0,
            (profile.min_y + profile.max_y) / 2.0,
        ];
        if let Some(center) =
            nearest_safe_center(profile, target, clearance, thickness, hole_diameter)
        {
            add_dowel_plan(center, islands, clearance, &mut plans, &mut covered);
        }
    }
    // At every layer transition, pair each island with a safe shared dowel
    // position on at least one island in the neighboring layer. This handles
    // cross-sections that split into or merge from several disconnected bodies.
    let mut unconnected = Vec::new();
    for layer in 0..slices.len().saturating_sub(1) {
        let left: Vec<usize> = islands
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.slice_index == layer).then_some(i))
            .collect();
        let right: Vec<usize> = islands
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.slice_index == layer + 1).then_some(i))
            .collect();
        let mut left_matched = vec![false; left.len()];
        let mut right_matched = vec![false; right.len()];
        for (li, &left_index) in left.iter().enumerate() {
            for (ri, &right_index) in right.iter().enumerate() {
                if plans.iter().any(|p| {
                    p.island_indices.contains(&left_index)
                        && p.island_indices.contains(&right_index)
                }) {
                    left_matched[li] = true;
                    right_matched[ri] = true;
                    continue;
                }
                if let Some(center) = nearest_common_safe_center(
                    &islands[left_index].profile,
                    &islands[right_index].profile,
                    model_center,
                    clearance,
                    thickness,
                    hole_diameter,
                ) {
                    add_dowel_plan(center, islands, clearance, &mut plans, &mut covered);
                    left_matched[li] = true;
                    right_matched[ri] = true;
                }
            }
        }
        for (i, matched) in left_matched.iter().enumerate() {
            if !matched {
                unconnected.push(left[i]);
            }
        }
        for (i, matched) in right_matched.iter().enumerate() {
            if !matched {
                unconnected.push(right[i]);
            }
        }
    }
    let mut insufficient = Vec::new();
    let minimum_center_spacing = hole_diameter + wall_minimum;
    for i in 0..islands.len() {
        let existing: Vec<[f64; 2]> = plans
            .iter()
            .filter(|plan| plan.island_indices.contains(&i))
            .map(|plan| plan.center)
            .collect();
        if existing.len() < 2 {
            if let Some(center) = second_safe_center(
                &islands[i].profile,
                &existing,
                clearance,
                minimum_center_spacing,
                thickness,
                hole_diameter,
            ) {
                add_dowel_plan(center, islands, clearance, &mut plans, &mut covered);
            }
        }
        let hole_count = plans
            .iter()
            .filter(|plan| plan.island_indices.contains(&i))
            .count();
        if hole_count < 2 {
            insufficient.push(i);
        }
    }
    for (i, was_covered) in covered.iter().enumerate() {
        if !was_covered {
            unconnected.push(i);
        }
    }
    unconnected.sort_unstable();
    unconnected.dedup();
    Ok(DowelPlacement {
        plans,
        unconnected_islands: unconnected,
        insufficient_islands: insufficient,
    })
}

fn add_dowel_plan(
    center: [f64; 2],
    islands: &[DowelIsland],
    clearance: f64,
    plans: &mut Vec<DowelPlan>,
    covered: &mut [bool],
) {
    let indices: Vec<usize> = islands
        .iter()
        .enumerate()
        .filter_map(|(i, p)| profile_contains(&p.profile, center, clearance).then_some(i))
        .collect();
    for i in &indices {
        covered[*i] = true;
    }
    if !indices.is_empty()
        && !plans
            .iter()
            .any(|plan| distance2(plan.center, center) < 1e-8)
    {
        plans.push(DowelPlan {
            center,
            island_indices: indices,
        });
    }
}

fn nearest_common_safe_center(
    a: &SliceProfile,
    b: &SliceProfile,
    target: [f64; 2],
    clearance: f64,
    thickness: f64,
    hole_diameter: f64,
) -> Option<[f64; 2]> {
    let min_x = a.min_x.max(b.min_x);
    let max_x = a.max_x.min(b.max_x);
    let min_y = a.min_y.max(b.min_y);
    let max_y = a.max_y.min(b.max_y);
    if min_x >= max_x || min_y >= max_y {
        return None;
    }
    let mut step = (thickness.min(hole_diameter) / 4.0).max(0.25);
    let (nx, ny) = loop {
        let nx = ((max_x - min_x) / step).ceil() as usize + 1;
        let ny = ((max_y - min_y) / step).ceil() as usize + 1;
        if nx.saturating_mul(ny) <= 30000 {
            break (nx, ny);
        }
        step *= 1.5;
    };
    let mut best: Option<(f64, [f64; 2])> = None;
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [min_x + ix as f64 * step, min_y + iy as f64 * step];
            if profile_contains(a, p, clearance) && profile_contains(b, p, clearance) {
                let score = distance2(p, target);
                if best.as_ref().is_none_or(|(s, _)| score < *s) {
                    best = Some((score, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn nearest_safe_center(
    profile: &SliceProfile,
    target: [f64; 2],
    clearance: f64,
    thickness: f64,
    hole_diameter: f64,
) -> Option<[f64; 2]> {
    let mut step = (thickness.min(hole_diameter) / 4.0).max(0.25);
    let (nx, ny) = loop {
        let nx = ((profile.max_x - profile.min_x) / step).ceil() as usize + 1;
        let ny = ((profile.max_y - profile.min_y) / step).ceil() as usize + 1;
        if nx.saturating_mul(ny) <= 30000 {
            break (nx, ny);
        }
        step *= 1.5;
    };
    let mut best: Option<(f64, [f64; 2])> = None;
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [
                profile.min_x + ix as f64 * step,
                profile.min_y + iy as f64 * step,
            ];
            if !profile_contains(profile, p, clearance) {
                continue;
            }
            let distance = distance2(p, target);
            if best.as_ref().is_none_or(|(score, _)| distance < *score) {
                best = Some((distance, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn second_safe_center(
    profile: &SliceProfile,
    existing: &[[f64; 2]],
    clearance: f64,
    min_spacing: f64,
    thickness: f64,
    hole_diameter: f64,
) -> Option<[f64; 2]> {
    let mut step = (thickness.min(hole_diameter) / 4.0).max(0.25);
    let (nx, ny) = loop {
        let nx = ((profile.max_x - profile.min_x) / step).ceil() as usize + 1;
        let ny = ((profile.max_y - profile.min_y) / step).ceil() as usize + 1;
        if nx.saturating_mul(ny) <= 30000 {
            break (nx, ny);
        }
        step *= 1.5;
    };
    let min_spacing2 = min_spacing * min_spacing;
    let mut best: Option<(f64, [f64; 2])> = None;
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [
                profile.min_x + ix as f64 * step,
                profile.min_y + iy as f64 * step,
            ];
            if !profile_contains(profile, p, clearance) {
                continue;
            }
            let nearest = existing
                .iter()
                .map(|center| distance2(p, *center))
                .fold(f64::INFINITY, f64::min);
            if nearest + 1e-8 < min_spacing2 {
                continue;
            }
            if best.as_ref().is_none_or(|(score, _)| nearest > *score) {
                best = Some((nearest, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn island_labels(indices: &[usize], islands: &[DowelIsland]) -> Vec<String> {
    indices
        .iter()
        .filter_map(|i| islands.get(*i))
        .map(|island| {
            format!(
                "slice {} island {}",
                island.slice_number, island.island_number
            )
        })
        .collect()
}

fn dowel_warning(placement: &DowelPlacement, islands: &[DowelIsland]) -> String {
    let mut notes = Vec::new();
    if !placement.unconnected_islands.is_empty() {
        notes.push(format!(
            "No safe shared dowel position between neighboring slices for {}",
            island_labels(&placement.unconnected_islands, islands).join(", ")
        ));
    }
    if !placement.insufficient_islands.is_empty() {
        notes.push(format!(
            "Fewer than two well-spaced dowel holes fit in {}",
            island_labels(&placement.insufficient_islands, islands).join(", ")
        ));
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(
            "{}. Those islands were kept and highlighted red in preview.",
            notes.join(". ")
        )
    }
}

fn unconnected_slice_numbers(unconnected: &[usize], islands: &[DowelIsland]) -> Vec<usize> {
    let mut result: Vec<usize> = unconnected
        .iter()
        .filter_map(|i| islands.get(*i).map(|island| island.slice_number))
        .collect();
    result.sort_unstable();
    result.dedup();
    result
}

fn boundary_segments<'a>(
    entities: impl IntoIterator<Item = &'a DxfEntity>,
) -> Result<Vec<BoundarySegment>, PluginError> {
    boundary_segments_with_chord(entities, None)
}

fn boundary_segments_with_chord<'a>(
    entities: impl IntoIterator<Item = &'a DxfEntity>,
    chord: Option<f64>,
) -> Result<Vec<BoundarySegment>, PluginError> {
    let mut segments = Vec::new();
    for entity in entities {
        let val = |code| {
            entity
                .pairs
                .iter()
                .find(|p| p.0 == code)
                .and_then(|p| p.1.parse::<f64>().ok())
        };
        match entity.kind.as_str() {
            "LINE" => segments.push(BoundarySegment {
                a: [val(10).unwrap_or(0.0), val(20).unwrap_or(0.0)],
                b: [val(11).unwrap_or(0.0), val(21).unwrap_or(0.0)],
            }),
            "LWPOLYLINE" => {
                let mut pts = Vec::new();
                let mut i = 0;
                while i < entity.pairs.len() {
                    if entity.pairs[i].0 == 10
                        && i + 1 < entity.pairs.len()
                        && entity.pairs[i + 1].0 == 20
                    {
                        pts.push([
                            entity.pairs[i].1.parse().unwrap_or(0.0),
                            entity.pairs[i + 1].1.parse().unwrap_or(0.0),
                        ]);
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                for pair in pts.windows(2) {
                    segments.push(BoundarySegment {
                        a: pair[0],
                        b: pair[1],
                    });
                }
                if entity
                    .pairs
                    .iter()
                    .any(|p| p.0 == 70 && p.1.parse::<i32>().unwrap_or(0) & 1 == 1)
                    && pts.len() > 2
                {
                    segments.push(BoundarySegment {
                        a: *pts.last().unwrap(),
                        b: pts[0],
                    });
                }
            }
            "CIRCLE" | "ARC" => {
                let cx = val(10).unwrap_or(0.0);
                let cy = val(20).unwrap_or(0.0);
                let r = val(40).unwrap_or(0.0).abs();
                let start = if entity.kind == "ARC" {
                    val(50).unwrap_or(0.0)
                } else {
                    0.0
                };
                let end = if entity.kind == "ARC" {
                    val(51).unwrap_or(360.0)
                } else {
                    360.0
                };
                let sweep = if entity.kind == "CIRCLE" {
                    360.0
                } else {
                    (end - start).rem_euclid(360.0)
                };
                let step = chord.map_or(5.0, |limit| {
                    4.0 * (limit / (2.0 * r)).sqrt().min(1.0).asin().to_degrees()
                });
                let n = ((sweep / step.min(5.0)).ceil() as usize).max(1);
                if n > 16_384 {
                    return Err(invalid(
                        "section",
                        "Arc exceeds the supported section precision.",
                    ));
                }
                let mut last = None;
                for i in 0..=n {
                    let a = (start + sweep * i as f64 / n as f64).to_radians();
                    let now = [cx + r * a.cos(), cy + r * a.sin()];
                    if let Some(prev) = last {
                        segments.push(BoundarySegment { a: prev, b: now });
                    }
                    last = Some(now);
                }
            }
            other => {
                return Err(PluginError::Unsupported(format!(
                    "Dowel placement does not support DXF entity {other}"
                )));
            }
        }
    }
    Ok(segments)
}

fn profile_segments(part: &DxfPart) -> Result<SliceProfile, PluginError> {
    let segments = boundary_segments(
        part.entities
            .iter()
            .filter(|e| matches!(e.layer.as_str(), "OUTLINE" | "HOLES")),
    )?;
    if segments.is_empty() {
        return Err(PluginError::Unsupported(
            "Slice outline contains no usable boundary geometry".into(),
        ));
    }
    Ok(SliceProfile {
        segments,
        min_x: part.min_x,
        min_y: part.min_y,
        max_x: part.max_x,
        max_y: part.max_y,
    })
}

fn profile_contains(profile: &SliceProfile, p: [f64; 2], clearance: f64) -> bool {
    if p[0] < profile.min_x + clearance
        || p[0] > profile.max_x - clearance
        || p[1] < profile.min_y + clearance
        || p[1] > profile.max_y - clearance
    {
        return false;
    }
    let mut inside = false;
    let mut distance = f64::INFINITY;
    for s in &profile.segments {
        let (x1, y1) = (s.a[0], s.a[1]);
        let (x2, y2) = (s.b[0], s.b[1]);
        if (y1 > p[1]) != (y2 > p[1]) && p[0] < (x2 - x1) * (p[1] - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
        let dx = x2 - x1;
        let dy = y2 - y1;
        let t = (((p[0] - x1) * dx + (p[1] - y1) * dy) / (dx * dx + dy * dy).max(1e-20))
            .clamp(0.0, 1.0);
        distance =
            distance.min(((p[0] - x1 - dx * t).powi(2) + (p[1] - y1 - dy * t).powi(2)).sqrt());
    }
    inside && distance + 1e-6 >= clearance
}

fn cut_dowel_holes(
    plans: &[DowelPlan],
    islands: &[DowelIsland],
    normal: [f64; 3],
    axes: ([f64; 3], [f64; 3]),
    axis_low: f64,
    axis_high: f64,
    diameter: f64,
    sketches: &mut Vec<String>,
    generated_features: &mut Vec<String>,
) -> Result<(), PluginError> {
    for (n, plan) in plans.iter().enumerate() {
        if plan.island_indices.is_empty() {
            continue;
        }
        let start = axis_low - 1.0;
        let end = axis_high + 1.0;
        let origin = [normal[0] * start, normal[1] * start, normal[2] * start];
        let name = regeneration::label(format!("Dowel Hole {:03}", n + 1));
        run_json(
            "sketch.create",
            json!({"plane":{"origin":origin,"x_dir":axes.0,"y_dir":axes.1},"name":name}),
        )?;
        if let Err(error) = run_json(
            "sketch.circle.center",
            json!({"sketch":name,"center":plan.center,"diameter":diameter}),
        ) {
            cancel_sketch();
            return Err(error);
        }
        let mut seen = std::collections::HashSet::new();
        let targets: Vec<String> = plan
            .island_indices
            .iter()
            .flat_map(|i| islands[*i].names.clone())
            .filter(|name| seen.insert(name.clone()))
            .collect();
        let cut_name = regeneration::label(format!("Dowel Hole Cut {:03}", n + 1));
        if let Err(error) = run_json(
            "solid.extrude",
            json!({"sketch":name,"profiles":"all","distance":end-start,"direction":"positive","operation":"cut","targets":targets,"name":cut_name}),
        ) {
            cancel_sketch();
            return Err(error);
        }
        // Extrude commits and closes the sketch. Cancelling here fails because
        // SolidCraft no longer has an active sketch to cancel.
        sketches.push(name);
        generated_features.push(cut_name);
    }
    Ok(())
}

fn stock_mm(x: f64) -> String {
    format!("{x:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn sheet_advice(w: f64, h: f64, margin: f64, width: f64, height: f64, rotation: bool) -> String {
    let area = |x: f64, y: f64| (x.max(width) + 2. * margin) * (y.max(height) + 2. * margin);
    let (w, h) = if rotation && area(h, w) < area(w, h) {
        (h, w)
    } else {
        (w, h)
    };
    let required = |x: f64| stock_mm((((x + 2. * margin) - 1e-9) * 1000.).ceil() / 1000.);
    format!(
        "Use {} × {} mm stock or larger, scale down the model or choose Automatic. Enable splitting to check a plan.",
        required(w),
        required(h)
    )
}

fn stock_hint(p: &Value, min: [f64; 3], max: [f64; 3]) -> Option<String> {
    if p["sheet_sizing"] != "Fixed" {
        return None;
    }
    let (sw, sh) = stock_sheet_size(p).ok()?;
    let margin = nonnegative(p, "sheet_margin_mm", 5.).ok()?;
    let (width, height) = (sw - 2. * margin, sh - 2. * margin);
    if width <= 0. || height <= 0. {
        return Some("No fit. Margins leave no usable area. Reduce the edge margin or increase stock dimensions.".into());
    }
    let rotation = p["material_rotation"] != false && p["stock_rotation"] != false;
    let status = if rotation { "allowed" } else { "locked" };
    for set in ['A', 'B'] {
        let (normal, z) = match set {
            'A' => (slice_direction(p).ok()?, "rotation_z_deg"),
            _ if p["set2_enabled"] == true => (slice_direction_2(p).ok()?, "set2_rotation_z_deg"),
            _ => break,
        };
        let axes = plane_axes(
            normal,
            number(p, z, if set == 'A' { 90. } else { 0. }).ok()?,
        );
        let (w, h) = projected_box_spans(min, max, axes);
        let kerf = path_kerf(p).ok()?;
        let (w, h) = (w + kerf, h + kerf);
        if !fits_stock(w, h, width, height, rotation) {
            if p["split_parts"] == true {
                let spans_both = if rotation {
                    w.min(h) > width.max(height)
                } else {
                    w > width && h > height
                };
                let note = if spans_both {
                    "Both spans exceed usable stock. Parallel seams need one span to fit. Try larger stock or another slice angle."
                } else {
                    "Preview checks seams and actual piece sizes."
                };
                return Some(format!(
                    "Splitting enabled. Set {set} estimate {} × {} mm, usable {} × {} mm. {note}",
                    stock_mm(w),
                    stock_mm(h),
                    stock_mm(width),
                    stock_mm(height)
                ));
            }
            return Some(format!(
                "Check fixed stock. Set {set} estimate {} × {} mm exceeds {} × {} mm usable. Rotation {status}. {} Run checks actual parts.",
                stock_mm(w),
                stock_mm(h),
                stock_mm(width),
                stock_mm(height),
                sheet_advice(w, h, margin, width, height, rotation)
            ));
        }
    }
    Some(format!(
        "Estimated bounds within {} × {} mm usable. Rotation {status}. Run checks actual parts.",
        stock_mm(width),
        stock_mm(height)
    ))
}

fn fits_stock(w: f64, h: f64, width: f64, height: f64, rotation: bool) -> bool {
    let fits = |x: f64, y: f64| x <= width + 1e-9 && y <= height + 1e-9;
    fits(w, h) || (rotation && fits(h, w))
}

fn fit_stock(
    params: &Value,
    parts: &[DxfPart],
    requested: (f64, f64),
    margin: f64,
    rotation: bool,
) -> Result<(f64, f64), PluginError> {
    let fixed = match params.get("sheet_sizing").and_then(Value::as_str) {
        None | Some("Automatic") => false,
        Some("Fixed") => true,
        _ => return Err(invalid("sheet_sizing", "Choose Automatic or Fixed.")),
    };
    let edges = 2. * margin;
    let (width, height) = (requested.0 - edges, requested.1 - edges);
    let mut bounds = (0_f64, 0_f64);
    let mut needs_growth = false;
    for part in parts {
        let (w, h) = placement_size(part, false);
        if !fits_stock(w, h, width, height, rotation) {
            if fixed {
                return Err(invalid(
                    "sheet_sizing",
                    format!(
                        "Part {} ({w:.3} × {h:.3} mm) does not fit fixed stock with {width:.3} × {height:.3} mm usable after margins (90° rotation {}). {}",
                        part.label,
                        if rotation { "allowed" } else { "locked" },
                        sheet_advice(w, h, margin, width, height, rotation)
                    ),
                ));
            }
            needs_growth = true;
        }
        let (x, y) = if rotation {
            (w.max(h), w.min(h))
        } else {
            (w, h)
        };
        bounds.0 = bounds.0.max(x);
        bounds.1 = bounds.1.max(y);
    }
    if !needs_growth {
        return Ok(requested);
    }
    // The longest edge must fit on one axis. Both axes must fit every shorter edge.
    let grow = |x: f64, y: f64| (requested.0.max(x + edges), requested.1.max(y + edges));
    let a = grow(bounds.0, bounds.1);
    let b = grow(bounds.1, bounds.0);
    Ok(if rotation && b.0 * b.1 < a.0 * a.1 {
        b
    } else {
        a
    })
}

fn pack_parts(
    mut parts: Vec<DxfPart>,
    width: f64,
    height: f64,
    margin: f64,
    gap: f64,
    rotation: bool,
) -> Result<Vec<PackSheet>, PluginError> {
    parts.sort_by(|a, b| {
        part_height(b)
            .total_cmp(&part_height(a))
            .then_with(|| part_width(b).total_cmp(&part_width(a)))
    });
    let mut sheets: Vec<PackSheet> = Vec::new();
    for part in &parts {
        let w = part_width(&part);
        let h = part_height(&part);
        if !fits_stock(w, h, width, height, rotation) {
            return Err(invalid(
                "sheet_width_mm",
                format!(
                    "slice {} exceeds usable stock in all allowed orientations",
                    part.slice
                ),
            ));
        }
        let mut placed = None;
        for sheet in &mut sheets {
            if let Some(p) = try_place(sheet, part, width, height, margin, gap, rotation) {
                placed = Some(p);
                break;
            }
        }
        if placed.is_none() {
            let mut sheet = PackSheet::default();
            placed = try_place(&mut sheet, part, width, height, margin, gap, rotation);
            if placed.is_none() {
                return Err(invalid(
                    "sheet_width_mm",
                    format!("slice {} does not fit on stock sheet", part.slice),
                ));
            }
            sheets.push(sheet);
        }
        let _ = placed;
    }
    if parts.len() <= 256 {
        for groups in [false, true] {
            if let Some(candidate) = free_pack(&parts, width, height, margin, gap, rotation, groups)
            {
                if better_pack(&candidate, &sheets) {
                    sheets = candidate;
                }
            }
        }
    }
    Ok(sheets)
}

fn better_pack(a: &[PackSheet], b: &[PackSheet]) -> bool {
    if a.len() != b.len() {
        return a.len() < b.len();
    }
    for (x, y) in a.iter().zip(b) {
        if x.placements.len() != y.placements.len() {
            return x.placements.len() > y.placements.len();
        }
    }
    let envelope = |sheets: &[PackSheet]| {
        sheets
            .iter()
            .map(|s| {
                let (w, h) = s.placements.iter().fold((0f64, 0f64), |(w, h), p| {
                    let (x, y) = placement_size(&p.part, p.rotate);
                    (w.max(p.x + x), h.max(p.y + y))
                });
                w * h
            })
            .sum::<f64>()
    };
    envelope(a) + 1e-6 < envelope(b)
}

// Free rectangles may overlap each other. Split every intersected rectangle
// after placing a part, reserving clearance on its right and top.
fn free_pack(
    parts: &[DxfPart],
    width: f64,
    height: f64,
    margin: f64,
    gap: f64,
    rotation: bool,
    groups: bool,
) -> Option<Vec<PackSheet>> {
    let mut sheets = Vec::<PackSheet>::new();
    let mut free = Vec::<(usize, [f64; 4])>::new();
    let mut i = 0;
    let mut grouped = false;
    let mut budget = 100_000usize;
    while i < parts.len() {
        let part = &parts[i];
        let (w, h) = placement_size(part, false);
        let side = w + h + gap;
        let group = rotation
            && groups
            && side <= width
            && side <= height
            && i + 4 <= parts.len()
            && parts[i..i + 4]
                .iter()
                .all(|p| placement_size(p, false) == (w, h))
            && (w - h).abs() > 1e-8;
        let mut best = None;
        for &(sheet, [x, y, right, top]) in &free {
            budget = budget.checked_sub(1)?;
            for rotate in [false, true] {
                if rotate && !rotation {
                    continue;
                }
                let (u, v) = if group {
                    (side, side)
                } else {
                    placement_size(part, rotate)
                };
                if x + u + gap <= right + 1e-9 && y + v + gap <= top + 1e-9 {
                    let choice = (sheet, y, x, v, u, rotate);
                    if best.is_none_or(|old| choice < old) {
                        best = Some(choice);
                    }
                }
            }
        }
        let (sheet, y, x, v, u, rotate) = best.unwrap_or_else(|| {
            let index = sheets.len();
            sheets.push(PackSheet::default());
            free.push((index, [0., 0., width + gap, height + gap]));
            if group {
                (index, 0., 0., side, side, false)
            } else if w <= width + 1e-9 && h <= height + 1e-9 {
                (index, 0., 0., h, w, false)
            } else {
                (index, 0., 0., w, h, true)
            }
        });
        if x + u > width + 1e-9 || y + v > height + 1e-9 {
            return None;
        }
        let mut place = |dx, dy, rotate| {
            sheets[sheet].placements.push(Placement {
                part: parts[i].clone(),
                x: margin + x + dx,
                y: margin + y + dy,
                rotate,
            });
            i += 1;
        };
        if group {
            grouped = true;
            place(0., 0., false);
            place(w + gap, 0., true);
            place(h + gap, w + gap, false);
            place(0., h + gap, true);
        } else {
            place(0., 0., rotate);
        }
        let (r, t) = (x + u + gap, y + v + gap);
        let mut next = Vec::new();
        for (s, rect @ [a, b, c, d]) in free {
            if s != sheet || x >= c || y >= d || r <= a || t <= b {
                next.push((s, rect));
                continue;
            }
            for sub @ [l, bottom, right, top] in
                [[a, b, x, d], [r, b, c, d], [a, b, c, y], [a, t, c, d]]
            {
                if right > l + gap && top > bottom + gap {
                    next.push((s, sub));
                }
            }
        }
        if next.len() > 512 {
            return None;
        }
        free = next;
    }
    (!groups || grouped).then_some(sheets)
}

fn part_width(p: &DxfPart) -> f64 {
    p.max_x - p.min_x
}
fn part_height(p: &DxfPart) -> f64 {
    p.max_y - p.min_y
}

fn try_place(
    sheet: &mut PackSheet,
    part: &DxfPart,
    width: f64,
    height: f64,
    margin: f64,
    gap: f64,
    rotation: bool,
) -> Option<Placement> {
    let usable_w = width;
    let usable_h = height;
    let mut orientations = vec![(false, part_width(part), part_height(part))];
    if rotation && (part_width(part) - part_height(part)).abs() > 1e-9 {
        orientations.push((true, part_height(part), part_width(part)));
    }
    orientations.sort_by(|a, b| a.2.total_cmp(&b.2));
    for (x, y, row_h, new_row) in [
        (sheet.row_x, sheet.row_y, sheet.row_h, false),
        (
            0.0,
            sheet.row_y + sheet.row_h + if sheet.row_h > 0.0 { gap } else { 0.0 },
            0.0,
            true,
        ),
    ] {
        for (rotate, w, h) in &orientations {
            if x + w + if x > 0.0 { gap } else { 0.0 } <= usable_w + 1e-9
                && y + h <= usable_h + 1e-9
            {
                let px = margin + x + if x > 0.0 { gap } else { 0.0 };
                let py = margin + y;
                let p = Placement {
                    part: part.clone(),
                    x: px,
                    y: py,
                    rotate: *rotate,
                };
                sheet.placements.push(p.clone());
                sheet.row_x = x + w + if x > 0.0 { gap } else { 0.0 };
                sheet.row_y = y;
                sheet.row_h = if new_row { *h } else { row_h.max(*h) };
                return Some(p);
            }
        }
    }
    None
}

struct NestingShape {
    edges: Vec<BoundarySegment>,
    min: [f64; 2],
    max: [f64; 2],
}

fn contour_outline(part: &DxfPart) -> Option<Vec<BoundarySegment>> {
    let mut exterior = part
        .entities
        .iter()
        .filter(|entity| entity.layer == "OUTLINE");
    let mut edges = boundary_segments(
        exterior
            .clone()
            .filter(|entity| matches!(entity.kind.as_str(), "LINE" | "LWPOLYLINE")),
    )
    .ok()?;
    if !(3..=72).contains(&edges.len())
        || exterior.any(|entity| !matches!(entity.kind.as_str(), "LINE" | "LWPOLYLINE"))
        // A part with a guide label outside its outline has expanded bounds.
        || [part.min_x, part.max_x].into_iter().any(|x| {
            !edges.iter().flat_map(|edge| [edge.a, edge.b]).any(|point| (point[0] - x).abs() <= 1e-8)
        })
        || [part.min_y, part.max_y].into_iter().any(|y| {
            !edges.iter().flat_map(|edge| [edge.a, edge.b]).any(|point| (point[1] - y).abs() <= 1e-8)
        })
    {
        return None;
    }
    let first = edges.pop().unwrap();
    let start = first.a;
    let mut end = first.b;
    let mut ordered = vec![first];
    while distance2(start, end) > 1e-12 {
        let i = edges
            .iter()
            .position(|edge| distance2(edge.a, end) <= 1e-12 || distance2(edge.b, end) <= 1e-12)?;
        let edge = edges.swap_remove(i);
        let next = if distance2(edge.a, end) <= 1e-12 {
            edge.b
        } else {
            edge.a
        };
        ordered.push(BoundarySegment { a: end, b: next });
        end = next;
    }
    if !edges.is_empty() {
        return None;
    }
    ordered.last_mut().unwrap().b = start;
    Some(ordered)
}

fn nesting_outline(part: &DxfPart) -> Vec<BoundarySegment> {
    contour_outline(part).unwrap_or_else(|| {
        let bounds = [
            [part.min_x, part.min_y],
            [part.max_x, part.min_y],
            [part.max_x, part.max_y],
            [part.min_x, part.max_y],
        ];
        (0..4)
            .map(|i| BoundarySegment {
                a: bounds[i],
                b: bounds[(i + 1) % 4],
            })
            .collect()
    })
}

fn placed_shape(p: &Placement, outline: &[BoundarySegment]) -> NestingShape {
    let point = |v| placement_point(p, v);
    let (w, h) = placement_size(&p.part, p.rotate);
    NestingShape {
        edges: outline
            .iter()
            .map(|edge| BoundarySegment {
                a: point(edge.a),
                b: point(edge.b),
            })
            .collect(),
        min: [p.x, p.y],
        max: [p.x + w, p.y + h],
    }
}

fn placement_size(part: &DxfPart, rotate: bool) -> (f64, f64) {
    if rotate {
        (part_height(part), part_width(part))
    } else {
        (part_width(part), part_height(part))
    }
}

fn placement_point(p: &Placement, [x, y]: [f64; 2]) -> [f64; 2] {
    if p.rotate {
        [p.x + (p.part.max_y - y), p.y + (x - p.part.min_x)]
    } else {
        [p.x + (x - p.part.min_x), p.y + (y - p.part.min_y)]
    }
}

fn point_segment_distance2(p: [f64; 2], edge: &BoundarySegment) -> f64 {
    let [dx, dy] = [edge.b[0] - edge.a[0], edge.b[1] - edge.a[1]];
    let t = (((p[0] - edge.a[0]) * dx + (p[1] - edge.a[1]) * dy) / (dx * dx + dy * dy).max(1e-20))
        .clamp(0.0, 1.0);
    distance2(p, [edge.a[0] + t * dx, edge.a[1] + t * dy])
}

fn shapes_clear(a: &NestingShape, b: &NestingShape, gap: f64, budget: &mut usize) -> Option<bool> {
    let gap = (gap - 1e-9).max(0.0);
    if (0..2).any(|axis| a.min[axis] >= b.max[axis] + gap || b.min[axis] >= a.max[axis] + gap) {
        return Some(true);
    }
    let contains = |edges: &[BoundarySegment], p: [f64; 2]| {
        edges.iter().fold(false, |inside, edge| {
            let [x1, y1] = edge.a;
            let [x2, y2] = edge.b;
            inside ^ ((y1 > p[1]) != (y2 > p[1]) && p[0] < (x2 - x1) * (p[1] - y1) / (y2 - y1) + x1)
        })
    };
    let gap2 = gap * gap;
    for left in &a.edges {
        for right in &b.edges {
            *budget = budget.checked_sub(1)?;
            if segments_intersect(left.a, left.b, right.a, right.b)
                || point_segment_distance2(left.a, right) < gap2
                || point_segment_distance2(left.b, right) < gap2
                || point_segment_distance2(right.a, left) < gap2
                || point_segment_distance2(right.b, left) < gap2
            {
                return Some(false);
            }
        }
    }
    Some(!contains(&a.edges, b.edges[0].a) && !contains(&b.edges, a.edges[0].a))
}

fn contour_placement(
    part: &DxfPart,
    sheet: &PackSheet,
    width: f64,
    height: f64,
    margin: f64,
    gap: f64,
    rotation: bool,
    budget: &mut usize,
) -> Option<Placement> {
    let outline = nesting_outline(part);
    let occupied: Vec<_> = sheet
        .placements
        .iter()
        .map(|p| placed_shape(p, &nesting_outline(&p.part)))
        .collect();
    let mut candidate = Placement {
        part: part.clone(),
        x: margin,
        y: margin,
        rotate: false,
    };
    for rotate in [false, true] {
        if rotate && !rotation {
            continue;
        }
        candidate.rotate = rotate;
        let (w, h) = placement_size(part, rotate);
        let (available_x, available_y) = (width - w, height - h);
        if available_x < 0.0 || available_y < 0.0 {
            continue;
        }
        let offset = gap + 0.01;
        let mut positions = Vec::new();
        for row in 0..=8 {
            for col in 0..=8 {
                positions.push([
                    margin + available_x * col as f64 / 8.0,
                    margin + available_y * row as f64 / 8.0,
                ]);
            }
        }
        for shape in occupied.iter().take(24) {
            positions.extend([
                [shape.max[0] + offset, shape.min[1]],
                [shape.min[0], shape.max[1] + offset],
                [shape.min[0] + offset, shape.min[1] + offset],
                [shape.min[0] - offset, shape.min[1] - offset],
            ]);
        }
        positions.sort_by(|a, b| a[1].total_cmp(&b[1]).then_with(|| a[0].total_cmp(&b[0])));
        positions.dedup();
        'positions: for [x, y] in positions {
            if x < margin || y < margin || x > margin + available_x || y > margin + available_y {
                continue;
            }
            candidate.x = x;
            candidate.y = y;
            let shape = placed_shape(&candidate, &outline);
            for other in &occupied {
                *budget = budget.checked_sub(1)?;
                if !shapes_clear(&shape, other, gap, budget)? {
                    continue 'positions;
                }
            }
            return Some(candidate);
        }
    }
    None
}

fn compact_sheets(
    sheets: &mut Vec<PackSheet>,
    width: f64,
    height: f64,
    margin: f64,
    gap: f64,
    rotation: bool,
) -> Option<&'static str> {
    let mut budget = 300_000usize;
    // Swapping the two trailing sheets can expose the complementary outline.
    // Commit a trial only after moving every part from the source sheet.
    while sheets.len() > 1 {
        let last = sheets.len() - 1;
        let mut moved = false;
        for index in [last, last - 1] {
            let mut trial = sheets.clone();
            let source = trial.remove(index);
            let complete = source.placements.iter().all(|placement| {
                trial.iter_mut().any(|sheet| {
                    let Some(candidate) = contour_placement(
                        &placement.part,
                        sheet,
                        width,
                        height,
                        margin,
                        gap,
                        rotation,
                        &mut budget,
                    ) else {
                        return false;
                    };
                    sheet.placements.push(candidate);
                    true
                })
            });
            if complete {
                *sheets = trial;
                moved = true;
                break;
            }
            if budget == 0 {
                return Some("search_budget_exhausted");
            }
        }
        if !moved {
            return Some("no_clear_placement");
        }
    }
    None
}

fn parts_count(sheets: &[PackSheet]) -> usize {
    sheets.iter().map(|s| s.placements.len()).sum()
}

fn transformed_pairs(entity: &DxfEntity, p: &Placement) -> Vec<(i32, String)> {
    let mut pairs = entity.pairs.clone();
    let mut i = 0;
    while i + 1 < pairs.len() {
        let code = pairs[i].0;
        if matches!(code, 10 | 11) && pairs[i + 1].0 == code + 10 {
            if let (Ok(x), Ok(y)) = (pairs[i].1.parse::<f64>(), pairs[i + 1].1.parse::<f64>()) {
                let [x, y] = placement_point(p, [x, y]);
                pairs[i].1 = x.to_string();
                pairs[i + 1].1 = y.to_string();
            }
            i += 2;
            continue;
        }
        if p.rotate && matches!(code, 50 | 51) {
            if let Ok(a) = pairs[i].1.parse::<f64>() {
                pairs[i].1 = (a + 90.0).rem_euclid(360.0).to_string();
            }
        }
        i += 1;
    }
    if p.rotate && entity.kind == "TEXT" {
        pairs.push((50, "90".into()));
    }
    pairs
}

fn append_entity(
    out: &mut String,
    entity: &DxfEntity,
    placement: &Placement,
    paper_layout: Option<(&str, &str, &str)>,
    next_handle: &mut u32,
) {
    out.push_str("0\n");
    out.push_str(&entity.kind);
    out.push('\n');
    if let Some((handle, owner, layout)) = paper_layout {
        out.push_str(&format!(
            "5\n{handle}\n330\n{owner}\n100\nAcDbEntity\n67\n1\n410\n{layout}\n8\n{}\n",
            entity.layer
        ));
        *next_handle += 1;
        match entity.kind.as_str() {
            "LINE" => out.push_str("100\nAcDbLine\n"),
            "ARC" | "CIRCLE" => out.push_str("100\nAcDbCircle\n"),
            "LWPOLYLINE" => out.push_str("100\nAcDbPolyline\n"),
            _ => {}
        }
    } else {
        out.push_str(&format!("8\n{}\n", entity.layer));
    }
    let pairs = transformed_pairs(entity, placement);
    let mut arc_subclass = false;
    for (code, value) in pairs {
        if paper_layout.is_some() && code == 8 {
            continue;
        }
        if paper_layout.is_some() && entity.kind == "ARC" && code == 50 && !arc_subclass {
            out.push_str("100\nAcDbArc\n");
            arc_subclass = true;
        }
        out.push_str(&format!("{code}\n{value}\n"));
    }
    if paper_layout.is_some() && entity.kind == "ARC" && !arc_subclass {
        out.push_str("100\nAcDbArc\n");
    }
}

fn offset_ring(points: &[[f64; 2]], delta: f64) -> Option<Vec<[f64; 2]>> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let [x, y] = points[0];
    let mut area = 0.;
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let [ax, ay] = points[i];
        let [bx, by] = points[(i + 1) % n];
        let len = (bx - ax).hypot(by - ay);
        if len <= EPSILON {
            return None;
        }
        normals.push([(by - ay) / len, (ax - bx) / len]);
        area += (ax - x) * (by - y) - (ay - y) * (bx - x);
    }
    if !area.is_finite() || area.abs() <= EPSILON * EPSILON {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = normals[(i + n - 1) % n];
        let b = normals[i];
        let denom = 1. + a[0] * b[0] + a[1] * b[1];
        if denom < 0.02 {
            return None;
        }
        let scale = delta * area.signum() / denom;
        let [px, py] = points[i];
        let q = [px + (a[0] + b[0]) * scale, py + (a[1] + b[1]) * scale];
        if !q.iter().all(|v| v.is_finite()) {
            return None;
        }
        out.push(q);
    }
    let mut order = (0..n).collect::<Vec<_>>();
    let edge = |i: usize| (out[i], out[(i + 1) % n]);
    let left = |i: usize| {
        let (a, b) = edge(i);
        a[0].min(b[0])
    };
    order.sort_unstable_by(|&i, &j| left(i).total_cmp(&left(j)));
    for (k, &i) in order.iter().enumerate() {
        let (a, b) = edge(i);
        if (b[1] - a[1]) * normals[i][0] - (b[0] - a[0]) * normals[i][1] <= EPSILON {
            return None;
        }
        for &j in &order[k + 1..] {
            if left(j) > a[0].max(b[0]) + EPSILON {
                break;
            }
            if (i + 1) % n == j || (j + 1) % n == i {
                continue;
            }
            let (c, d) = edge(j);
            if segments_intersect(a, b, c, d) {
                return None;
            }
        }
    }
    Some(out)
}

fn offset_paths(part: &mut DxfPart, kerf: f64) -> Result<(), PluginError> {
    if kerf == 0. {
        return Ok(());
    }
    let fail = || {
        invalid(
            "kerf_mm",
            format!(
                "Kerf leaves an invalid or collapsed cut path for {}. Reduce kerf or enlarge the feature.",
                part.label
            ),
        )
    };
    let mut paths = Vec::new();
    for (layer, delta) in [("OUTLINE", kerf / 2.), ("HOLES", -kerf / 2.)] {
        let entities = || part.entities.iter().filter(|e| e.layer == layer);
        for circle in entities().filter(|e| e.kind == "CIRCLE") {
            let mut circle = circle.clone();
            let radius = &mut circle
                .pairs
                .iter_mut()
                .find(|p| p.0 == 40)
                .ok_or_else(fail)?
                .1;
            let r = radius.parse::<f64>().map_err(|_| fail())? + delta;
            if !r.is_finite() || r <= EPSILON {
                return Err(fail());
            }
            *radius = r.to_string();
            paths.push(circle);
        }
        let mut edges = boundary_segments(entities().filter(|e| e.kind != "CIRCLE"))?;
        let same = |a, b| distance2(a, b) <= 1e-10;
        edges.retain(|e| !same(e.a, e.b));
        while let Some(edge) = edges.pop() {
            let mut pts = vec![edge.a];
            let mut end = edge.b;
            while !same(end, edge.a) {
                pts.push(end);
                let i = edges
                    .iter()
                    .position(|e| same(e.a, end) || same(e.b, end))
                    .ok_or_else(fail)?;
                let e = edges.swap_remove(i);
                end = if same(e.a, end) { e.b } else { e.a };
            }
            let ring = offset_ring(&pts, delta).ok_or_else(fail)?;
            let mut pairs = vec![(90, ring.len().to_string()), (70, "1".into())];
            for [x, y] in ring {
                pairs.push((10, x.to_string()));
                pairs.push((20, y.to_string()));
            }
            paths.push(DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: layer.into(),
                pairs,
            });
        }
    }
    let mut bounds = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for entity in &paths {
        include_entity_bounds(entity, &mut bounds)?;
    }
    if !bounds.0.is_finite() || !paths.iter().any(|e| e.layer == "OUTLINE") {
        return Err(fail());
    }
    part.entities = paths;
    (part.min_x, part.min_y, part.max_x, part.max_y) = bounds;
    Ok(())
}

fn part_material_area(part: &DxfPart) -> Option<f64> {
    let area = |layer| -> Option<f64> {
        let entities = || part.entities.iter().filter(|entity| entity.layer == layer);
        let mut area = 0.0;
        for circle in entities().filter(|entity| entity.kind == "CIRCLE") {
            let radius = circle
                .pairs
                .iter()
                .find(|pair| pair.0 == 40)?
                .1
                .parse::<f64>()
                .ok()?;
            area += std::f64::consts::PI * radius * radius;
        }
        let mut edges =
            boundary_segments(entities().filter(|entity| entity.kind != "CIRCLE")).ok()?;
        let same_point =
            |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() <= 1e-5 && (a[1] - b[1]).abs() <= 1e-5;
        while let Some(edge) = edges.pop() {
            let origin = edge.a;
            let mut end = edge.b;
            let mut twice_area = 0.0;
            while !same_point(end, origin) {
                let index = edges
                    .iter()
                    .position(|next| same_point(next.a, end) || same_point(next.b, end))?;
                let next = edges.swap_remove(index);
                let next_end = if same_point(next.a, end) {
                    next.b
                } else {
                    next.a
                };
                twice_area += (end[0] - origin[0]) * (next_end[1] - origin[1])
                    - (end[1] - origin[1]) * (next_end[0] - origin[0]);
                end = next_end;
            }
            area += twice_area.abs() / 2.0;
        }
        area.is_finite().then_some(area)
    };
    let material = area("OUTLINE")? - area("HOLES")?;
    (material > 0.0).then_some(material)
}

fn utilization_percent(part_area: Option<f64>, stock_area: f64) -> Option<f64> {
    part_area.map(|area| 100.0 * (area / stock_area))
}

fn utilization_label(percent: Option<f64>) -> String {
    percent.map_or_else(
        || "UTILIZATION UNAVAILABLE".into(),
        |value| format!("{value:.1}% MATERIAL UTILIZATION"),
    )
}

#[derive(Clone, Copy)]
enum SheetDxfContent {
    All,
    Cut,
    Guides,
    OtherGuides,
    Labels,
    Underside,
    Layer(&'static str),
}

const SHEET_DXF_LAYERS: &str = concat!(
    "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n6\n",
    "0\nLAYER\n2\nENGRAVE_GUIDES\n70\n0\n62\n4\n6\nCONTINUOUS\n",
    "0\nLAYER\n2\nSEAM_IDS\n70\n0\n62\n3\n6\nCONTINUOUS\n",
    "0\nLAYER\n2\nOUTLINE\n70\n0\n62\n1\n6\nCONTINUOUS\n",
    "0\nLAYER\n2\nHOLES\n70\n0\n62\n5\n6\nCONTINUOUS\n",
    "0\nLAYER\n2\nGUIDE\n70\n0\n62\n3\n6\nCONTINUOUS\n",
    "0\nLAYER\n2\nPART_IDS\n70\n0\n62\n2\n6\nCONTINUOUS\n",
    "0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n"
);

fn dxf_layers(folded: bool) -> String {
    if !folded {
        return SHEET_DXF_LAYERS.into();
    }
    let extra = concat!(
        "0\nLAYER\n2\nFOLD_MOUNTAIN\n70\n0\n62\n3\n6\nDASHED\n",
        "0\nLAYER\n2\nFOLD_VALLEY\n70\n0\n62\n5\n6\nDASHDOT\n",
        "0\nLAYER\n2\nTAB_FOLD\n70\n0\n62\n6\n6\nDOTTED\n",
        "0\nLAYER\n2\nFOLD_IDS\n70\n0\n62\n2\n6\nCONTINUOUS\n",
        "0\nENDTAB\n0\nTABLE\n2\nLTYPE\n70\n3\n",
        "0\nLTYPE\n2\nDASHED\n70\n0\n3\nMountain fold\n72\n65\n73\n2\n40\n5\n49\n4\n74\n0\n49\n-1\n74\n0\n",
        "0\nLTYPE\n2\nDASHDOT\n70\n0\n3\nValley fold\n72\n65\n73\n4\n40\n7\n49\n4\n74\n0\n49\n-1\n74\n0\n49\n1\n74\n0\n49\n-1\n74\n0\n",
        "0\nLTYPE\n2\nDOTTED\n70\n0\n3\nTab fold\n72\n65\n73\n2\n40\n2\n49\n1\n74\n0\n49\n-1\n74\n0\n"
    );
    SHEET_DXF_LAYERS
        .replacen("70\n6\n", "70\n10\n", 1)
        .replacen("0\nENDTAB\n", &format!("{extra}0\nENDTAB\n"), 1)
}

fn single_sheet_dxf(
    sheet: &PackSheet,
    sheet_number: usize,
    sheet_count: usize,
    percent: Option<f64>,
    content: SheetDxfContent,
) -> String {
    let mut out = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    let layers = dxf_layers(sheet.placements.iter().any(|p| {
        p.part
            .entities
            .iter()
            .any(|e| e.layer.starts_with("FOLD_") || e.layer == "TAB_FOLD")
    }));
    out.push_str(&if sheet.placements.iter().any(|p| {
        p.part
            .entities
            .iter()
            .any(|e| e.layer == positioning::LAYER || e.layer == positioning::BOTTOM)
    }) {
        positioning::dxf_layers(
            layers,
            sheet.placements.iter().any(|p| {
                p.part
                    .entities
                    .iter()
                    .any(|e| e.layer == positioning::BOTTOM)
            }),
        )
    } else {
        layers
    });
    if matches!(
        content,
        SheetDxfContent::All
            | SheetDxfContent::Guides
            | SheetDxfContent::OtherGuides
            | SheetDxfContent::Labels
            | SheetDxfContent::Underside
    ) {
        out.push_str(&format!(
        "0\nTEXT\n8\nGUIDE\n10\n5\n20\n5\n40\n4\n1\nSHEET {sheet_number} OF {sheet_count} - {}\n",
        utilization_label(percent)
    ));
    }
    if matches!(content, SheetDxfContent::Underside) {
        out.push_str("0\nTEXT\n8\nGUIDE\n10\n5\n20\n11\n40\n3\n1\nUNDERSIDE - REGISTERED LEFT/RIGHT SHEET FLIP - ENGRAVE ONLY\n");
    }
    let mut handle = 0x100u32;
    for placement in &sheet.placements {
        for entity in &placement.part.entities {
            let guide = matches!(
                entity.layer.as_str(),
                "GUIDE"
                    | "PART_IDS"
                    | "ENGRAVE_GUIDES"
                    | "SEAM_IDS"
                    | "FOLD_IDS"
                    | "FOLD_MOUNTAIN"
                    | "FOLD_VALLEY"
                    | "TAB_FOLD"
                    | "POSITIONING"
                    | "POSITIONING_BOTTOM"
            );
            if match content {
                SheetDxfContent::All => entity.layer != positioning::BOTTOM,
                SheetDxfContent::Cut => !guide,
                SheetDxfContent::Guides => guide && entity.layer != positioning::BOTTOM,
                SheetDxfContent::OtherGuides => {
                    guide
                        && entity.layer != positioning::LAYER
                        && entity.layer != positioning::BOTTOM
                }
                SheetDxfContent::Labels => guide && entity.kind == "TEXT",
                SheetDxfContent::Underside => {
                    matches!(entity.layer.as_str(), "POSITIONING_BOTTOM" | "PART_IDS")
                }
                SheetDxfContent::Layer(layer) => entity.layer == layer,
            } {
                append_entity(&mut out, entity, placement, None, &mut handle);
            }
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

fn create_nested_sheet_layout(
    layout: &sheet_export::Layout<'_>,
    sheet_usage: &[Option<f64>],
    stock_area: f64,
    sheet_width: f64,
    min: [f64; 3],
    max: [f64; 3],
) -> Result<Value, PluginError> {
    let tree = run_json("component.list", json!({"compact":true}))?;
    let used_names = tree["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|component| component["name"].as_str())
        .collect::<std::collections::HashSet<_>>();
    let name = (1..)
        .map(|number| {
            if number == 1 {
                "Nested Sheet DXF".to_string()
            } else {
                format!("Nested Sheet DXF ({number})")
            }
        })
        .find(|name| !used_names.contains(name.as_str()))
        .unwrap();
    let component = run_json("component.create", json!({"name":name,"activate":false}))?;
    let component_id = component
        .get("component")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            invalid(
                "create_editable_layout",
                "SolidCraft did not identify the new sheet component",
            )
        })?;

    // Each sketch keeps the DXF's local 1:1 coordinates. Its plane is placed
    // beside the model, with the sheets laid out side by side.
    let gap = 20.0;
    let mut features = Vec::new();
    let sheets = layout.packed;
    let mirrored = positioning::mirrored_sheets(sheets, sheet_width);
    let mut hidden = Vec::new();
    let mut layouts = Vec::with_capacity(sheets.len());
    for (index, sheet) in sheets.iter().enumerate() {
        let number = index + 1;
        let origin = [
            max[0] + gap + index as f64 * (sheet_width + gap),
            min[1],
            min[2],
        ];
        let percent = utilization_percent(sheet_usage[index], stock_area);
        let folded = sheet
            .placements
            .iter()
            .any(|p| p.part.entities.iter().any(|e| e.layer == "FOLD_IDS"));
        let positioned = sheet.placements.iter().any(|p| {
            p.part
                .entities
                .iter()
                .any(|e| e.layer == positioning::LAYER)
        });
        let mut roles = vec![
            ("Cut", SheetDxfContent::Cut),
            (
                "Guides",
                if folded {
                    SheetDxfContent::Labels
                } else if positioned {
                    SheetDxfContent::OtherGuides
                } else {
                    SheetDxfContent::Guides
                },
            ),
        ];
        if positioned {
            roles.push(("Positioning", SheetDxfContent::Layer(positioning::LAYER)));
        }
        if sheet.placements.iter().any(|p| {
            p.part
                .entities
                .iter()
                .any(|e| e.layer == positioning::BOTTOM)
        }) {
            roles.push((
                "Underside positioning (mirrored)",
                SheetDxfContent::Underside,
            ));
        }
        if folded {
            for (role, layer) in [
                ("Mountain folds", "FOLD_MOUNTAIN"),
                ("Valley folds", "FOLD_VALLEY"),
                ("Tab folds", "TAB_FOLD"),
            ] {
                if sheet
                    .placements
                    .iter()
                    .any(|p| p.part.entities.iter().any(|e| e.layer == layer))
                {
                    roles.push((role, SheetDxfContent::Layer(layer)));
                }
            }
        }
        let role_names: Vec<_> = roles.iter().map(|(role, _)| *role).collect();
        let mut names = Vec::with_capacity(roles.len());
        for (role, content) in roles {
            let name = regeneration::label(format!("Sheet {number:03} {role}"));
            let sketch = run_json(
                "sketch.create",
                json!({
                    "name":name,
                    "plane":{"origin":origin,"x_dir":[1,0,0],"y_dir":[0,1,0]},
                }),
            )?;
            let actual_name = sketch["name"].as_str().unwrap_or(&name);
            let dxf = if matches!(content, SheetDxfContent::Underside) {
                single_sheet_dxf(&mirrored[index], number, sheets.len(), percent, content)
            } else {
                layout.sheet_dxf(index, percent, content)
            };
            run_json(
                "sketch.insert_dxf",
                json!({"text":dxf,"fixed":false,"group":false}),
            )?;
            run_json("sketch.finish", json!({}))?;
            let id = sketch["sketch"].as_u64().ok_or_else(|| {
                invalid(
                    "create_editable_layout",
                    format!("SolidCraft did not identify {actual_name}"),
                )
            })?;
            if let Some(color) = match role {
                "Mountain folds" => Some("#00ff00"),
                "Tab folds" => Some("#ff8800"),
                "Positioning" => Some("#00bcd4"),
                "Underside positioning (mirrored)" => Some("#a329a3"),
                _ => None,
            } {
                run_json("sketch.set_color", json!({"sketch":id,"color":color}))?;
            }
            features.push(id);
            if matches!(content, SheetDxfContent::Underside) {
                hidden.push(id);
            }
            names.push(actual_name.to_string());
        }
        let mut report = json!({
            "sheet":number, "cut_sketch":names[0], "guide_sketch":names[1],
            "part_labels":sheet.placements.iter().map(|p| &p.part.label).collect::<Vec<_>>(),
            "utilization_percent":percent
        });
        if folded {
            report["fold_sketches"] = json!(
                role_names
                    .iter()
                    .zip(&names)
                    .skip(2)
                    .map(|(role, name)| json!({"role":role,"sketch":name}))
                    .collect::<Vec<_>>()
            );
        }
        layouts.push(report);
    }
    run_json(
        "component.move_features",
        json!({"features":features,"component":component_id}),
    )?;
    run_json(
        "browser.visibility",
        json!({"items":features,"visible":true}),
    )?;
    if !hidden.is_empty() {
        run_json(
            "browser.visibility",
            json!({"items":hidden,"visible":false}),
        )?;
    }
    Ok(json!({"component":component["name"],"component_id":component_id,"sheets":layouts}))
}

fn multi_layout_dxf_content(
    sheets: &[PackSheet],
    paper_w: f64,
    paper_h: f64,
    direction1: [f64; 3],
    direction2: Option<[f64; 3]>,
    second_enabled: bool,
    sheet_usage: &[Option<f64>],
    content: SheetDxfContent,
) -> Vec<u8> {
    let mut out = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n9\n$TILEMODE\n70\n1\n0\nENDSEC\n",
    );
    let sheet_pitch = paper_w + 20.0;
    let guide_x = (sheets.len() as f64) * sheet_pitch + 10.0;
    let layers = dxf_layers(sheets.iter().flat_map(|s| &s.placements).any(|p| {
        p.part
            .entities
            .iter()
            .any(|e| e.layer.starts_with("FOLD_") || e.layer == "TAB_FOLD")
    }));
    let bottom = sheets.iter().flat_map(|s| &s.placements).any(|p| {
        p.part
            .entities
            .iter()
            .any(|e| e.layer == positioning::BOTTOM)
    });
    out.push_str(&if bottom
        || sheets.iter().flat_map(|s| &s.placements).any(|p| {
            p.part
                .entities
                .iter()
                .any(|e| e.layer == positioning::LAYER)
        }) {
        positioning::dxf_layers(layers, bottom)
    } else {
        layers
    });
    for (i, sheet) in sheets.iter().enumerate() {
        let offset = i as f64 * sheet_pitch;
        out.push_str(&format!("0\nLINE\n8\nGUIDE\n10\n{offset}\n20\n0\n11\n{}\n21\n0\n0\nLINE\n8\nGUIDE\n10\n{}\n20\n0\n11\n{}\n21\n{paper_h}\n0\nLINE\n8\nGUIDE\n10\n{}\n20\n{paper_h}\n11\n{offset}\n21\n{paper_h}\n0\nLINE\n8\nGUIDE\n10\n{offset}\n20\n{paper_h}\n11\n{offset}\n21\n0\n",offset+paper_w,offset+paper_w,offset+paper_w,offset+paper_w));
        let mut dummy_handle = 0u32;
        for placement in &sheet.placements {
            let mut shifted = placement.clone();
            shifted.x += offset;
            for entity in &placement.part.entities {
                if matches!(content, SheetDxfContent::Underside) {
                    if !matches!(entity.layer.as_str(), "POSITIONING_BOTTOM" | "PART_IDS") {
                        continue;
                    }
                } else if entity.layer == positioning::BOTTOM {
                    continue;
                }
                append_entity(&mut out, entity, &shifted, None, &mut dummy_handle);
            }
        }
    }
    out.push_str(&format!(
        "0\nTEXT\n8\nGUIDE\n10\n{guide_x}\n20\n{paper_h}\n40\n5\n1\n{}\n",
        if matches!(content, SheetDxfContent::Underside) {
            "UNDERSIDE - REGISTERED LEFT/RIGHT FLIP - ENGRAVE ONLY"
        } else {
            "SHEET TO MODEL GUIDE"
        }
    ));
    if parts_max_slice(sheets, 'A') > 0 {
        out.push_str(&format!("0\nTEXT\n8\nGUIDE\n10\n{guide_x}\n20\n{}\n40\n4\n1\nBUILD +A [{:.2},{:.2},{:.2}]: A-1 TO A-{}\n",paper_h-8.0,direction1[0],direction1[1],direction1[2],parts_max_slice(sheets,'A')));
    }
    if second_enabled {
        if let Some(axis) = direction2 {
            out.push_str(&format!("0\nTEXT\n8\nGUIDE\n10\n{guide_x}\n20\n{}\n40\n4\n1\nBUILD +B [{:.2},{:.2},{:.2}]: B-1 TO B-{}\n",paper_h-16.0,axis[0],axis[1],axis[2],parts_max_slice(sheets,'B')));
        }
    }
    for (i, sheet) in sheets.iter().enumerate() {
        let labels = sheet
            .placements
            .iter()
            .map(|p| p.part.label.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "0\nTEXT\n8\nGUIDE\n10\n{guide_x}\n20\n{}\n40\n3\n1\nSHEET {} ({}): {}\n",
            paper_h - 24.0 - 6.0 * i as f64,
            i + 1,
            utilization_label(utilization_percent(sheet_usage[i], paper_w * paper_h)),
            labels
        ));
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out.into_bytes()
}

fn parts_max_slice(sheets: &[PackSheet], set: char) -> usize {
    sheets
        .iter()
        .flat_map(|sheet| sheet.placements.iter())
        .filter_map(|placement| {
            let label = placement.part.label.strip_prefix(&format!("{set}-"))?;
            label.split(['.', '-']).next()?.parse::<usize>().ok()
        })
        .max()
        .unwrap_or(0)
}

fn zip_store(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let name = name.as_bytes();
        let offset = out.len() as u32;
        let crc = crc32(data);
        push_u32(&mut out, 0x04034b50);
        push_u16(&mut out, 20);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u32(&mut out, crc);
        push_u32(&mut out, data.len() as u32);
        push_u32(&mut out, data.len() as u32);
        push_u16(&mut out, name.len() as u16);
        push_u16(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        push_u32(&mut central, 0x02014b50);
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, crc);
        push_u32(&mut central, data.len() as u32);
        push_u32(&mut central, data.len() as u32);
        push_u16(&mut central, name.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    push_u32(&mut out, 0x06054b50);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, files.len() as u16);
    push_u16(&mut out, files.len() as u16);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0);
    out
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320u32 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn run_json(command: &str, args: Value) -> Result<Value, PluginError> {
    checkpoint(false)?;
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| {
        invalid(
            "solidcraft",
            format!("{command} returned invalid JSON: {e}"),
        )
    })
}

fn bbox(body: &Value) -> Result<([f64; 3], [f64; 3]), PluginError> {
    let box_value = body
        .get("bbox")
        .ok_or_else(|| invalid("body", "body has no bounding box"))?;
    let min = vec3(
        box_value
            .get("min")
            .ok_or_else(|| invalid("body", "bounding box has no minimum"))?,
    )?;
    let max = vec3(
        box_value
            .get("max")
            .ok_or_else(|| invalid("body", "bounding box has no maximum"))?,
    )?;
    if (0..3).any(|axis| !precise_mm(min[axis]) || !precise_mm(max[axis]) || min[axis] > max[axis])
    {
        return Err(invalid(
            "body",
            "Invalid bounds or insufficient mm precision. Check scale and move the model closer to the origin.",
        ));
    }
    Ok((min, max))
}

fn is_mesh_body(body: &Value) -> bool {
    body.get("measured_by").and_then(Value::as_str) == Some("mesh")
        || body
            .get("face_types")
            .and_then(|types| types.get("mesh"))
            .and_then(Value::as_u64)
            .is_some_and(|count| count > 0)
}

fn vec3(value: &Value) -> Result<[f64; 3], PluginError> {
    let a = value
        .as_array()
        .ok_or_else(|| invalid("direction", "expected three coordinates"))?;
    if a.len() != 3 {
        return Err(invalid("direction", "expected three coordinates"));
    }
    Ok([
        a[0].as_f64()
            .ok_or_else(|| invalid("direction", "invalid coordinate"))?,
        a[1].as_f64()
            .ok_or_else(|| invalid("direction", "invalid coordinate"))?,
        a[2].as_f64()
            .ok_or_else(|| invalid("direction", "invalid coordinate"))?,
    ])
}

fn projected_bounds(min: [f64; 3], max: [f64; 3], axis: [f64; 3]) -> (f64, f64) {
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for mask in 0..8 {
        let p = [
            if mask & 1 == 0 { min[0] } else { max[0] },
            if mask & 2 == 0 { min[1] } else { max[1] },
            if mask & 4 == 0 { min[2] } else { max[2] },
        ];
        let d = p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2];
        low = low.min(d);
        high = high.max(d);
    }
    (low, high)
}

fn plane_axes(normal: [f64; 3], rotation_z_deg: f64) -> ([f64; 3], [f64; 3]) {
    let (sz, cz) = rotation_z_deg.to_radians().sin_cos();
    let before_z = [
        cz * normal[0] + sz * normal[1],
        -sz * normal[0] + cz * normal[1],
        normal[2],
    ];
    let reference = if before_z[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = normalize_unchecked(cross(reference, before_z));
    let y = normalize_unchecked(cross(before_z, x));
    let rotate_z = |axis: [f64; 3]| {
        [
            cz * axis[0] - sz * axis[1],
            sz * axis[0] + cz * axis[1],
            axis[2],
        ]
    };
    (rotate_z(x), rotate_z(y))
}

fn slice_direction(params: &Value) -> Result<[f64; 3], PluginError> {
    euler_direction(params, "rotation_x_deg", "rotation_y_deg", "rotation_z_deg")
}

fn slice_direction_2(params: &Value) -> Result<[f64; 3], PluginError> {
    euler_direction(
        params,
        "set2_rotation_x_deg",
        "set2_rotation_y_deg",
        "set2_rotation_z_deg",
    )
}

fn euler_direction(params: &Value, x: &str, y: &str, z: &str) -> Result<[f64; 3], PluginError> {
    let rx = number(
        params,
        x,
        if x == "set2_rotation_x_deg" {
            90.0
        } else {
            0.0
        },
    )?
    .to_radians();
    let ry = number(params, y, 0.0)?.to_radians();
    let rz = number(params, z, if z == "rotation_z_deg" { 90.0 } else { 0.0 })?.to_radians();
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let (sz, cz) = rz.sin_cos();
    // Apply world-axis Euler rotations X, then Y, then Z to the world Z vector.
    let after_x = [0.0, -sx, cx];
    let after_y = [sy * after_x[2], after_x[1], cy * after_x[2]];
    Ok(normalize_unchecked([
        cz * after_y[0] - sz * after_y[1],
        sz * after_y[0] + cz * after_y[1],
        after_y[2],
    ]))
}

fn normalize_unchecked(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt();
    [v[0] / length, v[1] / length, v[2] / length]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn evenly_from(first: f64, pitch: f64, count: usize) -> Vec<f64> {
    (0..count).map(|i| first + pitch * i as f64).collect()
}

fn number(params: &Value, field: &str, default: f64) -> Result<f64, PluginError> {
    let value = params.get(field).and_then(Value::as_f64).unwrap_or(default);
    if !value.is_finite() {
        return Err(invalid(field, "must be finite"));
    }
    Ok(value)
}

fn positive(params: &Value, field: &str, default: f64) -> Result<f64, PluginError> {
    let value = number(params, field, default)?;
    if value <= 0.0 {
        return Err(invalid(field, "must be greater than zero"));
    }
    Ok(value)
}

fn nonnegative(params: &Value, field: &str, default: f64) -> Result<f64, PluginError> {
    let value = number(params, field, default)?;
    if value < 0.0 {
        return Err(invalid(field, "must be zero or greater"));
    }
    Ok(value)
}

fn integer(params: &Value, field: &str, default: usize) -> Result<usize, PluginError> {
    match params.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| invalid(field, "must be a positive integer")),
    }
}

fn safe_prefix(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .take(40)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "slice".into()
    } else {
        trimmed.into()
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

export!(Plugin);

#[cfg(test)]
mod phase_two_tests {
    use super::*;

    #[test]
    fn pitch_defaults_to_stock_and_ignores_hidden_count() {
        for count in [1, 20, 50] {
            let mut p = json!({"distribution":"spacing","slice_count":count,"spacing_mm":3.0});
            let mut patches = serde_json::Map::new();
            update_auto_spacing(
                &mut patches,
                &mut p,
                "spacing_mm",
                "spacing_auto_reference_mm",
                2.99,
            );
            assert_eq!(p["spacing_mm"], 2.99);
            let (positions, pitch, _) = slice_positions(
                &p,
                [0.; 3],
                [100., 100., 150.],
                [0., 0., 1.],
                "distribution",
                "spacing_mm",
                "slice_count",
                2.99,
            )
            .unwrap();
            assert_eq!(positions.len(), 50);
            assert_eq!(pitch, Some(2.99));
            assert!((positions.len() as f64 * 2.99 - 149.5).abs() < 1e-8);
        }
        assert_eq!(default_pitch(3.175), 3.18);
        let mut p = json!({"spacing_mm":3.07,"spacing_auto_reference_mm":3.});
        update_auto_spacing(
            &mut serde_json::Map::new(),
            &mut p,
            "spacing_mm",
            "spacing_auto_reference_mm",
            2.99,
        );
        assert_eq!(p["spacing_mm"], 3.07);
        assert!(
            slice_positions(
                &json!({"spacing_mm":2.98}),
                [0.; 3],
                [10.; 3],
                [0., 0., 1.],
                "distribution",
                "spacing_mm",
                "slice_count",
                2.99
            )
            .is_err()
        );
    }

    #[test]
    fn joint_inspection_choices_are_bound_to_source_and_slice_settings() {
        let design = json!({"name":"Fixture","units":"mm","revision":4});
        let body = json!({"name":"Source","bbox":{"min":[0,0,0],"max":[41,28,36]}});
        let mut settings = json!({"distribution":"count","slice_count":4,"set2_enabled":true,
            "set2_distribution":"count","set2_slice_count":4,"omit_slices_b":"1,4"});
        let scope = joint_inspection_scope(&design, &body, &settings);
        let joints = [
            json!({"number":1,"parts":["A-2","B-2.2"],"joint_id":"A-2/B-2.2",
            "status":"estimated","fit_allowance_mm":0}),
        ];
        let mut patches = serde_json::Map::new();
        joint_inspection_controls(&mut patches, &settings, &scope, &joints);
        let selection = patches["inspect_joint"]["choices"][1]["const"].clone();
        assert_eq!(
            patches["inspect_joint"]["choices"][1]["title"],
            "1 · A-2 / B-2.2"
        );
        settings["inspect_joint"] = selection;
        let key = joint_inspection_request(&settings, &scope)
            .unwrap()
            .unwrap();
        assert_eq!(inspection_row(&joints, key), Some(&joints[0]));
        assert_eq!(joint_inspection_scope(&design, &body, &settings), scope);
        settings["assembly_step"] = json!(2);
        assert_eq!(joint_inspection_scope(&design, &body, &settings), scope);

        settings["omit_slices_b"] = json!("1,3,4");
        let changed = joint_inspection_scope(&design, &body, &settings);
        assert!(joint_inspection_request(&settings, &changed).is_err());
        joint_inspection_controls(&mut patches, &settings, &changed, &joints);
        assert_eq!(patches["inspect_joint"]["value"], "None");
        settings["inspect_joint"] = json!("None");
        assert_eq!(joint_inspection_request(&settings, &changed), Ok(None));
    }

    #[test]
    fn revision_tracks_source_settings_and_not_the_review_controls() {
        let design = json!({"units":"mm","revision":7});
        let body = json!({"name":"A","bbox":{"min":[0,0,0],"max":[10,20,30]}});
        let settings = json!({"size_x_mm":10,"rotation_x_deg":0});
        let id = job_revision(&design, &body, &settings).unwrap();
        let mut edited = settings.clone();
        edited["review_revision"] = json!("old");
        edited["acknowledge_warnings"] = json!(true);
        assert_eq!(job_revision(&design, &body, &edited).unwrap(), id);
        for (field, value) in [
            ("size_x_mm", json!(20)),
            ("rotation_x_deg", json!(1)),
            ("set2_enabled", json!(true)),
            ("regeneration", json!("auto")),
            ("compensation_mode", json!("External")),
            ("kerf_mm", json!(0.2)),
        ] {
            let mut changed = edited.clone();
            changed[field] = value;
            let next = job_revision(&design, &body, &changed).unwrap();
            assert_ne!(id, next);
        }
        let next = job_revision(&json!({"units":"mm","revision":8}), &body, &edited).unwrap();
        assert_ne!(id, next);
        assert_ne!(
            id,
            job_revision(&design, &json!({"name":"B"}), &edited).unwrap()
        );
        assert!(job_revision(&json!({"units":"unknown","revision":7}), &body, &settings).is_err());
    }

    #[test]
    fn malformed_parameters_never_fall_back_to_defaults() {
        for field in ["spacing_mm", "rotation_x_deg", "set2_rotation_y_deg"] {
            assert!(validate_inputs(&json!({(field):"NaN"})).is_err());
            assert!(validate_inputs(&json!({(field):null})).is_err());
        }
        assert!(validate_inputs(&json!({"rotation_x_deg":-45,"fit_tolerance_mm":-0.1})).is_ok());
    }

    #[test]
    fn preview_and_budget_fail_closed() {
        assert!(preview_mode(&json!({})).is_err());
        assert!(preview_mode(&json!({"preview":"false"})).is_err());
        assert!(preview_mode(&json!({"preview":true})).unwrap());
        assert!(!preview_mode(&json!({"preview":false})).unwrap());
        assert!(matches!(check_budget(1, true), Err(PluginError::Cancelled)));
        assert!(check_budget(HOST_LIMIT - CLEANUP_RESERVE, false).is_err());
        assert!(check_budget(HOST_LIMIT - CLEANUP_RESERVE - 1, false).is_ok());
    }

    #[test]
    fn fit_sign_and_subdivision_guard() {
        assert!(linear_match(compensated_width(3.0, 0.1, 0.05), 3.05));
        assert!(linear_match(compensated_width(3.0, -0.1, 0.05), 2.85));
        let result = slice_positions(
            &json!({"spacing_mm": 0.1}),
            [0.0; 3],
            [1e10; 3],
            [0.0, 0.0, 1.0],
            "distribution",
            "spacing_mm",
            "slice_count",
            0.1,
        );
        assert!(result.is_err());
    }

    #[test]
    fn geometry_thresholds_and_local_frames() {
        assert!(linear_match(0.0, 0.001));
        assert!(!linear_match(0.0, 0.001001));
        assert!(linear_match(1e9, 1e9 + 0.0009));
        assert!(!linear_match(1e15, 1e15));
        assert!(!linear_match(f64::INFINITY, f64::INFINITY));
        assert!(parallel_normals(0.01_f64.to_radians().sin()));
        assert!(!parallel_normals(0.0101_f64.to_radians().sin()));
        for gap in [0.0099, 0.01, 0.0101] {
            let ends = vec![[0., 0.], [gap, 0.]];
            assert_eq!(repair_pairs(&ends, DEFAULT_REPAIR_MM).is_ok(), gap <= 0.01);
        }
        assert!(repair_pairs(&[[0., 0.], [0.005, 0.], [0.006, 0.], [0.007, 0.]], 0.01).is_err());
        assert!(repair_pairs(&[[0., 0.], [0.1, 0.]], 0.2).is_ok());
        assert!(repair_pairs(&[[0., 0.], [0.1, 0.]], 0.0).is_err());
    }
}

#[cfg(test)]
mod stacked_tests {
    use super::*;

    #[test]
    fn body_selection_requires_one_match() {
        let bodies = [json!({"name":"Control"}), json!({"name":"Target"})];
        assert_eq!(select_body(&bodies, Some("Target")).unwrap(), &bodies[1]);
        assert!(select_body(&bodies, None).is_err());
        assert!(select_body(&bodies, Some("missing")).is_err());
        assert!(select_body(&[bodies[1].clone(), bodies[1].clone()], Some("Target")).is_err());
    }

    #[test]
    fn omissions_use_feasible_positions_and_keep_original_numbers() {
        let mut settings = json!({
            "distribution":"count","slice_count":12,"omit_slices_a":"2,5-6,5",
            "set2_distribution":"spacing","set2_spacing_mm":6,"omit_slices_b":"1"
        });
        let plan = |params: &Value, second| {
            slice_plan(params, [0.; 3], [60., 70., 24.], [0., 0., 1.], 3., second)
        };
        let first = plan(&settings, false).unwrap();
        assert_eq!(first.capacity, 8);
        assert_eq!(first.positions.len(), 8);
        assert_eq!(first.spacing, Some(3.0));
        assert_eq!(first.omitted, [2, 5, 6].into_iter().collect());
        let other = plan(&settings, true).unwrap();
        assert_eq!(other.positions.len(), 4);
        assert_eq!(other.omitted, [1].into_iter().collect());
        for invalid in ["0", "9", "4-2", "2,,5"] {
            settings["omit_slices_a"] = json!(invalid);
            assert!(plan(&settings, false).is_err());
        }
    }

    #[test]
    fn island_order_keeps_body_and_profile_together() {
        let island = |name: &str, x: f64| SliceIsland {
            names: vec![name.into()],
            profile: DxfPart {
                slice: 4,
                label: String::new(),
                entities: Vec::new(),
                min_x: x,
                max_x: x + 1.,
                min_y: 0.,
                max_y: 1.,
            },
        };
        let mut slice = SliceBody {
            slice_number: 4,
            offset_mm: 0.,
            plane_offset_mm: 0.,
            profile: None,
            islands: vec![island("right", 5.), island("left", -5.)],
            body_names: vec!["right".into(), "left".into()],
        };
        order_stack_islands(&mut slice.islands);
        assert_eq!(slice.islands[0].names[0], "left");
        assert_eq!(slice.islands[0].profile.min_x, -5.);
        assert_eq!(slice_part_label('A', &slice, 0), "A-4.1");
        assert_eq!(slice_part_label('A', &slice, 1), "A-4.2");
    }
}

#[cfg(test)]
mod nesting_tests {
    use super::*;

    #[test]
    fn control_spline_polyline_preserves_endpoints_and_bounds_chord_error() {
        let mut curve = json!({
            "type":"spline", "degree":3, "control":true, "periodic":false,
            "knots":[2,2,2,2,4,4,4,4],
            "points_at":[[0,0],[0,10],[10,10],[10,0]]
        });
        let entity = sketch_curve_entity(&curve, "HOLES").unwrap();
        let segments = boundary_segments([&entity]).unwrap();
        assert_eq!(entity.layer, "HOLES");
        assert_eq!(segments.first().unwrap().a, [0.0, 0.0]);
        assert_eq!(segments.last().unwrap().b, [10.0, 0.0]);
        for i in 0..=1000 {
            let t = f64::from(i) / 1000.0;
            let sample = [10.0 * t * t * (3.0 - 2.0 * t), 30.0 * t * (1.0 - t)];
            assert!(
                segments
                    .iter()
                    .any(|e| point_segment_distance2(sample, e) <= 0.005_f64.powi(2))
            );
        }
        let trim = [[8.4375, 5.625], [1.5625, 5.625]];
        let reversed = spline_polyline(&curve, Some(trim)).unwrap();
        assert_eq!(reversed.first(), Some(&trim[0]));
        assert_eq!(reversed.last(), Some(&trim[1]));
        assert!(reversed.iter().any(|p| p[1] > 7.49));
        curve["weights"] = json!([1, 0, 1, 1]);
        assert!(sketch_curve_entity(&curve, "HOLES").is_err());
    }

    #[test]
    fn closed_weighted_section_spline_stays_within_chord_tolerance() {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let curve = json!({
            "type":"spline", "degree":2, "control":true, "periodic":false,
            "knots":[0,0,0,1,1,2,2,3,3,4,4,4],
            "points_at":[[10,0],[10,10],[0,10],[-10,10],[-10,0],[-10,-10],[0,-10],[10,-10],[10,0]],
            "weights":[1,w,1,w,1,w,1,w,1]
        });
        let entity = sketch_curve_entity(&curve, "OUTLINE").unwrap();
        let segments = boundary_segments([&entity]).unwrap();
        assert_eq!(segments.first().unwrap().a, segments.last().unwrap().b);
        for i in 0..360 {
            let (y, x) = f64::from(i).to_radians().sin_cos();
            assert!(segments.iter().any(|e| {
                point_segment_distance2([x * 10., y * 10.], e) <= SPLINE_FLATNESS_MM.powi(2)
            }));
        }
    }

    #[test]
    fn linear_recovery_uses_trimmed_edges_and_refuses_a_gap() {
        let curves = json!([
            {"id":"a","type":"line","start_at":[-1,0],"end_at":[4,0]},
            {"id":"b","type":"line","start_at":[4,0],"end_at":[0,3]},
            {"id":"c","type":"line","start_at":[0,3],"end_at":[0,0]},
            {"id":"d","type":"line","start_at":[0,0],"end_at":[0,0]}
        ]);
        let mut profile = json!({"curves":["a", "b", "c", "d"],"holes":[], "hole_pieces":[],
            "outer_pieces":[
                {"curve":"a","start":[0,0],"end":[4,0]},
                {"curve":"b","start":[4,0],"end":[0,3]},
                {"curve":"c","start":[0,3],"end":[0,0]},
                {"curve":"d","start":[0,0],"end":[0,0]}
            ]
        });
        let detail = |profile: &Value| json!({"curves":curves, "profiles":[profile]});
        let (_, raw) = sketch_profile_parts(&detail(&profile), 4, None, false).unwrap();
        assert!(cut_profile_issue(&raw[0]).is_some());
        let (_, repaired) = sketch_profile_parts(&detail(&profile), 4, None, true).unwrap();
        assert_eq!(repaired.len(), 1);
        assert_eq!(part_material_area(&repaired[0]), Some(6.0));
        profile["outer_pieces"][0]["start"] = json!([0.015, 0]);
        assert!(sketch_profile_parts(&detail(&profile), 4, None, true).is_err());
    }

    fn triangle(slice: usize, points: [[f64; 2]; 3]) -> DxfPart {
        let mut pairs = vec![(70, "1".into())];
        for [x, y] in points {
            pairs.extend([(10, x.to_string()), (20, y.to_string())]);
        }
        DxfPart {
            slice,
            label: format!("A-{slice}"),
            entities: vec![DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: "OUTLINE".into(),
                pairs,
            }],
            min_x: 0.0,
            min_y: 0.0,
            max_x: 100.0,
            max_y: 100.0,
        }
    }

    #[test]
    fn phase7_review_is_bound_to_source_settings_and_findings() {
        let design = json!({"units":"mm","revision":2});
        let body = json!({"name":"A"});
        let mut settings = json!({"material_thickness_mm":3});
        let id = job_revision(&design, &body, &settings).unwrap();
        let mut result = json!({"job_revision":id,"slice_diagnostics":[{"kind":"thin","set":"A","slice":1}],
            "interlocking":null,"insertion":null});
        let warnings = export_findings(result.as_object().unwrap());
        let mut patches = serde_json::Map::new();
        review_controls(&mut patches, &settings, &id, true, Some("Thin A-3"));
        assert!(
            patches["acknowledge_warnings"]["hint"]
                .as_str()
                .unwrap()
                .contains("Thin A-3")
        );
        settings["review_revision"] = patches["review_revision"]["value"].clone();
        assert_eq!(review_export(&id, &warnings, &settings), "review");
        settings["acknowledge_warnings"] = json!(true);
        assert_eq!(job_revision(&design, &body, &settings).unwrap(), id);
        assert_eq!(review_export(&id, &warnings, &settings), "approved");
        assert_eq!(review_export("new", &warnings, &settings), "review");
        review_controls(&mut patches, &settings, "new", true, None);
        assert_eq!(patches["acknowledge_warnings"]["value"], false);
        assert_eq!(patches["review_revision"]["value"], "expired");
        let mut changed = warnings.clone();
        changed[0]["revision"] = json!("new");
        assert_eq!(review_export(&id, &changed, &settings), "review");
        result["interlocking"] = json!({"rejected_crossings":[{"joint_id":"A-1/B-1"}]});
        let mixed = export_findings(result.as_object().unwrap());
        assert_eq!(review_export(&id, &mixed, &settings), "blocked");
        result["slice_diagnostics"][0]["kind"] = json!("invalid");
        result["interlocking"] = Value::Null;
        assert_eq!(
            review_export(
                &id,
                &export_findings(result.as_object().unwrap()),
                &settings
            ),
            "blocked"
        );
        assert_eq!(review_export(&id, &[], &settings), "clear");
    }

    #[test]
    fn phase7_interruption_lists_exact_file_and_part_inventory() {
        let sheets: Vec<_> = (1..=2)
            .map(|i| PackSheet {
                placements: vec![Placement {
                    part: triangle(i, [[0.; 2]; 3]),
                    x: 0.,
                    y: 0.,
                    rotate: false,
                }],
                ..Default::default()
            })
            .collect();
        let outputs = vec![
            ("x-sheet-001.dxf".into(), vec![1]),
            ("x-sheet-002.eps".into(), vec![2]),
            ("x.zip".into(), vec![3]),
        ];
        let mut saved = Vec::new();
        let error = transfer_outputs(&outputs, &sheets, |_, bytes| {
            if bytes == [2] {
                return Err(PluginError::PermissionDenied("denied".into()));
            }
            saved.extend_from_slice(bytes);
            Ok(())
        })
        .unwrap_err();
        assert_eq!(saved, [1]);
        let text = plugin_error_message(&error);
        for expected in [
            "Completed: x-sheet-001.dxf [A-1]",
            "Failed or incomplete: x-sheet-002.eps [A-2]",
            "Not written: x.zip [A-1, A-2]",
        ] {
            assert!(text.contains(expected), "{text}");
        }
        let mut attempts = 0;
        assert!(
            transfer_outputs(&outputs, &sheets, |_, _| {
                attempts += 1;
                Err(PluginError::Unsupported("cancelled".into()))
            })
            .is_err()
        );
        assert_eq!(attempts, 1);
        assert!(transfer_outputs(&outputs, &sheets, |_, _| Ok(())).is_ok());
    }

    #[test]
    fn assembly_guide_maps_slots_and_rotated_parts() {
        let make_slice = |name: &str, sign: f64| {
            let mut part = triangle(1, [[0.0; 2]; 3]);
            part.label = name.into();
            part.min_x = -40.0;
            part.max_x = 40.0;
            part.min_y = -30.0;
            part.max_y = 30.0;
            let mut pairs = vec![(70, "1".into())];
            for [x, y] in [
                [-40.0, -30.0],
                [-1.5, -30.0],
                [-1.5, 0.0],
                [1.5, 0.0],
                [1.5, -30.0],
                [40.0, -30.0],
                [40.0, 30.0],
                [-40.0, 30.0],
            ] {
                pairs.extend([(10, x.to_string()), (20, (sign * y).to_string())]);
            }
            part.entities[0].pairs = pairs;

            SliceBody {
                slice_number: 1,
                offset_mm: 0.0,
                plane_offset_mm: 0.0,
                profile: Some(part.clone()),
                islands: vec![SliceIsland {
                    names: vec![name.into()],
                    profile: part,
                }],
                body_names: vec![name.into()],
            }
        };
        let a = [make_slice("A-1", 1.0)];
        let b = [make_slice("B-1", -1.0)];
        let joints = [("A-1".into(), "B-1".into(), [0., 0., -1.], [[0.; 2]; 2])];
        let mut parts = assembly::plan([&a, &b], &joints, true);
        let mut sheet = PackSheet::default();
        for part in &parts {
            let mut profile = part.island.profile.clone();
            profile
                .entities
                .push(text_entity(&part.label, [15.0, 10.0], 3.0));
            sheet.placements.push(Placement {
                part: profile,
                x: 0.,
                y: 0.,
                rotate: part.label == "B-1",
            });
        }
        let families = [[1., 0., 0.], [0., 1., 0.]].map(|normal| interlock::Family {
            normal,
            axes: plane_axes(normal, 0.),
        });
        assert_eq!(
            assembly::validate(&mut parts, families, true, 3.)["clear"],
            true
        );
        let sheets = [sheet];
        let html = assembly::guide(&parts, &sheets, families, true, 3., None, "", false);
        let id = &parts[0].label;
        let seam = json!({"id":format!("{id}-J1"),"parent":id,"joint":"Puzzle","axis":0,"pieces":[format!("{id}-S1"),format!("{id}-S2")]});
        let expanded = assembly::expand_steps(&parts, &sheets, families, &[seam], -0.1);
        assert_eq!(expanded[1]["status"], "review");
        let print = assembly::guide_steps(
            &parts,
            &sheets,
            families,
            true,
            3.,
            None,
            "",
            true,
            &std::collections::BTreeMap::new(),
            &expanded,
        );
        assert!(
            print.find("-S2</label>").unwrap() < print.find("Insert the assembled parent").unwrap()
        );
        assert!(print.contains("face normal") && print.contains("Interference at the fitted seam"));
        let steps = assembly::step_map(&parts, &sheets, families);
        assert_eq!(steps[1]["slots"][0]["mate"], "A-1");
        assert_eq!(steps[0]["slots"][0]["mate"], "B-1");
        assert_eq!(steps[1]["status"], "clear");
        assert_eq!(html.matches("Approach XYZ").count(), steps.len());
        assert_eq!(html.matches("<article ").count(), 2);
        assert_eq!(html.matches("<svg ").count(), 2);
        for text in [
            "1 → A-1",
            "1 → B-1",
            "Turn 90°",
            "0.0° clockwise",
            "Slot for B-1",
        ] {
            assert!(html.contains(text), "{text}");
        }
        let reverse = [("A-1".into(), "B-1".into(), [0., 0., 1.], [[0.; 2]; 2])];
        let mut parts = assembly::plan([&a, &b], &reverse, true);
        let check = assembly::validate(&mut parts, families, true, 3.);
        assert_eq!(check["issues"][0]["obstacles"], json!(["A-1"]));
        let blocked = assembly::step_map(&parts, &[], families);
        assert_eq!(blocked[1]["status"], "review");
        assert_eq!(blocked[1]["warning"], check["issues"][0]["reason"]);
        assert!(blocked[1]["sheet"].is_null());
        let review = assembly::guide(&parts, &sheets, families, true, 3., None, "<issue>", true);
        assert!(review.contains("Possible collision with A-1"));
        assert!(review.contains("Review only") && review.contains("&lt;issue&gt;"));
        if let Some(dir) = std::env::var_os("SLABLABS_TEST_OUTPUT") {
            let dir = std::path::PathBuf::from(dir);
            let blocked = assembly::guide(
                &parts,
                &sheets,
                families,
                true,
                3.,
                None,
                "Example: the requested slide is reversed. B-1 would hit A-1 before seating.",
                true,
            );
            std::fs::write(dir.join("assembly-blocked.html"), blocked).unwrap();
            std::fs::write(dir.join("assembly-clear.html"), html).unwrap();
        }
    }

    #[test]
    fn assembly_overlap_respects_holes_and_part_ids() {
        let outer = triangle(1, [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]);
        let mut hollow = outer.clone();
        let mut hole = circle_entity([20.0, 20.0], 10.0);
        hole.layer = "HOLES".into();
        hollow.entities.push(hole);
        let inside_hole = triangle(3, [[19.0, 19.0], [21.0, 19.0], [20.0, 21.0]]);
        let edge_contact = triangle(3, [[100.0, 100.0], [100.0, 0.0], [0.0, 100.0]]);
        let outline = profile_segments(&outer).unwrap();
        assert!(profiles_overlap(&outline, &outline));
        assert!(!profiles_overlap(
            &outline,
            &profile_segments(&edge_contact).unwrap()
        ));

        let layer = |slice_number, parts: Vec<DxfPart>| SliceBody {
            slice_number,
            offset_mm: 0.0,
            plane_offset_mm: 0.0,
            profile: None,
            islands: parts
                .into_iter()
                .map(|profile| SliceIsland {
                    names: Vec::new(),
                    profile,
                })
                .collect(),
            body_names: Vec::new(),
        };
        let slices = [layer(1, vec![hollow]), layer(3, vec![outer, inside_hole])];
        assert_eq!(unsupported_assembly_islands(&slices), ["A-3.2"]);
    }

    #[test]
    fn free_rectangles_preserve_mixed_stock_clearance() {
        let parts: Vec<_> = (1..=31)
            .map(|i| {
                let mut p = triangle(i, [[0., 0.], [10., 0.], [0., 10.]]);
                p.max_x = (31 + i * 47 % 118) as f64;
                p.max_y = (49 + i * 37 % 102) as f64;
                p
            })
            .collect();
        let sheets = free_pack(&parts, 390., 390., 5., 1.5, true, false).unwrap();
        let mut ids = std::collections::BTreeSet::new();
        for sheet in &sheets {
            for (i, p) in sheet.placements.iter().enumerate() {
                assert!(ids.insert(p.part.slice));
                let (w, h) = placement_size(&p.part, p.rotate);
                assert!(p.x >= 5. && p.y >= 5. && p.x + w <= 395. && p.y + h <= 395.);
                for q in &sheet.placements[..i] {
                    let (u, v) = placement_size(&q.part, q.rotate);
                    assert!(
                        p.x + w + 1.5 <= q.x
                            || q.x + u + 1.5 <= p.x
                            || p.y + h + 1.5 <= q.y
                            || q.y + v + 1.5 <= p.y
                    );
                }
            }
        }
        assert_eq!(ids.len(), parts.len());
    }

    fn stock_part(id: usize, w: f64, h: f64) -> DxfPart {
        let mut p = triangle(id, [[0., 0.], [w, 0.], [0., h]]);
        p.max_x = w;
        p.max_y = h;
        p
    }

    #[test]
    fn compensation_keeps_fit_and_projects_both_faces() {
        assert_eq!(
            path_kerf(&json!({"compensation_mode":"External","kerf_mm":0.2})).unwrap(),
            0.
        );
        assert_eq!(path_kerf(&json!({"kerf_mm":0.2})).unwrap(), 0.2);
        assert!(path_kerf(&json!({"compensation_mode":"Legacy"})).is_err());
        assert!(
            (interlock::projected_span(3., 0.5, 60_f64.to_radians().sin()) - 5.196152423).abs()
                < 1e-8
        );
        assert_eq!(interlock::projected_span(3., 0., 1.), 3.);
    }

    #[test]
    fn compensation_moves_opposite_boundaries_and_blocks_collapse() {
        let v = vec![[0., 0.], [100., 0.], [100., 60.], [0., 60.]];
        let out = offset_ring(&v, 0.1).unwrap();
        assert_eq!(out[0], [-0.1, -0.1]);
        assert_eq!(out[2], [100.1, 60.1]);
        let rev = v.iter().rev().copied().collect::<Vec<_>>();
        assert_eq!(offset_ring(&rev, -0.1).unwrap()[3], [0.1, 0.1]);
        assert!(offset_ring(&v, -30.).is_none());
        let mut part = stock_part(1, 100., 60.);
        let mut stock = part.clone();
        let fixed = json!({"sheet_sizing":"Fixed"});
        assert!(fit_stock(&fixed, std::slice::from_ref(&stock), (110., 70.), 5., false).is_ok());
        stock.entities = vec![DxfEntity {
            kind: "LWPOLYLINE".into(),
            layer: "OUTLINE".into(),
            pairs: std::iter::once((70, "1".into()))
                .chain(
                    v.iter()
                        .flat_map(|q| [(10, q[0].to_string()), (20, q[1].to_string())]),
                )
                .collect(),
        }];
        offset_paths(&mut stock, 0.2).unwrap();
        assert!(fit_stock(&fixed, &[stock], (110., 70.), 5., false).is_err());
        part.entities.push(circle_entity([40., 10.], 0.2));
        assert!(offset_paths(&mut part, 0.2).is_err());
    }

    #[test]
    fn stock_live_feedback_tracks_size_rotation_and_mode() {
        let mut p = json!({"sheet_sizing":"Fixed","sheet_width_mm":80,"sheet_height_mm":80,"sheet_margin_mm":5,"rotation_x_deg":90,"rotation_z_deg":0});
        let check = |p: &Value| stock_hint(p, [0.; 3], [100., 80., 60.]).unwrap();
        let hint = check(&p);
        assert!(hint.contains("100 × 60") && hint.contains("70 × 70") && hint.contains("110 × 70"));
        p["sheet_width_mm"] = json!(70);
        p["sheet_height_mm"] = json!(110);
        assert!(check(&p).contains("within"));
        p["material_rotation"] = json!(false);
        assert!(check(&p).contains("locked"));
        p["material_rotation"] = json!(true);
        p["stock_rotation"] = json!(false);
        assert!(check(&p).contains("locked"));
        p["sheet_margin_mm"] = json!(35);
        assert!(check(&p).contains("no usable"));
        p["sheet_sizing"] = json!("Automatic");
        assert!(stock_hint(&p, [0.; 3], [100., 80., 60.]).is_none());
    }

    #[test]
    fn stock_live_feedback_checks_second_set_and_presets() {
        let p = json!({"sheet_sizing":"Fixed","sheet_preset":"400 × 400 mm","set2_enabled":true,"set2_rotation_x_deg":90});
        assert!(
            stock_hint(&p, [0.; 3], [40., 30., 500.])
                .unwrap()
                .contains("Set B")
        );
        assert!(
            stock_hint(&p, [0.; 3], [40., 30., 300.])
                .unwrap()
                .contains("within")
        );
    }

    #[test]
    fn stock_fit_checks_both_axes_and_margins() {
        let part = stock_part(1, 100., 60.);
        let parts = std::slice::from_ref(&part);
        let fixed = json!({"sheet_sizing":"Fixed","acknowledge_warnings":true});
        assert!(fit_stock(&fixed, parts, (80., 80.), 5., true).is_err());
        assert!(fit_stock(&fixed, parts, (70., 110.), 5., false).is_err());
        assert_eq!(
            fit_stock(&fixed, parts, (70., 110.), 5., true).unwrap(),
            (70., 110.)
        );
        assert!(fit_stock(&fixed, parts, (70., 109.99), 5., true).is_err());
        assert_eq!(
            fit_stock(&json!({}), parts, (80., 80.), 5., true).unwrap(),
            (110., 80.)
        );
        assert_eq!(
            fit_stock(&json!({}), parts, (70., 110.), 5., true).unwrap(),
            (70., 110.)
        );
        assert!(pack_parts(vec![part.clone()], 80., 80., 0., 1., true).is_err());
        assert!(pack_parts(vec![part], 60., 100., 5., 1., false).is_err());
    }

    #[test]
    fn stock_competing_extents_fit_every_placement() {
        let parts = vec![stock_part(1, 150., 20.), stock_part(2, 80., 120.)];
        for (rotation, expected) in [(false, (160., 130.)), (true, (160., 90.))] {
            let size = fit_stock(&json!({}), &parts, (80., 80.), 5., rotation).unwrap();
            assert_eq!(size, expected);
            let sheets =
                pack_parts(parts.clone(), size.0 - 10., size.1 - 10., 5., 1., rotation).unwrap();
            assert_eq!(parts_count(&sheets), 2);
            for p in sheets.iter().flat_map(|s| &s.placements) {
                let (w, h) = placement_size(&p.part, p.rotate);
                assert!(p.x >= 5. && p.y >= 5. && p.x + w <= size.0 - 5. && p.y + h <= size.1 - 5.);
                assert!(rotation || !p.rotate);
            }
        }
    }

    #[test]
    fn profiles_rotation_lock_survives_both_nesting_methods() {
        let parts = (1..=20)
            .map(|i| {
                let mut p = triangle(i, [[0., 0.], [100., 0.], [0., 80.]]);
                p.max_y = 80.;
                p
            })
            .collect();
        let mut sheets = pack_parts(parts, 390., 390., 5., 2., false).unwrap();
        assert!(sheets.iter().flat_map(|s| &s.placements).all(|p| !p.rotate));
        compact_sheets(&mut sheets, 390., 390., 5., 2., false);
        assert!(sheets.iter().flat_map(|s| &s.placements).all(|p| !p.rotate));
    }

    #[test]
    fn box_stock_reclaims_the_mixed_row_gaps() {
        let parts = (1..=20)
            .map(|i| {
                let mut part = triangle(i, [[0., 0.], [100., 0.], [0., 80.]]);
                part.max_y = 80.;
                part
            })
            .collect();
        let sheets = pack_parts(parts, 390., 390., 5., 1., true).unwrap();
        assert_eq!(sheets.len(), 2);
        assert_eq!(sheets[0].placements.len(), 16);
        assert_eq!(parts_count(&sheets), 20);
        for sheet in sheets {
            for (i, p) in sheet.placements.iter().enumerate() {
                let (w, h) = placement_size(&p.part, p.rotate);
                assert!(p.x >= 5. && p.y >= 5. && p.x + w <= 395. && p.y + h <= 395.);
                for q in &sheet.placements[..i] {
                    let (u, v) = placement_size(&q.part, q.rotate);
                    assert!(
                        p.x + w + 1. <= q.x
                            || q.x + u + 1. <= p.x
                            || p.y + h + 1. <= q.y
                            || q.y + v + 1. <= p.y
                    );
                }
            }
        }
    }

    #[test]
    fn sheet_clearance_accepts_exact_gap_and_rejects_overlap() {
        let part = triangle(1, [[0., 0.], [100., 0.], [0., 100.]]);
        let outline = nesting_outline(&part);
        let shape = |x| {
            placed_shape(
                &Placement {
                    part: part.clone(),
                    x,
                    y: 5.,
                    rotate: false,
                },
                &outline,
            )
        };
        let first = shape(5.);
        assert_eq!(shapes_clear(&first, &shape(106.), 1., &mut 100), Some(true));
        assert_eq!(
            shapes_clear(&first, &shape(105.99), 1., &mut 100),
            Some(false)
        );
        assert_eq!(
            shapes_clear(&first, &shape(104.), 0., &mut 100),
            Some(false)
        );
    }

    #[test]
    fn stepped_contours_save_stock_and_preserve_ids() {
        let shapes = [
            [
                [0., 0.],
                [360., 0.],
                [360., 140.],
                [179., 140.],
                [179., 220.],
                [0., 220.],
            ],
            [
                [0., 80.],
                [181., 80.],
                [181., 0.],
                [360., 0.],
                [360., 220.],
                [0., 220.],
            ],
        ];
        let parts = (0..4)
            .map(|i| {
                let mut part = triangle(i + 1, [[0., 0.]; 3]);
                part.max_x = 360.;
                part.max_y = 220.;
                let pairs = &mut part.entities[0].pairs;
                pairs.truncate(1);
                for [x, y] in shapes[i % 2] {
                    pairs.extend([(10, x.to_string()), (20, y.to_string())]);
                }
                part
            })
            .collect();
        let mut sheets = pack_parts(parts, 390., 390., 5., 1., true).unwrap();
        assert_eq!(sheets.len(), 4);
        assert_eq!(
            compact_sheets(&mut sheets, 390., 390., 5., 1., true),
            Some("no_clear_placement")
        );
        assert_eq!(sheets.len(), 2);
        let mut labels: Vec<_> = sheets
            .iter()
            .flat_map(|s| &s.placements)
            .map(|p| p.part.label.as_str())
            .collect();
        labels.sort_unstable();
        assert_eq!(labels, ["A-1", "A-2", "A-3", "A-4"]);
        for sheet in &sheets {
            let placed: Vec<_> = sheet
                .placements
                .iter()
                .map(|p| placed_shape(p, &nesting_outline(&p.part)))
                .collect();
            assert_eq!(
                shapes_clear(&placed[0], &placed[1], 1., &mut 1000),
                Some(true)
            );
            assert!(
                placed
                    .iter()
                    .all(|p| p.min.iter().all(|v| *v >= 5.) && p.max.iter().all(|v| *v <= 395.))
            );
        }
    }

    #[test]
    fn complementary_contours_share_a_sheet_only_with_clearance() {
        let parts = vec![
            triangle(1, [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]),
            triangle(2, [[100.0, 100.0], [100.0, 0.0], [0.0, 100.0]]),
        ];
        for (size, expected_sheets) in [(110.0, 1), (100.0, 2)] {
            let mut sheets = pack_parts(parts.clone(), size, size, 5.0, 1.0, true).unwrap();
            assert_eq!(sheets.len(), 2);
            let fallback = compact_sheets(&mut sheets, size, size, 5.0, 1.0, true);
            assert_eq!(fallback.is_some(), expected_sheets == 2);
            assert_eq!(sheets.len(), expected_sheets);
            assert_eq!(parts_count(&sheets), 2);
        }
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    fn rectangle(w: f64, h: f64) -> SliceProfile {
        let p = [[0., 0.], [w, 0.], [w, h], [0., h]];
        SliceProfile {
            segments: (0..4)
                .map(|i| BoundarySegment {
                    a: p[i],
                    b: p[(i + 1) % 4],
                })
                .collect(),
            min_x: 0.,
            min_y: 0.,
            max_x: w,
            max_y: h,
        }
    }

    #[test]
    fn part_ids_are_modest_proportional_and_do_not_grow_to_fill() {
        for (w, h, expected) in [
            (100., 40., 3.2),
            (40., 16., 1.28),
            (5., 13., 0.75),
            (200., 200., 5.),
        ] {
            let profile = rectangle(w, h);
            let (at, height) = interior_label("A-11", &profile).unwrap();
            assert!((height - expected).abs() < 1e-8);
            assert!(label_fits("A-11", at, height, &profile));
        }
    }

    #[test]
    fn long_island_ids_fit_small_parts_and_tiny_parts_use_reserved_fallback() {
        let profile = rectangle(5., 13.);
        let (at, height) = interior_label("A-20.2", &profile).unwrap();
        assert_eq!(height, MIN_LABEL_HEIGHT);
        assert!(label_fits("A-20.2", at, height, &profile));
        assert!(interior_label("A-20.2", &rectangle(0.5, 10.)).is_none());
    }

    #[test]
    fn interior_search_finds_space_off_center_in_a_concave_part() {
        let vertices = [
            [0.0, 0.0],
            [30.0, 0.0],
            [30.0, 40.0],
            [70.0, 40.0],
            [70.0, 0.0],
            [100.0, 0.0],
            [100.0, 60.0],
            [0.0, 60.0],
        ];
        let profile = SliceProfile {
            segments: (0..vertices.len())
                .map(|i| BoundarySegment {
                    a: vertices[i],
                    b: vertices[(i + 1) % vertices.len()],
                })
                .collect(),
            min_x: 0.0,
            min_y: 0.0,
            max_x: 100.0,
            max_y: 60.0,
        };
        assert!(!label_fits(
            "A-1.1",
            [50.0, 30.0],
            MIN_LABEL_HEIGHT,
            &profile
        ));
        let (center, height) = interior_label("A-1.1", &profile).unwrap();
        assert!(label_fits("A-1.1", center, height, &profile));
    }

    #[test]
    fn label_search_avoids_circular_holes() {
        let mut outline = circle_entity([0.0, 0.0], 80.0);
        outline.layer = "OUTLINE".into();
        let part = DxfPart {
            slice: 1,
            label: "A-12".into(),
            entities: vec![outline, circle_entity([0.0, 0.0], 10.0)],
            min_x: -40.0,
            min_y: -40.0,
            max_x: 40.0,
            max_y: 40.0,
        };
        let profile = profile_segments(&part).unwrap();
        assert!(!label_fits(
            &part.label,
            [0.0, 0.0],
            MIN_LABEL_HEIGHT,
            &profile
        ));
        let (center, height) = interior_label(&part.label, &profile).unwrap();
        assert!(label_fits(&part.label, center, height, &profile));
    }
}

#[cfg(test)]
mod split_tests;
