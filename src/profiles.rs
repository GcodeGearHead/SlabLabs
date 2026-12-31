use super::*;
use craft::plugin::user_storage;
use std::collections::BTreeMap;
type ResultOf<T> = Result<T, PluginError>;
const KEY: &str = "profiles-v4";
fn version(kind: &str) -> u64 {
    if kind == "preset" { 4 } else { 3 }
}
const SPLIT: [(&str, &str); 10] = [
    ("enabled", "split_parts"),
    ("direction", "split_direction"),
    ("jointPreference", "split_joint"),
    ("maxPieces", "split_max_pieces"),
    ("alignmentArrows", "split_alignment_arrows"),
    ("fingerWidthMm", "split_finger_width_mm"),
    ("fingerDepthMm", "split_finger_depth_mm"),
    ("puzzleHeadMm", "split_puzzle_head_mm"),
    ("puzzleNeckMm", "split_puzzle_neck_mm"),
    ("puzzleReachMm", "split_puzzle_reach_mm"),
];
fn split_snapshot(p: &Value) -> Value {
    let mut snapshot = json!({"protectedFeatures":"All"});
    let fields = schema();
    for (name, key) in SPLIT {
        let val = p.get(key).unwrap_or(&fields[key]["default"]);
        if !key.ends_with("_mm") || val.as_f64() != Some(0.) {
            snapshot[name] = val.clone()
        } else {
            snapshot[name] = Value::Null
        }
    }
    snapshot
}
fn unpack_split(data: &Value, patch: &mut Value) -> ResultOf<()> {
    if data.as_object().map(|o| o.len()) != Some(SPLIT.len() + 1)
        || data["protectedFeatures"] != "All"
    {
        return Err(bad("Incomplete or unexpected split settings."));
    }
    for (name, key) in SPLIT {
        let v = data
            .get(name)
            .ok_or_else(|| bad("Missing split setting."))?;
        patch[key] = if key.ends_with("_mm") {
            if v.is_null() {
                json!(0.)
            } else if v.as_f64().is_some_and(|x| x > 0. && x.is_finite()) {
                v.clone()
            } else {
                return Err(bad("Use positive split dimensions or null."));
            }
        } else {
            v.clone()
        };
    }
    let t = material_thickness(patch)?;
    let dim = |key: &str, factor: f64| data[key].as_f64().unwrap_or(t * factor);
    let head = dim("puzzleHeadMm", 3.);
    let neck = dim("puzzleNeckMm", 2.);
    if neck >= head
        || dim("puzzleReachMm", 4.) <= head / 2. + t / 2. + head.max(neck + t) / 2.
        || dim("fingerWidthMm", 2.) < 1.5 * t
    {
        return Err(bad(
            "Incompatible joint dimensions. Check neck, head, reach and finger width.",
        ));
    }
    Ok(())
}

const MATERIAL: &[(&str, &str)] = &[
    ("materialType", "material_type"),
    ("thicknessMm", "material_thickness_mm"),
    ("compensationMode", "compensation_mode"),
    ("kerfMm", "kerf_mm"),
    ("fitAllowanceMm", "fit_tolerance_mm"),
    ("minimumWallMm", "minimum_wall_mm"),
    ("minimumFeatureMm", "minimum_feature_mm"),
    ("minimumPieceMm", "minimum_piece_mm"),
    ("minimumClearanceMm", "minimum_clearance_mm"),
    ("grainDirection", "grain_direction"),
    ("allowRotation", "material_rotation"),
    ("notes", "material_notes"),
];
const STOCK: &[(&str, &str)] = &[
    ("widthMm", "sheet_width_mm"),
    ("heightMm", "sheet_height_mm"),
    ("marginMm", "sheet_margin_mm"),
    ("clearanceMm", "part_spacing_mm"),
    ("allowRotation", "stock_rotation"),
];
const SETS: &[&str] = &[
    "distribution",
    "slice_count",
    "spacing_mm",
    "omit_slices_a",
    "rotation_x_deg",
    "rotation_y_deg",
    "rotation_z_deg",
    "set2_enabled",
    "set2_distribution",
    "set2_slice_count",
    "set2_spacing_mm",
    "omit_slices_b",
    "set2_rotation_x_deg",
    "set2_rotation_y_deg",
    "set2_rotation_z_deg",
    "size_mode",
    "size_longest_mm",
    "size_x_mm",
    "size_y_mm",
    "size_z_mm",
    "hollow_model",
    "shell_thickness_mm",
    "repair_limit_mm",
];
const JOINT: &[&str] = &["connect_slices", "rod_diameter_mm", "validate_insertion"];
const SET_A: &[&str] = &[
    "distribution",
    "slice_count",
    "spacing_mm",
    "omit_slices_a",
    "rotation_x_deg",
    "rotation_y_deg",
    "rotation_z_deg",
    "spacing_auto_reference_mm",
];
const SET_B: &[&str] = &[
    "set2_distribution",
    "set2_slice_count",
    "set2_spacing_mm",
    "omit_slices_b",
    "set2_rotation_x_deg",
    "set2_rotation_y_deg",
    "set2_rotation_z_deg",
    "set2_spacing_auto_reference_mm",
];
const DOWELS: &[&str] = &["connect_slices", "rod_diameter_mm"];
const MODEL: &[&str] = &[
    "size_mode",
    "size_longest_mm",
    "size_x_mm",
    "size_y_mm",
    "size_z_mm",
    "hollow_model",
    "shell_thickness_mm",
    "repair_limit_mm",
];

pub(super) fn inactive_slice_field(key: &str, params: &Value) -> bool {
    if matches!(key, "cnc_bit_diameter_mm" | "cnc_dogbones") {
        return !cnc_active(params);
    }
    if matches!(key, "kerf_mm" | "compensation_mode") && cnc_active(params) {
        return true;
    }
    let standard = !radial::active(params) && !curved::active(params);
    if radial::FIELDS.contains(&key) {
        return !radial::active(params);
    }
    if curved::FIELDS.contains(&key) || key == "curved_spine" {
        return !curved::active(params);
    }
    if key == "slice_mode" {
        return standard;
    }
    !standard
        && (SET_A.contains(&key)
            || SET_B.contains(&key)
            || DOWELS.contains(&key)
            || key == "set2_enabled")
}

pub(super) fn slice_mode_dialog(values: &mut Value, patches: &mut serde_json::Map<String, Value>) {
    let radial = radial::active(values);
    let curved = curved::active(values);
    let standard = !radial && !curved;
    let interlocked = values["set2_enabled"] == true;
    let preset = !text(values, "fabrication_preset").is_empty();
    let mut state =
        serde_json::from_str::<Value>(text(values, "slice_mode_state")).unwrap_or(json!({}));
    if !state.is_object() {
        state = json!({});
    }
    let mode = if interlocked {
        "Interlocked"
    } else {
        "Stacked"
    };
    let mut set = |key: &str, value: &Value| {
        values[key] = value.clone();
        patches.entry(key).or_insert(json!({}))["value"] = value.clone();
    };
    if standard && !preset {
        if state.get("standard").is_some_and(|last| last != mode) {
            if let Some(saved) = state.get(mode) {
                for &key in SET_A {
                    if let Some(value) = saved.get(key) {
                        set(key, value);
                    }
                }
            } else if interlocked {
                set("slice_count", &json!(5));
                set("set2_slice_count", &json!(5));
            } else {
                set("slice_count", &json!(20));
            }
        } else if interlocked
            && state.get("standard").is_none()
            && state.get("Interlocked").is_none()
        {
            for key in ["slice_count", "set2_slice_count"] {
                if values.get(key).is_none_or(|value| value == 20) {
                    patches.entry(key).or_insert(json!({}))["value"] = json!(5);
                    values[key] = json!(5);
                }
            }
        }
    }
    if values["reset_slice_mode"] == true {
        if !preset {
            let fields = schema();
            let groups: &[&[&str]] = if radial {
                &[radial::FIELDS]
            } else if curved {
                &[curved::FIELDS]
            } else if interlocked {
                &[SET_A, SET_B]
            } else {
                &[SET_A, DOWELS]
            };
            for key in groups.iter().flat_map(|fields| fields.iter().copied()) {
                values[key] = fields[key]["default"].clone();
                patches.entry(key).or_insert(json!({}))["value"] = values[key].clone();
            }
            if standard && interlocked {
                values["slice_count"] = json!(5);
                patches.entry("slice_count").or_insert(json!({}))["value"] = json!(5);
            }
        }
        patches.entry("reset_slice_mode").or_insert(json!({}))["value"] = json!(false);
    }
    patches.entry("reset_slice_mode").or_insert(json!({}))["enabled"] = json!(!preset);
    if standard {
        state["standard"] = json!(mode);
        state[mode] = json!(
            SET_A
                .iter()
                .filter_map(|&key| values.get(key).map(|v| (key, v)))
                .collect::<BTreeMap<_, _>>()
        );
    }
    patches.insert(
        "slice_mode_state".into(),
        json!({"visible":false,"value":state.to_string()}),
    );
    for &key in radial::FIELDS {
        patches.entry(key).or_insert(json!({}))["visible"] = json!(
            radial
                && (key != "radial_horizontal_count" || values["radial_center_support"] != false)
        );
    }
    for key in curved::FIELDS.iter().copied().chain(["curved_spine"]) {
        patches.entry(key).or_insert(json!({}))["visible"] =
            json!(curved && (key != "curved_support_count" || values["curved_support"] != false));
    }
    for &key in SET_A {
        patches.entry(key).or_insert(json!({}))["visible"] = json!(standard);
    }
    let dowels = standard && !interlocked && values["connect_slices"] == true;
    patches.entry("set2_enabled").or_insert(json!({}))["visible"] = json!(standard && !dowels);
    patches.entry("connect_slices").or_insert(json!({}))["visible"] =
        json!(standard && !interlocked);
    if !standard {
        for key in [
            "inspect_joint",
            "find_assembly_order",
            "assembly_interlock_status",
        ] {
            patches.entry(key).or_insert(json!({}))["visible"] = json!(false);
        }
    }
}
fn bad(reason: &str) -> PluginError {
    invalid("profile_name", reason)
}
fn text<'a>(p: &'a Value, k: &str) -> &'a str {
    p[k].as_str().unwrap_or("").trim()
}
fn name_ok(s: &str) -> ResultOf<()> {
    if s.trim().is_empty()
        || s != s.trim()
        || s.len() > 96
        || s.chars().any(|c| c.is_control() || "/\\:".contains(c))
    {
        return Err(bad(
            "Use a short, non-empty record name without path separators.",
        ));
    }
    Ok(())
}
fn schema() -> Value {
    serde_json::from_str::<Value>(include_str!("../plugin.json")).unwrap()["runtime"]["entries"][0]
        ["input_schema"]["properties"]
        .take()
}
fn defaults(fields: &Value) -> Value {
    Value::Object(
        fields
            .as_object()
            .unwrap()
            .iter()
            .filter_map(|(k, f)| f.get("default").map(|v| (k.clone(), v.clone())))
            .collect(),
    )
}
fn snapshot(kind: &str, p: &Value) -> ResultOf<Value> {
    let mut data = json!({});
    match kind {
        "material" | "stock" => {
            let pairs = if kind == "material" { MATERIAL } else { STOCK };
            for &(key, field) in pairs {
                data[key] = p[field].clone();
            }
            if kind == "material" {
                data["preferredJoint"] = json!("Automatic");
                if text(&data, "materialType").is_empty() {
                    data["materialType"] = json!("Unspecified");
                }
                data["schemaVersion"] = json!(3);
                data["thicknessMm"] = json!(material_thickness(p)?);
            } else {
                let (w, h) = stock_sheet_size(p)?;
                data["sizing"] = p.get("sheet_sizing").cloned().unwrap_or(json!("Automatic"));
                data["widthMm"] = json!(w);
                data["heightMm"] = json!(h);
            }
        }
        "preset" => {
            let group = |keys: &[&str]| {
                Value::Object(keys.iter().map(|&k| (k.into(), p[k].clone())).collect())
            };
            data = json!({"materialSnapshot":snapshot("material",p)?,"stockSnapshot":snapshot("stock",p)?,
 "mode":if p["set2_enabled"]==true{"interlocked"}else{"stacked"},"sliceSets":group(SETS),"joint":group(JOINT),"nesting":p["nesting_method"],"split":split_snapshot(p)});
            if radial::active(p) {
                data["mode"] = json!("radial");
                data["sliceSets"] = group(MODEL);
                data.as_object_mut().unwrap().remove("joint");
                data["radial"] = group(radial::FIELDS);
            } else if curved::active(p) {
                data["mode"] = json!("curved");
                data["sliceSets"] = group(MODEL);
                data.as_object_mut().unwrap().remove("joint");
                data["curved"] = group(curved::FIELDS);
            }
        }
        _ => return Err(bad("Unknown record type.")),
    }
    Ok(data)
}
fn unpack(kind: &str, d: &Value, patch: &mut Value) -> ResultOf<()> {
    match kind {
        "material" | "stock" => {
            let material = kind == "material";
            let pairs = if material { MATERIAL } else { STOCK };
            if d.as_object().map(|o| o.len()) != Some(pairs.len() + 1 + usize::from(material)) {
                return Err(bad("Missing or unexpected profile fields."));
            }
            for &(key, field) in pairs {
                patch[field] = d
                    .get(key)
                    .ok_or_else(|| bad("Missing profile field."))?
                    .clone();
            }
            if material {
                if d["schemaVersion"] != 3
                    || text(d, "materialType").is_empty()
                    || text(d, "preferredJoint").is_empty()
                {
                    return Err(bad("Check material type and profile schema."));
                }
                patch["material_profile"] = json!("Custom");
            } else {
                patch["sheet_sizing"] = d["sizing"].clone();
                patch["sheet_preset"] = json!("Custom");
            }
        }
        "preset" => {
            if d.as_object().map(|o| o.len()) != Some(7) {
                return Err(bad("Unsupported preset or splitting mode."));
            }
            unpack("material", &d["materialSnapshot"], patch)?;
            unpack("stock", &d["stockSnapshot"], patch)?;
            unpack_split(&d["split"], patch)?;
            let radial_mode = d["mode"] == "radial";
            let curved_mode = d["mode"] == "curved";
            let groups = if radial_mode {
                [("sliceSets", MODEL), ("radial", radial::FIELDS)]
            } else if curved_mode {
                [("sliceSets", MODEL), ("curved", curved::FIELDS)]
            } else {
                [("sliceSets", SETS), ("joint", JOINT)]
            };
            for (key, keys) in groups {
                if !d[key]
                    .as_object()
                    .is_some_and(|group| group.keys().all(|field| keys.contains(&field.as_str())))
                {
                    return Err(bad("Incomplete or unexpected preset fields."));
                }
                for &field in keys {
                    patch[field] = match (key, field, d[key].get(field)) {
                        (_, _, Some(value)) => value.clone(),
                        ("radial", "radial_center_support", None) => json!(true),
                        ("radial", "radial_horizontal_count", None) => json!(1),
                        ("curved", "curved_support", None) => json!(true),
                        ("curved", "curved_support_count", None) => json!(1),
                        _ => return Err(bad("Incomplete or unexpected preset fields.")),
                    };
                }
            }
            if !radial_mode
                && !curved_mode
                && d["mode"]
                    != if patch["set2_enabled"] == true {
                        "interlocked"
                    } else {
                        "stacked"
                    }
            {
                return Err(bad("Preset mode and slice sets disagree."));
            }
            patch["slice_mode"] = json!(if radial_mode {
                "Radial"
            } else if curved_mode {
                "Curved"
            } else {
                "Stacked / Interlocked"
            });
            patch["nesting_method"] = d["nesting"].clone();
        }
        _ => return Err(bad("Unknown profile type.")),
    }
    Ok(())
}
fn validate(kind: &str, d: &Value) -> ResultOf<Value> {
    let mut patch = json!({});
    unpack(kind, d, &mut patch)?;
    let fields = schema();
    for (key, v) in patch.as_object().unwrap() {
        let f = &fields[key];
        let ok = match f["type"].as_str() {
            Some("number" | "integer") => v.as_f64().is_some_and(|x| {
                precise_mm(x)
                    && x >= f["minimum"].as_f64().unwrap_or(f64::NEG_INFINITY)
                    && x <= f["maximum"].as_f64().unwrap_or(f64::INFINITY)
                    && (f["type"] != "integer" || v.as_u64().is_some_and(|n| n <= u32::MAX as u64))
            }),
            Some("string") => {
                v.as_str()
                    .is_some_and(|s| s.len() <= 2048 && !s.chars().any(char::is_control))
                    && f["enum"].as_array().is_none_or(|a| a.contains(v))
            }
            Some("boolean") => v.is_boolean(),
            _ => false,
        };
        if !ok {
            return Err(invalid(
                key,
                "Invalid profile value. Check type, range and units.",
            ));
        }
    }
    if kind != "stock" {
        let width = compensated_width(
            material_thickness(&patch)?,
            patch["fit_tolerance_mm"].as_f64().unwrap(),
            path_kerf(&patch)?,
        );
        if width <= 0. {
            return Err(bad("Fit and kerf leave no material slot width."));
        }
    }
    if kind != "material" {
        let (w, h) = stock_sheet_size(&patch)?;
        if 2. * patch["sheet_margin_mm"].as_f64().unwrap() >= w.min(h) {
            return Err(bad("Margins leave no usable stock."));
        }
    }
    if kind == "preset" {
        if radial::active(&patch) {
            radial::Config::new(&patch, material_thickness(&patch)?)?;
        } else if curved::active(&patch) {
            curved::Config::new(&patch)?;
        }
        if patch["connect_slices"] == true
            && patch["set2_enabled"] != true
            && compensated_width(
                patch["rod_diameter_mm"].as_f64().unwrap(),
                patch["fit_tolerance_mm"].as_f64().unwrap(),
                path_kerf(&patch)?,
            ) <= 0.
        {
            return Err(bad("Fit and kerf leave no dowel hole."));
        }
        for key in ["omit_slices_a", "omit_slices_b"] {
            let s = text(&patch, key);
            if !s.is_empty()
                && (!s.chars().all(|c| c.is_ascii_digit() || ", -".contains(c))
                    || s.split(',').any(|v| {
                        let a: Vec<_> = v
                            .trim()
                            .split('-')
                            .map(|x| x.trim().parse::<u32>().unwrap_or(0))
                            .collect();
                        a.len() > 2 || a.contains(&0) || a[0] > a[a.len() - 1]
                    }))
            {
                return Err(invalid(key, "Invalid slice omission range."));
            }
        }
    }
    Ok(patch)
}
fn decode(bytes: &[u8], kind: &str) -> ResultOf<Value> {
    if bytes.len() > 65536 {
        return Err(bad("Profile exceeds 64 KiB."));
    }
    let v: Value =
        serde_json::from_slice(bytes).map_err(|_| bad("Expected UTF-8 profile JSON."))?;
    if v.as_object().map(|o| o.len()) != Some(4) || v["kind"] != kind {
        return Err(bad("Unexpected envelope fields or record type."));
    }
    name_ok(v["name"].as_str().unwrap_or_default())?;
    if v["version"] != version(kind) {
        return Err(bad("Unsupported profile version."));
    }
    validate(kind, &v["payload"])?;
    Ok(v)
}

fn library() -> ResultOf<Value> {
    let current = user_storage::get(KEY)?;
    let previous = current.is_none();
    let Some(raw) = (if previous {
        user_storage::get("profiles-v3")?
    } else {
        current
    }) else {
        return Ok(json!({"next":1,"records":[]}));
    };
    let mut v: Value = serde_json::from_str(&raw)
        .map_err(|_| bad("Cannot read saved profiles. Storage left unchanged."))?;
    if !v["records"].is_array() || !v["next"].is_u64() {
        return Err(bad("Invalid saved library. Storage left unchanged."));
    }
    if previous {
        v["records"]
            .as_array_mut()
            .unwrap()
            .retain(|r| r["kind"] != "preset");
    }
    for record in v["records"].as_array().unwrap() {
        if record["version"] != version(text(record, "kind")) {
            return Err(bad("Unsupported library version."));
        }
        validate(text(record, "kind"), &record["payload"])?;
    }
    Ok(v)
}
fn index(db: &Value, kind: &str, name: &str) -> Option<usize> {
    db["records"]
        .as_array()?
        .iter()
        .position(|v| v["kind"] == kind && text(v, "name").to_lowercase() == name.to_lowercase())
}
fn selected<'a>(db: &'a Value, p: &Value) -> ResultOf<&'a Value> {
    let i = index(db, text(p, "profile_kind"), text(p, "profile_name"))
        .ok_or_else(|| bad("Choose a saved record from the dropdown."))?;
    Ok(&db["records"][i])
}
fn store(db: &mut Value, p: &Value, kind: &str, name: &str, data: Value) -> ResultOf<Value> {
    name_ok(name)?;
    validate(kind, &data)?;
    let mut name = name;
    let mut target = index(db, kind, name);
    if target.is_some() {
        match text(p, "profile_collision") {
            "Replace" if p["profile_confirm"] == true && p["profile_action"] != "Duplicate" => {}
            "Rename" => {
                name = text(p, "profile_new_name");
                name_ok(name)?;
                target = index(db, kind, name);
                if target.is_some() {
                    return Err(bad("New name already exists."));
                }
            }
            _ => {
                return Err(bad(
                    "Name already exists. To slice without saving, choose None (slice normally). To save edits, confirm Replace or choose Rename.",
                ));
            }
        }
    }
    if target.is_none()
        && db["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == kind)
            .count()
            >= 250
    {
        return Err(bad(
            "The selector is full. Export and remove an unused record of this type.",
        ));
    }
    let id = if let Some(i) = target {
        db["records"][i]["id"].clone()
    } else {
        let next = db["next"].as_u64().unwrap();
        db["next"] = json!(
            next.checked_add(1)
                .ok_or_else(|| bad("Library ID limit reached."))?
        );
        json!(next)
    };
    let record = json!({"id":id,"version":version(kind),"name":name,"kind":kind,"payload":data});
    if let Some(i) = target {
        db["records"][i] = record.clone()
    } else {
        db["records"].as_array_mut().unwrap().push(record.clone());
    }
    Ok(record)
}
fn filename<'a>(p: &'a Value, kind: &str) -> ResultOf<&'a str> {
    let file = text(p, "profile_file");
    let suffix = format!(".slablabs-{kind}.json");
    if !file.ends_with(&suffix)
        || file.len() <= suffix.len()
        || file.len() > 160
        || file.starts_with('.')
        || file.contains("..")
        || !file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c))
    {
        return Err(invalid(
            "profile_file",
            format!("Use a filename such as Sample{suffix} without directories."),
        ));
    }
    Ok(file)
}
const SELECTORS: [(&str, &str); 3] = [
    ("fabrication_preset", "preset"),
    ("material_profile", "material"),
    ("sheet_preset", "stock"),
];
fn saved_id(item: &Value) -> String {
    format!("saved:{}", item["id"])
}
fn choices(db: &Value, kind: &str, management: bool) -> Vec<Value> {
    let mut options = if management {
        vec![json!({"const":"","title":"Select a saved record"})]
    } else {
        match kind {
            "material" => std::iter::once(json!({"const":"Custom","title":"Custom material"}))
                .chain(
                    ["3 mm", "6 mm", "9 mm", "12 mm", "18 mm"]
                        .map(|v| json!({"const":v,"title":format!("{v} (thickness only)")})),
                )
                .collect(),
            "stock" => std::iter::once(json!({"const":"Custom","title":"Custom stock"}))
                .chain(
                    [
                        "400 × 400 mm",
                        "600 × 400 mm",
                        "600 × 600 mm",
                        "1220 × 2440 mm",
                    ]
                    .map(|v| json!({"const":v,"title":format!("{v} (size only)")})),
                )
                .collect(),
            _ => vec![json!({"const":"","title":"None (individual settings)"})],
        }
    };
    for item in db["records"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["kind"] == kind)
    {
        let d = &item["payload"];
        let name = text(item, "name");
        let label = match kind {
            "material" => format!(
                "{name} ({} mm)",
                d["thicknessMm"].as_f64().unwrap_or_default()
            ),
            "stock" => format!(
                "{name} ({} × {} mm)",
                d["widthMm"].as_f64().unwrap_or_default(),
                d["heightMm"].as_f64().unwrap_or_default()
            ),
            _ => name.to_string(),
        };
        options.push(json!({"const":saved_id(item),"title":label}));
    }
    options
}
fn by_id<'a>(db: &'a Value, kind: &str, id: &str) -> ResultOf<&'a Value> {
    db["records"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["kind"] == kind && saved_id(r) == id)
        .ok_or_else(|| bad("Saved selection no longer exists. Choose another record."))
}
fn selected_settings(db: &Value, p: &Value, check: bool) -> ResultOf<Value> {
    let mut settings = json!({});
    let preset = !text(p, "fabrication_preset").is_empty();
    for (key, kind) in SELECTORS {
        if preset != (kind == "preset") {
            continue;
        }
        let id = text(p, key);
        if !id.starts_with("saved:") && !preset {
            continue;
        }
        let record = by_id(db, kind, id)?;
        if check {
            settings.as_object_mut().unwrap().extend(
                validate(kind, &record["payload"])?
                    .as_object()
                    .unwrap()
                    .clone(),
            );
        } else {
            unpack(kind, &record["payload"], &mut settings)?;
        }
        settings[format!("active_{kind}").as_str()] = record["name"].clone();
    }
    Ok(settings)
}
fn selected_hint(data: &Value) -> String {
    let mut details = Vec::new();
    if let Some(t) = data["material_thickness_mm"].as_f64() {
        let category = match text(data, "material_type") {
            "" | "Unspecified" => "Category not set",
            v => v,
        };
        let wall = match data["minimum_wall_mm"].as_f64() {
            Some(x) if x > 0. => format!("{x} mm"),
            _ => "not set".into(),
        };
        details.push(format!(
            "{} · {t} mm thick · Minimum wall {wall}",
            category.chars().take(80).collect::<String>()
        ));
    }
    if let (Some(w), Some(h)) = (
        data["sheet_width_mm"].as_f64(),
        data["sheet_height_mm"].as_f64(),
    ) {
        details.push(format!(
            "Stock {w} × {h} mm ({})",
            text(data, "sheet_sizing")
        ));
    }
    details.join(". ")
}
fn library_fields(
    db: &Value,
    values: &mut Value,
    patches: &mut serde_json::Map<String, Value>,
) -> ResultOf<()> {
    let preset = !text(values, "fabrication_preset").is_empty();
    for (key, kind) in SELECTORS {
        patches.insert(
            key.into(),
            json!({"choices":choices(db,kind,false),"visible":!preset||kind=="preset"}),
        );
    }
    let settings = selected_settings(db, values, false)?;
    if preset || settings.get("active_material").is_some() {
        let field = if preset {
            "fabrication_preset"
        } else {
            "material_profile"
        };
        patches.get_mut(field).unwrap()["hint"] = json!(format!(
            "{}. Choose {} to edit.",
            selected_hint(&settings),
            if preset { "None" } else { "Custom material" }
        ));
    } else {
        patches.get_mut("material_profile").unwrap()["hint"] = json!(
            "Choose a saved material or enter custom values. A thickness alone does not set a minimum wall."
        );
    }
    if settings.get("active_stock").is_some() {
        patches.get_mut("sheet_preset").unwrap()["hint"] =
            json!("Saved stock selected. Choose Custom stock to edit.");
    }
    for (field, v) in settings.as_object().unwrap() {
        values[field] = v.clone();
        if field.starts_with("active_")
            || matches!(field.as_str(), "material_profile" | "sheet_preset")
        {
            continue;
        }
        let show = match field.as_str() {
            "kerf_mm" | "compensation_mode" => !cnc_active(values),
            "minimum_wall_mm" | "minimum_piece_mm" | "minimum_feature_mm" => {
                v.as_f64().unwrap_or_default() > 0.
            }
            "material_type" => v != "Unspecified" && v != "",
            _ => true,
        };
        patches.insert(
            field.clone(),
            json!({"value":v,"enabled":false,"visible":show}),
        );
    }
    Ok(())
}
pub(super) fn cnc_active(values: &Value) -> bool {
    match values["manufacturing_method"].as_str() {
        Some("CNC") => true,
        Some("Laser-Cut") => false,
        _ => values["laser_cut"] == false,
    }
}

fn manufacturing_fields(values: &Value, patches: &mut serde_json::Map<String, Value>) {
    let cnc = cnc_active(values);
    patches.insert("laser_cut".into(), json!({"visible":false}));
    if !matches!(
        values["manufacturing_method"].as_str(),
        Some("Laser-Cut" | "CNC")
    ) {
        patches.insert(
            "manufacturing_method".into(),
            json!({"value":if cnc {"CNC"} else {"Laser-Cut"}}),
        );
    }
    for key in ["cnc_bit_diameter_mm", "cnc_dogbones"] {
        patches.insert(key.into(), json!({"visible":cnc}));
    }
    for key in ["kerf_mm", "compensation_mode"] {
        patches.insert(key.into(), json!({"visible":!cnc}));
    }
    if cnc && values["cnc_bit_diameter_mm"].as_f64().unwrap_or(0.) <= 0. {
        patches.entry("cnc_bit_diameter_mm").or_insert(json!({}))["hint"] =
            json!("Enter your CNC bit diameter to preview or run.");
    }
    patches.insert(
        "export_individual".into(),
        json!({"visible":false,"value":false}),
    );
}

pub(super) fn dialog(values: &mut Value, patches: &mut serde_json::Map<String, Value>) -> bool {
    manufacturing_fields(values, patches);
    let action = text(values, "profile_action").to_string();
    let saving = matches!(action.as_str(), "Save" | "Save and slice");
    let target = matches!(
        action.as_str(),
        "Rename" | "Duplicate" | "Delete" | "Export" | "Apply" | "Load for editing"
    );
    let transfer = matches!(action.as_str(), "Import" | "Export");
    let write = saving || action == "Import";
    let kind = text(values, "profile_kind").to_string();
    let hint = match action.as_str() {
        "Save and slice" => {
            "Save one named profile and make slices. Undo removes slices but retains the profile."
        }
        "Save" => "Save one profile in SolidCraft without slicing. Export writes a separate file.",
        "Rename" => "Only the library name changes. Category, dimensions and limits stay the same.",
        "Delete" => {
            "Confirm to delete the selected record. Existing preset snapshots are retained."
        }
        "Import" => "Read one profile from the imports folder.",
        "Export" => "Write a copy of the selected record to the exports folder.",
        "Duplicate" => "Copy the record under a new name.",
        _ => "Run slices with the selections under Manufacturing. Saving is optional.",
    };
    let mut menu = json!({"hint":hint});
    if !matches!(
        action.as_str(),
        "Apply" | "Load for editing" | "Cancel" | "List"
    ) {
        menu["choices"] = json!([
            "Use current settings",
            "Save and slice",
            "Rename",
            "Save",
            "Duplicate",
            "Delete",
            "Import",
            "Export"
        ]);
    }
    patches.insert("profile_action".into(), menu);
    for (field, visible) in [
        ("profile_kind", write || target),
        ("profile_target", target),
        ("profile_name", saving),
        (
            "profile_new_name",
            matches!(action.as_str(), "Rename" | "Duplicate")
                || write && values["profile_collision"] == "Rename",
        ),
        ("profile_collision", write),
        (
            "profile_confirm",
            action == "Delete" || write && values["profile_collision"] == "Replace",
        ),
        ("profile_file", transfer),
        ("spacing_auto_reference_mm", false),
        ("set2_spacing_auto_reference_mm", false),
    ] {
        patches.insert(field.into(), json!({"visible":visible}));
    }
    if transfer {
        patches.get_mut("profile_file").unwrap()["hint"] = json!(format!(
            "Use Sample.slablabs-{kind}.json in the approved {} folder.",
            if action == "Import" {
                "imports"
            } else {
                "exports"
            }
        ));
    }
    let db = library().unwrap_or_else(|_| {
        patches.insert(
            "profile_action".into(),
            json!({"hint":"Storage unavailable. Use custom settings for this session."}),
        );
        json!({"records":[]})
    });
    if target {
        patches.get_mut("profile_target").unwrap()["choices"] = json!(choices(&db, &kind, true));
    }
    if library_fields(&db, values, patches).is_err() {
        patches.get_mut("profile_action").unwrap()["hint"] =
            json!("Choose an available saved profile or reset to custom settings.");
    }
    !matches!(
        action.as_str(),
        "" | "Use current settings" | "Save and slice" | "Apply"
    )
}
pub(super) fn execute(input: &Value) -> ResultOf<String> {
    if input["output_action"] == "Cancel"
        && matches!(
            text(input, "profile_action"),
            "" | "Use current settings" | "Save and slice" | "Apply"
        )
    {
        return Ok(json!({"cancelled":true,"files":[]}).to_string());
    }
    let mut resolved = input.clone();
    let action = text(input, "profile_action");
    let target = text(input, "profile_target");
    if matches!(
        action,
        "Rename" | "Duplicate" | "Delete" | "Export" | "Apply" | "Load for editing"
    ) && !target.is_empty()
    {
        resolved["profile_name"] =
            by_id(&library()?, text(input, "profile_kind"), target)?["name"].clone();
    }
    if matches!(
        action,
        "" | "Use current settings" | "Save" | "Save and slice"
    ) && SELECTORS
        .iter()
        .any(|(key, _)| text(input, key).starts_with("saved:"))
    {
        let patch = selected_settings(&library()?, input, true)?;
        resolved
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
    }
    let p = &resolved;
    let action = text(p, "profile_action");
    if matches!(action, "" | "Use current settings") {
        return run_stack(p);
    }
    let kind = text(p, "profile_kind");
    if action == "Cancel" {
        return Ok(json!({"cancelled":true}).to_string());
    }
    if action != "Apply" && preview_mode(&run_json("plugin.preview", json!({}))?)? {
        if action == "Save and slice" {
            return run_stack(p);
        }
        return Ok(json!({"preview":true,"action":action}).to_string());
    }
    let mut db = library()
        .map_err(|_| bad("Cannot access profile storage. Use custom settings for this session."))?;
    let name = text(p, "profile_name");
    let result = match action {
        "Apply" | "Load for editing" => {
            let patch = validate(kind, &selected(&db, p)?["payload"])?;
            if action == "Load for editing" {
                return Ok(json!({"settings":patch}).to_string());
            }
            let mut effective = p.clone();
            effective
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            return run_stack(&effective);
        }
        "List" => {
            for item in db["records"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["kind"] == kind)
            {
                craft::plugin::log::log(
                    craft::plugin::log::Level::Info,
                    &format!("{}: {}", kind, text(item, "name")),
                );
            }
            return Ok(db.to_string());
        }
        "Rename" => {
            let new = text(p, "profile_new_name");
            name_ok(new)?;
            let i =
                index(&db, kind, name).ok_or_else(|| bad("Choose an existing saved record."))?;
            if index(&db, kind, new).is_some_and(|other| other != i) {
                return Err(bad("That name is already in use."));
            }
            db["records"][i]["name"] = json!(new);
            db["records"][i].clone()
        }
        "Delete" => {
            if p["profile_confirm"] != true {
                return Err(bad("Confirm deletion first."));
            }
            let i = index(&db, kind, name).ok_or_else(|| bad("No matching saved record."))?;
            db["records"].as_array_mut().unwrap().remove(i);
            json!({"deleted":name})
        }
        "Duplicate" => {
            let data = selected(&db, p)?["payload"].clone();
            store(&mut db, p, kind, text(p, "profile_new_name"), data)?
        }
        "Save" | "Save and slice" => {
            let mut settings = defaults(&schema());
            settings
                .as_object_mut()
                .unwrap()
                .extend(p.as_object().unwrap().clone());
            let data = snapshot(kind, &settings)?;
            if action == "Save and slice"
                && text(p, "profile_collision") != "Rename"
                && selected(&db, p).is_ok_and(|v| v["payload"] == data)
            {
                craft::plugin::log::log(
                    craft::plugin::log::Level::Info,
                    "Profile already saved. Slicing with current settings.",
                );
                return run_stack(p);
            }
            store(&mut db, p, kind, name, data)?
        }
        "Import" => {
            let bytes = files::read_file("imports", filename(p, kind)?)?;
            let v = decode(&bytes, kind)?;
            store(&mut db, p, kind, text(&v, "name"), v["payload"].clone())?
        }
        "Export" => {
            let mut record = selected(&db, p)?.clone();
            record.as_object_mut().unwrap().remove("id");
            let path = filename(p, kind)?;
            let bytes = record.to_string();
            decode(bytes.as_bytes(), kind)?;
            files::write_file("exports", path, bytes.as_bytes())?;
            return Ok(json!({"file":path,"record":record}).to_string());
        }
        _ => return Err(bad("Unknown profile action.")),
    };
    let raw = db.to_string();
    if raw.len() > 65000 {
        return Err(bad(
            "Profile storage full. Export and remove unused records.",
        ));
    }
    user_storage::set(KEY, &raw)?;
    if action == "Save and slice" {
        return run_stack(p);
    }
    if action == "Save" {
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            "Profile saved without slicing. Select it under Manufacturing to generate geometry.",
        );
    }
    let msg = format!(
        "{action} complete: {}",
        result["name"].as_str().unwrap_or(name)
    );
    craft::plugin::log::log(craft::plugin::log::Level::Info, &msg);
    Ok(result.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curved_preset_round_trip_preserves_settings_without_document_references() {
        let mut p = defaults(&schema());
        p["slice_mode"] = json!("Curved");
        p["curved_count"] = json!(3);
        p["curved_reference"] = json!("World Y");
        p["curved_roll_deg"] = json!(12);
        p["curved_spine"] = json!([{"type":"external_sketch_curve","sketch":4,"id":"spine"}]);
        let payload = snapshot("preset", &p).unwrap();
        let record = json!({"kind":"preset","name":"Curved fixture","version":4,"payload":payload});
        let decoded = decode(&serde_json::to_vec(&record).unwrap(), "preset").unwrap();
        let patch = validate("preset", &decoded["payload"]).unwrap();
        for key in [
            "slice_mode",
            "curved_count",
            "curved_reference",
            "curved_roll_deg",
        ] {
            assert_eq!(patch[key], p[key]);
        }
        assert!(patch.get("curved_spine").is_none());
        assert!(patch.get("radial_count").is_none());
    }

    #[test]
    fn radial_preset_leaves_the_standard_mode_settings_in_place() {
        let mut p = defaults(&schema());
        p["slice_mode"] = json!("Radial");
        p["radial_axis_x_mm"] = json!(10);
        p["radial_exclusions"] = json!("8");
        p["set2_enabled"] = json!(true);
        p["slice_count"] = json!(7);
        let data = snapshot("preset", &p).unwrap();
        let values = validate("preset", &data).unwrap();
        assert_eq!(values["slice_mode"], "Radial");
        assert_eq!(values["radial_axis_x_mm"], 10);
        assert_eq!(values["radial_center_support"], true);
        assert_eq!(values["radial_horizontal_count"], 1);
        assert!(values.get("slice_count").is_none());
        assert!(values.get("set2_enabled").is_none());
        let mut legacy = data.clone();
        legacy["radial"]
            .as_object_mut()
            .unwrap()
            .remove("radial_center_support");
        legacy["radial"]
            .as_object_mut()
            .unwrap()
            .remove("radial_horizontal_count");
        assert_eq!(
            validate("preset", &legacy).unwrap()["radial_center_support"],
            true
        );
        assert_eq!(
            validate("preset", &legacy).unwrap()["radial_horizontal_count"],
            1
        );
        let mut invalid = data;
        invalid["radial"]["radial_exclusions"] = json!("9");
        assert!(validate("preset", &invalid).is_err());
    }

    #[test]
    fn radial_active_reset_preserves_shared_and_standard_values() {
        let mut p = defaults(&schema());
        p["slice_count"] = json!(7);
        p["material_thickness_mm"] = json!(4);
        p["sheet_sizing"] = json!("Fixed");
        p["sheet_width_mm"] = json!(180);
        p["slice_mode"] = json!("Radial");
        p["radial_count"] = json!(12);
        p["reset_slice_mode"] = json!(true);
        let mut patches = serde_json::Map::new();
        slice_mode_dialog(&mut p, &mut patches);
        assert_eq!(p["radial_count"], 8);
        assert_eq!(p["slice_count"], 7);
        assert_eq!(p["material_thickness_mm"], 4);
        assert_eq!(p["sheet_width_mm"], 180);
        assert_eq!(patches["slice_count"]["visible"], false);
        p["slice_mode"] = json!("Stacked / Interlocked");
        p["reset_slice_mode"] = json!(false);
        slice_mode_dialog(&mut p, &mut patches);
        p["slice_mode_state"] = patches["slice_mode_state"]["value"].clone();
        p["set2_enabled"] = json!(true);
        slice_mode_dialog(&mut p, &mut patches);
        p["slice_count"] = json!(19);
        slice_mode_dialog(&mut p, &mut patches);
        p["slice_mode_state"] = patches["slice_mode_state"]["value"].clone();
        p["set2_enabled"] = json!(false);
        slice_mode_dialog(&mut p, &mut patches);
        assert_eq!(p["slice_count"], 7);
        assert_eq!(patches["slice_count"]["visible"], true);
    }
    #[test]
    fn v4_restart_and_transfer() {
        let mut p = defaults(&schema());
        p["split_parts"] = json!(true);
        p["split_joint"] = json!("Finger");
        p["split_max_pieces"] = json!(6);
        p["split_finger_depth_mm"] = json!(7.);
        p["split_alignment_arrows"] = json!(true);
        p["split_override"] = json!("Butt");
        p["acknowledge_warnings"] = json!(true);
        let mut db = json!({"records":[],"next":1});
        for kind in ["stock", "material", "preset"] {
            let payload = snapshot(kind, &p).unwrap();
            store(&mut db, &p, kind, "Test", payload).unwrap();
        }
        let restored: Value = serde_json::from_str(&db.to_string()).unwrap();
        let mut transfer = restored["records"][2].clone();
        transfer.as_object_mut().unwrap().remove("id");
        assert_eq!(transfer["version"], 4);
        let record = decode(transfer.to_string().as_bytes(), "preset").unwrap();
        let loaded = validate("preset", &record["payload"]).unwrap();
        assert_eq!(loaded["split_finger_depth_mm"], 7.);
        assert_eq!(loaded["split_max_pieces"], 6);
        assert_eq!(loaded["split_alignment_arrows"], true);
        assert!(
            loaded.get("split_override").is_none() && loaded.get("acknowledge_warnings").is_none()
        );
        for (key, bad) in [
            ("maxPieces", json!(11)),
            ("maxPieces", json!(3.5)),
            ("protectedFeatures", json!("Some")),
            ("fingerDepthMm", json!(0)),
            ("puzzleNeckMm", json!(12)),
            ("approval", json!(true)),
        ] {
            let mut item = transfer.clone();
            item["payload"]["split"][key] = bad;
            assert!(decode(item.to_string().as_bytes(), "preset").is_err());
        }
        transfer["version"] = json!(3);
        assert!(decode(transfer.to_string().as_bytes(), "preset").is_err());
    }
    #[test]
    fn stock_sizing_round_trips_and_is_required() {
        let mut p = defaults(&schema());
        p["sheet_sizing"] = json!("Fixed");
        p["sheet_width_mm"] = json!(80);
        for kind in ["stock", "preset"] {
            let mut data = snapshot(kind, &p).unwrap();
            let patch = validate(kind, &data).unwrap();
            assert_eq!(patch["sheet_sizing"], "Fixed");
            assert_eq!(patch["sheet_width_mm"], 80.);
            let stock = if kind == "stock" {
                &mut data
            } else {
                &mut data["stockSnapshot"]
            };
            stock.as_object_mut().unwrap().remove("sizing");
            assert!(validate(kind, &data).is_err());
        }
    }

    #[test]
    fn profiles_round_trip_and_isolate() {
        let mut p = defaults(&schema());
        p["body"] = json!("private");
        p["fit_tolerance_mm"] = json!(-0.15);
        p["compensation_mode"] = json!("External");
        p["material_profile"] = json!("6 mm");
        p["sheet_preset"] = json!("600 × 400 mm");
        p["acknowledge_warnings"] = json!(true);
        for kind in ["material", "stock", "preset"] {
            let payload = snapshot(kind, &p).unwrap();
            let v = json!({"name":"Example","kind":kind,"version":version(kind),"payload":payload});
            let decoded = decode(v.to_string().as_bytes(), kind).unwrap();
            let patch = validate(kind, &decoded["payload"]).unwrap();
            assert!(patch.get("body").is_none() && patch.get("acknowledge_warnings").is_none());
            if kind != "stock" {
                assert_eq!(patch["material_thickness_mm"], 6.);
                assert_eq!(patch["compensation_mode"], "External");
                assert_eq!(patch["fit_tolerance_mm"], -0.15)
            } else {
                assert!(patch.get("kerf_mm").is_none())
            }
            if kind != "material" {
                assert_eq!(patch["sheet_width_mm"], 600.)
            } else {
                assert!(patch.get("sheet_width_mm").is_none())
            }
            let mut bad = v.clone();
            bad["payload"]["body"] = json!("injected");
            assert!(decode(bad.to_string().as_bytes(), kind).is_err());
        }
    }
    #[test]
    fn profiles_select_material_and_stock_independently() {
        let mut p = defaults(&schema());
        p["material_type"] = json!("Birch");
        p["material_thickness_mm"] = json!(6);
        p["sheet_width_mm"] = json!(600);
        let mut db = json!({"next":1,"records":[]});
        for kind in ["material", "stock", "preset"] {
            store(&mut db, &p, kind, "Six", snapshot(kind, &p).unwrap()).unwrap();
        }
        let mut form = json!({"material_profile":"saved:1","sheet_preset":"saved:2"});
        let mut patches = serde_json::Map::new();
        library_fields(&db, &mut form, &mut patches).unwrap();
        assert_eq!(form["material_type"], "Birch");
        assert_eq!(form["sheet_width_mm"], 600.);
        assert_eq!(patches["minimum_wall_mm"]["visible"], false);
        assert!(
            patches["material_profile"]["hint"]
                .as_str()
                .unwrap()
                .contains("wall not set")
        );
        assert!(patches["material_profile"].get("value").is_none());
        let stock = selected_settings(&db, &json!({"sheet_preset":"saved:2"}), true).unwrap();
        assert!(stock.get("material_type").is_none());
        let preset =
            selected_settings(&db, &json!({"fabrication_preset":"saved:3"}), true).unwrap();
        assert_eq!(preset["material_type"], "Birch");
        assert_eq!(preset["sheet_width_mm"], 600.);
        assert!(selected_settings(&db, &json!({"sheet_preset":"saved:1"}), true).is_err());
    }

    #[test]
    fn slice_join_controls_are_exclusive_and_visible_only_in_standard_mode() {
        for (mut values, expected) in [
            (json!({}), [true, true]),
            (json!({"connect_slices":true}), [false, true]),
            (json!({"set2_enabled":true}), [true, false]),
            (
                json!({"slice_mode":"Radial","connect_slices":true}),
                [false, false],
            ),
            (
                json!({"slice_mode":"Curved","set2_enabled":true}),
                [false, false],
            ),
        ] {
            let mut patches = serde_json::Map::new();
            slice_mode_dialog(&mut values, &mut patches);
            assert_eq!(patches["set2_enabled"]["visible"], expected[0]);
            assert_eq!(patches["connect_slices"]["visible"], expected[1]);
        }
    }

    #[test]
    fn interlocked_count_defaults_and_restores_mode_settings() {
        let run = |values: &mut Value| {
            let mut patches = serde_json::Map::new();
            slice_mode_dialog(values, &mut patches);
            values["slice_mode_state"] = patches["slice_mode_state"]["value"].clone();
        };
        let mut values = json!({"slice_count":20,"set2_slice_count":5});
        run(&mut values);
        assert_eq!(values["slice_count"], 20);
        values["set2_enabled"] = json!(true);
        run(&mut values);
        assert_eq!(values["slice_count"], 5);
        assert_eq!(values["set2_slice_count"], 5);
        values["slice_count"] = json!(7);
        run(&mut values);
        values["set2_enabled"] = json!(false);
        run(&mut values);
        assert_eq!(values["slice_count"], 20);
        values["set2_enabled"] = json!(true);
        run(&mut values);
        assert_eq!(values["slice_count"], 7);
    }

    #[test]
    fn manufacturing_controls_and_sections() {
        let fields = schema();
        assert_eq!(
            fields["manufacturing_method"]["enum"],
            json!(["Laser-Cut", "CNC"])
        );
        assert_eq!(fields["slice_mode"]["x-solidcraft-section"], "The Slabs");
        assert_eq!(fields["slice_mode"]["default"], "Stacked / Interlocked");
        assert_eq!(
            fields["repair_limit_mm"]["x-solidcraft-section-open"],
            false
        );
        for values in [json!({}), json!({"laser_cut":true})] {
            let mut patches = serde_json::Map::new();
            manufacturing_fields(&values, &mut patches);
            assert_eq!(patches["manufacturing_method"]["value"], "Laser-Cut");
            assert_eq!(patches["laser_cut"]["visible"], false);
            assert_eq!(patches["cnc_bit_diameter_mm"]["visible"], false);
            assert_eq!(patches["cnc_dogbones"]["visible"], false);
            assert_eq!(
                patches["export_individual"],
                json!({"visible":false,"value":false})
            );
            for field in ["export_zip", "export_combined"] {
                assert!(patches.get(field).is_none());
            }
        }
        let cnc = json!({"manufacturing_method":"CNC","laser_cut":true});
        let mut patches = serde_json::Map::new();
        manufacturing_fields(&cnc, &mut patches);
        assert_eq!(patches["cnc_bit_diameter_mm"]["visible"], true);
        assert_eq!(patches["cnc_dogbones"]["visible"], true);
        assert_eq!(patches["kerf_mm"]["visible"], false);
        assert_eq!(patches["compensation_mode"]["visible"], false);
        assert!(patches.get("export_combined").is_none());
        assert!(cnc_active(&json!({"laser_cut":false})));
        assert!(!cnc_active(
            &json!({"manufacturing_method":"Laser-Cut","laser_cut":false})
        ));
    }

    #[test]
    fn material_profiles_do_not_select_a_joint() {
        let fields = schema();
        for key in ["preferred_joint", "custom_joint", "regeneration"] {
            assert!(fields.get(key).is_none());
        }
        let mut d = snapshot("material", &defaults(&fields)).unwrap();
        assert_eq!(d["preferredJoint"], "Automatic");
        for old in ["Finger", "Custom seam"] {
            d["preferredJoint"] = json!(old);
            let patch = validate("material", &d).unwrap();
            assert!(patch.get("preferred_joint").is_none() && patch.get("split_joint").is_none());
        }
    }

    #[test]
    fn profiles_require_current_versions_and_explicit_mode() {
        for kind in ["material", "stock", "preset"] {
            let payload = snapshot(kind, &defaults(&schema())).unwrap();
            let mut doc =
                json!({"name":"Example","version":version(kind),"kind":kind,"payload":payload});
            assert!(decode(doc.to_string().as_bytes(), kind).is_ok());
            for version in [1, 2, if kind == "preset" { 3 } else { 4 }] {
                doc["version"] = json!(version);
                assert!(decode(doc.to_string().as_bytes(), kind).is_err());
            }
        }
        let mut d = snapshot("material", &defaults(&schema())).unwrap();
        d["compensationMode"] = json!("Legacy");
        assert!(validate("material", &d).is_err());
    }

    #[test]
    fn profiles_rollback_and_collision() {
        let p = defaults(&schema());
        let stock = snapshot("stock", &p).unwrap();
        let mut db = json!({"next":1,"records":[]});
        store(&mut db, &p, "stock", "oak", stock.clone()).unwrap();
        let before = db.clone();
        assert!(store(&mut db, &p, "stock", "OAK", stock.clone()).is_err());
        let mut broken = stock.clone();
        broken["marginMm"] = json!(200.);
        assert!(store(&mut db, &p, "stock", "bad", broken).is_err());
        assert_eq!(before, db);
        store(
            &mut db,
            &json!({"profile_collision":"Rename","profile_new_name":"Pine"}),
            "stock",
            "oak",
            stock.clone(),
        )
        .unwrap();
        assert_eq!(db["records"].as_array().unwrap().len(), 2);
        assert!(filename(&json!({"profile_file":"../x.slablabs-stock.json"}), "stock").is_err());
    }
}
