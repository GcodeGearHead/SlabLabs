use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) type Connection = (String, String, [f64; 3], [[f64; 2]; 2]);

pub(super) fn folded_steps(
    panels: &[Value],
    folds: &[Value],
    joins: &[Value],
    sheets: &[PackSheet],
) -> Result<Vec<Value>, PluginError> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for panel in panels {
        groups
            .entry(
                panel["net"]
                    .as_str()
                    .ok_or_else(|| invalid("assembly_step", "Missing panel net."))?
                    .into(),
            )
            .or_default()
            .push(
                panel["id"]
                    .as_str()
                    .ok_or_else(|| invalid("assembly_step", "Missing panel ID."))?
                    .into(),
            );
    }
    let mut steps = Vec::new();
    let mut visible = BTreeSet::new();
    let location = |net: &str| {
        sheets
            .iter()
            .enumerate()
            .find_map(|(i, s)| {
                s.placements
                    .iter()
                    .find(|p| p.part.label == net)
                    .map(|p| json!({"sheet":i+1,"turn_clockwise_deg":if p.rotate{90}else{0}}))
            })
            .unwrap_or(Value::Null)
    };
    for (net, mut ids) in groups {
        ids.sort();
        let root = ids
            .first()
            .ok_or_else(|| invalid("assembly_step", "Empty net."))?;
        visible.insert(root.clone());
        steps.push(json!({"step":steps.len()+1,"kind":"prepare","part":root,"net":net,"location":location(&net),"description":format!("Prepare {net}; start with panel {root}. The finished face labels face outwards."),"status":"unverified_motion","visible_panels":visible}));
        let mut pending: Vec<_> = folds.iter().filter(|f| f["net"] == net).collect();
        while !pending.is_empty() {
            let mut next = None;
            for (i, fold) in pending.iter().enumerate() {
                let a = fold["faces"][0].as_str().unwrap_or("");
                let b = fold["faces"][1].as_str().unwrap_or("");
                if visible.contains(a) != visible.contains(b) {
                    next = Some((
                        i,
                        if visible.contains(a) {
                            b.to_string()
                        } else {
                            a.to_string()
                        },
                    ));
                    break;
                }
            }
            let (i, child) = next
                .ok_or_else(|| invalid("assembly_step", "Fold tree is disconnected or cyclic."))?;
            let fold = pending.remove(i);
            visible.insert(child.clone());
            let edge = fold["id"].as_str().unwrap_or("");
            let kind = fold["kind"].as_str().unwrap_or("");
            let angle = fold["angle_deg"].as_f64().unwrap_or(0.);
            steps.push(json!({"step":steps.len()+1,"kind":"fold","part":child,"edge":edge,"faces":fold["faces"],"net":net,"location":location(&net),"fold_type":kind,"angle_deg":angle,"description":format!("Fold {child} along {edge}: {kind}, {angle:.3} degrees from flat. Check access before fixing the fold."),"status":"unverified_motion","visible_panels":visible}));
        }
        if ids.iter().any(|id| !visible.contains(id)) {
            return Err(invalid(
                "assembly_step",
                "A panel is missing from the fold sequence.",
            ));
        }
    }
    for join in joins {
        let edge = join["id"].as_str().unwrap_or("");
        let a = join["faces"][0].as_str().unwrap_or("");
        let b = join["faces"][1].as_str().unwrap_or("");
        let tab = join["tab_face"]
            .as_str()
            .map(|f| format!("Fold the tab on {f} behind its mate."))
            .unwrap_or("No tab: use your chosen external joining method.".into());
        steps.push(json!({"step":steps.len()+1,"kind":"join","part":format!("{a} + {b}"),"edge":edge,"faces":join["faces"],"nets":join["nets"],"tab_face":join["tab_face"],"description":format!("Join matching edge {edge}: {a} to {b}. {tab} Check glue access before closing the shell."),"status":"unverified_motion","visible_panels":visible}));
    }
    Ok(steps)
}

pub(super) fn folded_guide(steps: &[Value], svg: &[u8], warning: &str) -> String {
    let mut html = String::from(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>SlabLabs folded panel assembly</title><style>body{font:16px sans-serif;max-width:1000px;margin:2em auto;padding:1em}li{margin:1em 0;break-inside:avoid}.notice{border:2px solid #aa6700;padding:1em}svg{max-width:100%;height:auto}@media print{input{appearance:none;border:1px solid;width:1em;height:1em}}</style><h1>Folded panel assembly</h1>",
    );
    write!(html,"<p class=\"notice\">{}</p><p>Red outlines are through-cuts. Green dashed lines are mountain folds; blue dash-dot lines are valley folds; purple dotted lines are tab folds. Edge IDs identify both joining edges. Fold angles are measured from flat. The static desktop steps show the same panel order; they do not certify a collision-free folding path.</p>",escape(warning)).unwrap();
    html.push_str(&String::from_utf8_lossy(svg));
    html.push_str("<h2>Fold and join checklist</h2><ol>");
    for step in steps {
        let n = step["step"].as_u64().unwrap_or(0);
        let text = step["description"].as_str().unwrap_or("");
        write!(
            html,
            "<li data-step=\"{n}\"><label><input type=\"checkbox\"> {}</label>",
            escape(text)
        )
        .unwrap();
        if let Some(sheet) = step["location"]["sheet"].as_u64() {
            write!(
                html,
                " <small>Sheet {sheet:03}; turn {}° clockwise.</small>",
                step["location"]["turn_clockwise_deg"]
            )
            .unwrap();
        }
        html.push_str("</li>");
    }
    html.push_str("</ol><p>Physical fold/glue trial pending. Check stock thickness, fold access and final closure on scrap.</p></html>");
    html
}

#[derive(Clone)]
pub(super) struct Part<'a> {
    pub label: String,
    pub island: &'a SliceIsland,
    set: usize,
    plane: f64,
    roots: BTreeMap<String, [f64; 2]>,
    path: Option<String>,
    mates: BTreeMap<String, [f64; 3]>,
    radial: Option<RadialStep>,
    curved: Option<curved::Station>,
}

#[derive(Clone, Copy)]
struct RadialStep {
    rib: usize,
    angle: f64,
    family: interlock::Family,
}

pub(super) fn plan<'a>(
    sets: [&'a [SliceBody]; 2],
    connections: &[Connection],
    interlocked: bool,
) -> Vec<Part<'a>> {
    plan_labeled(sets, connections, interlocked, ['A', 'B'])
}

fn plan_labeled<'a>(
    sets: [&'a [SliceBody]; 2],
    connections: &[Connection],
    interlocked: bool,
    labels: [char; 2],
) -> Vec<Part<'a>> {
    let mut parts = Vec::new();
    let mut bodies = BTreeMap::new();
    for (set, slices) in sets.into_iter().enumerate() {
        for slice in slices {
            for (i, island) in slice.islands.iter().enumerate() {
                for name in &island.names {
                    bodies
                        .entry(name)
                        .and_modify(|index| *index = None)
                        .or_insert(Some(parts.len()));
                }
                parts.push(Part {
                    label: slice_part_label(labels[set], slice, i),
                    island,
                    set,
                    plane: slice.plane_offset_mm,
                    roots: BTreeMap::new(),
                    path: None,
                    mates: BTreeMap::new(),
                    radial: None,
                    curved: None,
                });
            }
        }
    }
    if !interlocked {
        return parts;
    }
    for (a, b, dir, roots) in connections {
        if let (Some(&Some(i)), Some(&Some(j))) = (bodies.get(a), bodies.get(b)) {
            let labels = [parts[i].label.clone(), parts[j].label.clone()];
            parts[i].roots.insert(labels[1].clone(), roots[0]);
            parts[j].roots.insert(labels[0].clone(), roots[1]);
            parts[i].mates.insert(labels[1].clone(), *dir);
            parts[j].mates.insert(labels[0].clone(), dir.map(|v| -v));
        }
    }
    // Fixture the family with opposing openings so the moving parts can slide in one direction.
    if parts.iter().any(|p| p.set == 1 && mixed(p)) {
        parts.sort_by_key(|p| 1 - p.set);
    }
    parts
}

pub(super) fn radial_plan<'a>(
    ribs: &'a [SliceBody],
    center: &'a [SliceBody],
    connections: &[Connection],
    config: &radial::Config,
) -> Vec<Part<'a>> {
    let mut parts = plan_labeled(
        [ribs, center],
        connections,
        config.center_support,
        ['R', 'C'],
    );
    for (part, slice) in parts
        .iter_mut()
        .filter(|part| part.set == 0)
        .zip(ribs.iter().flat_map(|s| s.islands.iter().map(move |_| s)))
    {
        part.radial = Some(RadialStep {
            rib: slice.slice_number,
            angle: config.angle(slice.slice_number),
            family: config.family(slice.slice_number),
        });
    }
    parts.sort_by_key(|part| 1 - part.set);
    parts
}

pub(super) fn curved_plan<'a>(
    slices: &'a [SliceBody],
    plates: &'a [SliceBody],
    stations: &[curved::Station],
    connections: &[Connection],
) -> Vec<Part<'a>> {
    let mut parts = plan_labeled(
        [slices, plates],
        connections,
        !plates.is_empty(),
        ['S', 'C'],
    );
    let frames = slices
        .iter()
        .zip(stations)
        .flat_map(|(slice, station)| slice.islands.iter().map(move |_| station));
    for (part, station) in parts.iter_mut().filter(|part| part.set == 0).zip(frames) {
        part.curved = Some(*station);
    }
    parts.sort_by_key(|part| 1 - part.set);
    parts
}

struct Footprint {
    corners: [[f64; 3]; 4],
    axes: [[f64; 3]; 2],
    height: [f64; 2],
}

fn spline_footprint(
    part: &Part,
    support: interlock::Family,
    thickness: f64,
    travel: f64,
) -> Result<Footprint, PluginError> {
    let station = part.curved.unwrap();
    let out = station.support_approach.unwrap().map(|x| -x);
    let section = projected(part, station.family, out, support.normal, Some(LINEAR_MM))
        .ok_or_else(|| {
            invalid(
                "curved_spine",
                format!(
                    "{} has no closed profile for its insertion check.",
                    part.label
                ),
            )
        })?;
    let bounds = |i| {
        section
            .iter()
            .flat_map(|edge| [edge.a[i], edge.b[i]])
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                [lo.min(x), hi.max(x)]
            })
    };
    let [lo, hi] = bounds(0);
    let half = thickness / 2.;
    let corner =
        |along, across| std::array::from_fn(|i| out[i] * along + station.family.normal[i] * across);
    let a = part.plane - half;
    let b = part.plane + half;
    Ok(Footprint {
        corners: [
            corner(lo, a),
            corner(hi + travel, a),
            corner(hi + travel, b),
            corner(lo, b),
        ],
        axes: [out, station.family.normal],
        height: bounds(1),
    })
}

fn footprints_overlap(a: &Footprint, b: &Footprint) -> bool {
    let overlaps = |[lo, hi]: [f64; 2], [other_lo, other_hi]: [f64; 2]| {
        hi.min(other_hi) - lo.max(other_lo) > LINEAR_MM
    };
    overlaps(a.height, b.height)
        && a.axes.into_iter().chain(b.axes).all(|axis| {
            let extent = |footprint: &Footprint| {
                footprint
                    .corners
                    .iter()
                    .map(|&p| dot(p, axis))
                    .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                        [lo.min(x), hi.max(x)]
                    })
            };
            overlaps(extent(a), extent(b))
        })
}

pub(super) fn validate_spline_interlock(
    parts: &mut [Part],
    support: interlock::Family,
    size: [f64; 3],
    thickness: f64,
) -> Result<Value, PluginError> {
    let travel = dot(size, size).sqrt() + 2. * thickness + 1.;
    let half = thickness / 2. - PATH_EPS;
    let mut issues = Vec::new();
    for i in 0..parts.len() {
        let (earlier, rest) = parts.split_at_mut(i);
        let p = &mut rest[0];
        let Some(station) = p.curved else {
            p.path = Some(String::new());
            continue;
        };
        let out = station.support_approach.unwrap().map(|x| -x);
        let across = cross(support.normal, out);
        let moving_profile = projected(p, station.family, out, support.normal, Some(LINEAR_MM))
            .ok_or_else(|| {
                invalid(
                    "curved_spine",
                    format!("{} has no closed cut profile.", p.label),
                )
            })?;
        // The swept projections are conservative for other upright slices. Check perpendicular slot bands exactly.
        let moving = spline_footprint(p, support, thickness, travel)?;
        let mut obstacles = Vec::new();
        for earlier_part in earlier {
            let blocked = if earlier_part.curved.is_some() {
                footprints_overlap(
                    &moving,
                    &spline_footprint(earlier_part, support, thickness, 0.)?,
                )
            } else if let Some(fixed) =
                projected(earlier_part, support, out, across, Some(LINEAR_MM))
            {
                let [lo, _] = interlock::band_limits(&moving_profile, earlier_part.plane, half);
                let center = dot(station.family.normal, across) * p.plane;
                let [_, hi] = interlock::band_limits(&fixed, center, half);
                !p.mates.contains_key(&earlier_part.label)
                    || !lo.is_finite()
                    || !hi.is_finite()
                    || hi - lo > PATH_EPS
            } else {
                true
            };
            if blocked {
                obstacles.push(earlier_part.label.as_str());
            }
        }
        let issue = if obstacles.is_empty() {
            String::new()
        } else {
            format!(
                "Cannot verify the inward slide past {}. Use fewer slices or thinner stock.",
                obstacles.join(", ")
            )
        };
        if !issue.is_empty() {
            issues.push(json!({"step":i+1,"part":p.label,"obstacles":obstacles,"reason":issue}));
        }
        p.path = Some(issue);
    }
    Ok(json!({"steps":parts.len(),"clear":!parts.is_empty() && issues.is_empty(),"issues":issues}))
}

pub(super) fn validate_curved(
    parts: &mut [Part],
    sketches: &[String],
    size: [f64; 3],
    thickness: f64,
) -> Result<Value, PluginError> {
    let travel = dot(size, size).sqrt() + 2. * thickness + 1.;
    let mut earlier = BTreeMap::<String, String>::new();
    let mut issues = Vec::new();
    let mut step = 0;
    for (i, group) in parts
        .chunk_by_mut(|a, b| a.curved.unwrap().distance == b.curved.unwrap().distance)
        .enumerate()
    {
        let mut obstacles = BTreeSet::new();
        if !earlier.is_empty() {
            checkpoint(false)?;
            let sketch = sketches.get(i).ok_or_else(|| {
                invalid(
                    "curved_spine",
                    "Missing station sketch for insertion check.",
                )
            })?;
            let detail = run_json("sketch.inspect", json!({"sketch":sketch}))?;
            let regions = material_profile_indices(&detail)?;
            let name = regeneration::label(format!("Curved insertion test S-{}", i + 1));
            // A plate moving along its normal sweeps a prism with the same cut profile.
            let sweep = run_json(
                "solid.extrude",
                json!({"sketch":sketch,"profiles":regions,
                "direction":"positive","start_offset":-thickness/2.,"distance":travel,
                "operation":"new","name":name,"body_name":name,"exact_regions":true}),
            )?;
            let sweep_bodies = sweep["created_bodies"]
                .as_array()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| {
                    invalid(
                        "curved_spine",
                        "SolidCraft did not create an insertion test volume.",
                    )
                })?;
            let feature = sweep["feature"].as_u64().ok_or_else(|| {
                invalid(
                    "curved_spine",
                    "SolidCraft did not identify the temporary test feature.",
                )
            })?;
            let prior: Vec<_> = earlier.keys().collect();
            let result = run_json(
                "inspect.interference",
                json!({"bodies":sweep_bodies,"against":prior,"budget_s":4.,"limit":256}),
            );
            run_json(
                "selection.delete",
                json!({"items":[{"type":"feature","id":feature}]}),
            )?;
            let result = result?;
            if ["pairs_not_checked", "skipped_pairs"]
                .into_iter()
                .any(|key| result[key].as_u64().unwrap_or(0) > 0)
                || result["truncated"] == true
                || result["budget_exceeded"] == true
            {
                return Err(invalid(
                    "curved_count",
                    format!(
                        "S-{} insertion could not be fully checked. Reduce station count or simplify the sections.",
                        i + 1
                    ),
                ));
            }
            for hit in result["interferences"].as_array().into_iter().flatten() {
                if hit["volume_mm3"].as_f64().unwrap_or(0.) > 1e-4 {
                    for key in ["a", "b"] {
                        if let Some(label) = hit[key].as_str().and_then(|name| earlier.get(name)) {
                            obstacles.insert(label.clone());
                        }
                    }
                }
            }
        }
        let obstacles: Vec<_> = obstacles.into_iter().collect();
        let reason = if obstacles.is_empty() {
            String::new()
        } else {
            format!(
                "Inward path intersects {}. Reduce thickness or station count, or smooth the spine.",
                obstacles.join(", ")
            )
        };
        for part in group {
            step += 1;
            part.path = Some(reason.clone());
            if !reason.is_empty() {
                issues.push(
                    json!({"step":step,"part":part.label,"obstacles":obstacles,"reason":reason}),
                );
            }
            earlier.extend(
                part.island
                    .names
                    .iter()
                    .map(|name| (name.clone(), part.label.clone())),
            );
        }
    }
    Ok(json!({"steps":parts.len(),"clear":!parts.is_empty() && issues.is_empty(),"issues":issues}))
}

pub(super) fn validate_radial(
    parts: &mut [Part],
    config: &radial::Config,
    thickness: f64,
) -> Result<Value, PluginError> {
    let mut issues = Vec::new();
    let horizontal = parts
        .iter()
        .filter(|part| part.set == 1)
        .cloned()
        .collect::<Vec<_>>();
    let mut same_rib: Vec<(&str, Vec<BoundarySegment>)> = Vec::new();
    let mut rib = 0;
    let mut work = ORDER_WORK_LIMIT;
    for (i, part) in parts.iter_mut().enumerate() {
        let Some(step) = part.radial else {
            part.path = Some(String::new());
            continue;
        };
        if rib != step.rib {
            rib = step.rib;
            same_rib.clear();
        }
        let footprint = profile_segments(&part.island.profile)?;
        let minimum = dot(config.axis, step.family.axes.0) + config.clearance;
        let mut obstacles = Vec::new();
        let mut center_overlap = None;
        // Distinct ribs stay in disjoint angular sectors throughout their inward travel.
        // Islands on one ray share a plane and need an explicit swept-profile check.
        for (label, other) in &same_rib {
            work = work.checked_sub(footprint.segments.len().saturating_mul(other.len()))
                .ok_or_else(|| invalid("section", "Radial insertion check exceeded its work limit. Simplify the rib sections."))?;
            if coplanar_hit(&footprint.segments, other, -1.) {
                obstacles.push(*label);
            }
        }
        if !horizontal.is_empty() {
            let line = step.family.axes.0.map(|x| -x);
            let across = [
                cross(line, step.family.normal),
                cross(radial::CENTER.normal, line),
            ];
            let moving = projected(part, step.family, line, across[0], Some(LINEAR_MM));
            for plate in &horizontal {
                let fixed = projected(plate, radial::CENTER, line, across[1], Some(LINEAR_MM));
                let clear = match (moving.as_deref(), fixed) {
                    (Some(moving), Some(fixed)) => {
                        let half = thickness / 2. - PATH_EPS;
                        let moving = interlock::band_limits(moving, plate.plane, half);
                        let fixed = interlock::band_limits(&fixed, part.plane, half);
                        let overlap = moving[1] - fixed[0];
                        let collides = overlap.is_finite() && overlap > PATH_EPS;
                        if collides {
                            center_overlap = Some(
                                center_overlap.map_or(overlap, |prior: f64| prior.max(overlap)),
                            );
                        }
                        half > 0. && !collides
                    }
                    _ => false,
                };
                if !clear || !part.mates.contains_key(&plate.label) {
                    obstacles.push(&plate.label);
                }
            }
        }
        let issue = if footprint.min_x < minimum - LINEAR_MM {
            format!("{} crosses the required inner clearance.", part.label)
        } else if obstacles.is_empty() {
            String::new()
        } else {
            format!(
                "Inward path collides with {}. Move the axis or exclude the affected rib.",
                obstacles.join(", ")
            )
        };
        if !issue.is_empty() {
            issues.push(
                json!({"step":i+1,"part":part.label,"obstacles":obstacles,"reason":issue,
                "center_path_overlap_mm":center_overlap}),
            );
        }
        part.path = Some(issue);
        same_rib.push((&part.label, footprint.segments));
    }
    Ok(json!({"steps":parts.len(),"clear":!parts.is_empty() && issues.is_empty(),"issues":issues}))
}

fn mixed(part: &Part) -> bool {
    part.mates
        .values()
        .any(|dir| Some(dir) != part.mates.values().next())
}

fn vector([x, y, z]: [f64; 3]) -> String {
    format!("({x:+.3}, {y:+.3}, {z:+.3})")
}

impl Part<'_> {
    fn approach(&self, first_set: usize, families: [interlock::Family; 2]) -> Option<[f64; 3]> {
        if let Some(radial) = self.radial {
            Some(radial.family.axes.0.map(|v| if v == 0. { 0. } else { -v }))
        } else if let Some(station) = self.curved {
            Some(
                station
                    .support_approach
                    .unwrap_or_else(|| station.family.normal.map(|v| -v)),
            )
        } else if self.set == first_set {
            Some(families[self.set].normal.map(|v| -v))
        } else if mixed(self) {
            None
        } else {
            self.mates.values().next().copied()
        }
    }

    fn slot_map(&self) -> impl Iterator<Item = (usize, &str)> {
        self.mates
            .keys()
            .enumerate()
            .map(|(i, label)| (i + 1, label.as_str()))
    }
}

pub(super) fn step_map(
    parts: &[Part],
    sheets: &[PackSheet],
    families: [interlock::Family; 2],
) -> Vec<Value> {
    let stock: BTreeMap<_, _> = sheets
        .iter()
        .enumerate()
        .flat_map(|(i, sheet)| {
            sheet
                .placements
                .iter()
                .map(move |p| (p.part.label.as_str(), (i + 1, p.rotate)))
        })
        .collect();
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let placement = stock.get(p.label.as_str());
            let status = match p.path.as_deref() {
                None => "unchecked",
                Some("") => "clear",
                Some(_) => "review",
            };
            let mut step = json!({
                "step": i + 1, "part": p.label, "station_mm": p.radial.is_none().then_some(p.curved.map_or(p.plane, |station| station.distance)),
                "sheet": placement.map(|v| v.0),
                "turn_clockwise_deg": placement.map(|v| if v.1 { 90 } else { 0 }),
                "direction_xyz": p.approach(parts[0].set, families),
                "status": status, "warning": p.path.as_deref().filter(|s| !s.is_empty()),
                "slots": p.slot_map().map(|(number, mate)| json!({
                    "number":number, "mate":mate, "root_mm":p.roots.get(mate)
                })).collect::<Vec<_>>()
            });
            if let Some(radial) = p.radial {
                step["angle_deg"] = json!(radial.angle);
            }
            if let Some(station) = p.curved {
                step["position_mm"] = json!(station.origin);
            }
            step
        })
        .collect()
}

pub(super) fn expand_steps(
    parts: &[Part],
    sheets: &[PackSheet],
    families: [interlock::Family; 2],
    splits: &[Value],
    fit: f64,
) -> Vec<Value> {
    let base = step_map(parts, sheets, families);
    if splits.is_empty() {
        return base;
    }
    let mut expanded = Vec::new();
    for (p, mut parent) in parts.iter().zip(base) {
        let joins: Vec<_> = splits.iter().filter(|s| s["parent"] == p.label).collect();
        if !joins.is_empty() {
            let ids: Vec<_> = std::iter::once(&joins[0]["pieces"][0])
                .chain(joins.iter().map(|j| &j["pieces"][1]))
                .collect();
            for (i, &id) in ids.iter().enumerate() {
                let placement = sheets.iter().enumerate().find_map(|(n, s)| {
                    s.placements
                        .iter()
                        .find(|q| id == &q.part.label)
                        .map(|q| (n + 1, q.rotate))
                });
                let joint = joins[i.saturating_sub(1)];
                let face = joint["joint"] == "Puzzle";
                let family = p
                    .curved
                    .map(|station| station.family)
                    .or(p.radial.map(|step| step.family))
                    .unwrap_or(families[p.set]);
                let axis = if joint["axis"] == 0 {
                    family.axes.0
                } else {
                    family.axes.1
                };
                let dir = if face || i == 0 { family.normal } else { axis };
                let seams: Vec<_> = joins
                    .iter()
                    .filter(|j| j["pieces"][0] == *id || j["pieces"][1] == *id)
                    .map(|j| &j["id"])
                    .collect();
                // Each new strip meets only its predecessor. Fitted sockets share fixed
                // centres with the projection. A negative allowance overlaps the seated profiles.
                let interference = i > 0 && joint["joint"] != "Butt" && fit < 0.;
                let issue = if interference {
                    Some("Interference at the fitted seam. Check the fit allowance before seating.")
                } else {
                    None
                };
                expanded.push(json!({"step":expanded.len()+1,"part":id,"parent":p.label,"station_mm":p.plane,
                    "sheet":placement.map(|v|v.0),"turn_clockwise_deg":placement.map(|v|if v.1{90}else{0}),
                    "status":if p.path.is_none(){"unchecked"}else if issue.is_some(){"review"}else{"clear"},
                    "warning":issue,"slots":[],"seams":seams,"mate":i.checked_sub(1).map(|k|ids[k]),
                    "join":if i==0{Value::Null}else{joint["id"].clone()},"joint":joint["joint"],
                    "seat":if i==0{"set on bench"}else if face{"face normal"}else{"slide along seam normal"},
                    "direction_xyz":dir.map(|v|-v)}));
            }
            parent["children"] = json!(ids);
        }
        parent["step"] = json!(expanded.len() + 1);
        expanded.push(parent);
    }
    expanded
}

pub(super) fn replay_split_steps(
    parts: &[Part],
    families: [interlock::Family; 2],
    splits: &[Value],
    fit: f64,
) -> bool {
    if splits.is_empty() {
        return true;
    }
    let steps = expand_steps(parts, &[], families, splits, fit);
    if steps.iter().any(|step| step["status"] != "clear") {
        return false;
    }
    let positions: BTreeMap<_, _> = steps
        .iter()
        .enumerate()
        .filter_map(|(i, step)| Some((step["part"].as_str()?, i)))
        .collect();
    positions.len() == steps.len()
        && splits.iter().all(|seam| {
            let parent = seam["parent"].as_str().and_then(|id| positions.get(id));
            let first = seam["pieces"][0].as_str().and_then(|id| positions.get(id));
            let second = seam["pieces"][1].as_str().and_then(|id| positions.get(id));
            matches!((first, second, parent), (Some(a), Some(b), Some(p)) if a < b && b < p)
        })
}

pub(super) fn insertion_steps(result: &mut serde_json::Map<String, Value>, steps: &[Value]) {
    let mut issues = result["insertion"]["issues"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for issue in &mut issues {
        if let Some(step) = steps.iter().find(|s| s["part"] == issue["part"]) {
            issue["step"] = step["step"].clone()
        }
    }
    for s in steps
        .iter()
        .filter(|v| v["parent"].is_string() && v["status"] == "review")
    {
        issues.push(json!({"part":s["part"],"step":s["step"],"obstacles":[s["mate"]],"reason":s["warning"],"seam":s["join"]}));
    }
    issues.sort_by_key(|v| v["step"].as_u64());
    result.insert(
        "insertion".into(),
        json!({"steps":steps.len(),"clear":issues.is_empty(),"issues":issues}),
    );
    let revision = result["job_revision"].clone();
    if let Some(f) = result.get_mut("findings").and_then(Value::as_array_mut) {
        f.retain(|v| v["code"] != "issues");
        if !issues.is_empty() {
            f.push(json!({"revision":revision,"severity":"warning","code":"issues","affected":issues.iter().map(|v|&v["part"]).collect::<Vec<_>>(),"measurement":issues,"remedy":"Stop and review blocked steps before fabrication."}));
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(super) fn draw_arrows<'a>(svg: &mut String, pieces: impl IntoIterator<Item = &'a DxfPart>) {
    for piece in pieces {
        let lines = piece
            .entities
            .iter()
            .filter(|e| e.layer == "ENGRAVE_GUIDES" && e.kind == "LINE");
        let Ok(edges) = boundary_segments(lines) else {
            continue;
        };
        if edges.is_empty() {
            continue;
        }
        write!(svg,"<path class='alignment' stroke='#ce4a00' stroke-width='0.55' stroke-linecap='round' d='").unwrap();
        for edge in edges {
            write!(
                svg,
                "M{:.3} {:.3}L{:.3} {:.3}",
                edge.a[0], -edge.a[1], edge.b[0], -edge.b[1]
            )
            .unwrap();
        }
        write!(
            svg,
            "'><title>Alignment marks on {}</title></path>",
            escape(&piece.label)
        )
        .unwrap();
    }
}

fn diagram<'a>(
    part: &Part,
    profile: &SliceProfile,
    below: &[&SliceProfile],
    pieces: impl IntoIterator<Item = &'a DxfPart>,
) -> String {
    let mut bounds = [profile.min_x, profile.min_y, profile.max_x, profile.max_y];
    for p in below {
        bounds = [
            bounds[0].min(p.min_x),
            bounds[1].min(p.min_y),
            bounds[2].max(p.max_x),
            bounds[3].max(p.max_y),
        ];
    }
    let [x, y, r, t] = bounds;
    let pad = (r - x).max(t - y) * 0.05;
    let mut svg = format!(
        "<svg viewBox='{} {} {} {}' fill='none' stroke-width='{}'>",
        x - pad,
        -t - pad,
        r - x + 2. * pad,
        t - y + 2. * pad,
        pad / 4.
    );
    for p in below.iter().copied().chain(std::iter::once(profile)) {
        let color = if std::ptr::eq(p, profile) {
            "#006d74"
        } else {
            "#a2acbb"
        };
        write!(svg, "<path stroke='{color}' d='").unwrap();
        for edge in &p.segments {
            write!(
                svg,
                "M{:.3} {:.3}L{:.3} {:.3}",
                edge.a[0], -edge.a[1], edge.b[0], -edge.b[1]
            )
            .unwrap();
        }
        svg.push_str("'/>");
    }
    for (i, (mate, [x, y])) in part.roots.iter().enumerate() {
        write!(svg,"<g fill='#ae4513'><title>Slot for {mate}</title><circle cx='{x}' cy='{}' r='{}'/><text x='{x}' y='{}' font-size='{}' text-anchor='middle' fill='white'>{}</text></g>",-y,pad*0.82,-y+pad*0.35,pad*1.05,i+1).unwrap();
    }
    draw_arrows(&mut svg, pieces);
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
pub(super) fn guide(
    parts: &[Part],
    sheets: &[PackSheet],
    families: [interlock::Family; 2],
    interlocked: bool,
    thickness: f64,
    rod: Option<f64>,
    warning: &str,
    errors: bool,
) -> String {
    guide_steps(
        parts,
        sheets,
        families,
        interlocked,
        thickness,
        rod,
        warning,
        errors,
        &BTreeMap::new(),
        &[],
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn guide_steps(
    parts: &[Part],
    sheets: &[PackSheet],
    families: [interlock::Family; 2],
    interlocked: bool,
    thickness: f64,
    rod: Option<f64>,
    warning: &str,
    errors: bool,
    guide_only: &BTreeMap<String, DxfPart>,
    steps: &[Value],
) -> String {
    let mut html = String::from(include_str!("assembly.html"));
    write!(
        html,
        "<h1>Assembly guide</h1><p>{} parts · {} sheets · {thickness:.2} mm stock</p>",
        parts.len(),
        sheets.len()
    )
    .unwrap();
    html.push_str("<p>Path checks cover rigid plates in step order, with earlier parts fixed. They exclude jigs, dowels, tool access and material variation. A warning means stop and review the sequence before fabrication.</p>");
    if errors {
        html.push_str(
            "<aside>Review only. Resolve joint or insertion issues before assembly.</aside>",
        );
    }
    if !warning.is_empty() {
        write!(html, "<aside>{}</aside>", escape(warning)).unwrap();
    }
    html.push_str("<p>Transfer each part ID to its part before removing it. Keep the labeled side facing you. Match the teal outline without flipping it. Diagrams are for identification only. Check each step against the same preview number in SolidCraft.</p>");
    let radial = parts.iter().any(|part| part.radial.is_some());
    let curved = parts.iter().any(|part| part.curved.is_some());
    let horizontal_count = parts.iter().take_while(|part| part.set == 1).count();
    if curved && horizontal_count > 0 {
        html.push_str("<p>Set the support plates at their listed offsets first. Use a temporary jig for multiple support plates. Match each slice to all its slots and slide it inward along the listed XYZ direction.</p>");
    } else if curved {
        html.push_str("<p>Support each plate at its listed position and angle. The station distance is measured along the spine. Bring each plate in along the listed XYZ direction. Dry-fit with an external fixture before securing the plates.</p>");
    } else if radial {
        if horizontal_count > 1 {
            html.push_str("<p>Hold the horizontal slices level in a temporary jig at their listed Z heights. Place them in order from bottom to top. Match each rib to its slots on all slices and slide it inward in one motion. Dry-fit before securing the assembly.</p>");
        } else if horizontal_count == 1 {
            html.push_str("<p>Set C-1 level first. Its diagram uses world +X to the right and +Y up. Match each rib to its numbered slot and slide it inward until the two slots seat. Dry-fit before securing the assembly.</p>");
        } else {
            html.push_str("<p>Hold the loose ribs in an external fixture.</p>");
        }
        html.push_str("<p>Rib angles are measured counterclockwise from world +X, viewed from above. In each rib diagram, right points away from the axis and up follows +Z.</p>");
    } else {
        for (i, f) in families
            .iter()
            .enumerate()
            .take(if interlocked { 2 } else { 1 })
        {
            write!(
                html,
                "<p><b>Set {}</b> · Diagram right {} · Up {} · Face normal {}.</p>",
                ['A', 'B'][i],
                vector(f.axes.0),
                vector(f.axes.1),
                vector(f.normal)
            )
            .unwrap();
        }
        html.push_str("<p>Directions use model XYZ. Station is the signed center-plane distance from the model origin along the set normal. Set out a common datum and keep parts parallel within each set.</p>");
        if interlocked {
            html.push_str("<p>Orange numbers mark slot roots and match the numbered part list on each card. Support the first set in a temporary jig. Space the planes by the difference in stations. Bring the second set in with open slots facing their mates. Dry-fit only. Approach each fixture station from the positive normal side. Slide the second set along the indicated axes. Stop if anything binds.</p>");
        } else {
            html.push_str("<p>Build along the A normal. Gray shows the preceding layer at its actual alignment. Keep pieces at the same station side by side. Dry-fit the entire stack before bonding.</p>");
        }
    }
    if let Some(d) = rod {
        write!(html,"<p>Use {d:.2} mm dowels. Match the holes shown in each outline and slide the layer onto its matching rods. Support pieces without registration holes separately.</p>").unwrap();
    }
    let marked: BTreeMap<_, _> = sheets
        .iter()
        .flat_map(|sheet| &sheet.placements)
        .map(|p| &p.part)
        .filter(|p| p.entities.iter().any(|e| e.layer == "ENGRAVE_GUIDES"))
        .chain(guide_only.values())
        .map(|p| (p.label.as_str(), p))
        .collect();
    if !guide_only.is_empty() {
        html.push_str("<p><strong>Guide only</strong> · Orange arrows show how the Butt edges meet. No arrows were added to the DXF. Turn the pieces as shown and align the opposing tips.</p>");
    } else if !marked.is_empty() {
        html.push_str("<p><strong>Orange arrows</strong> show the optional alignment marks on the labeled face. Turn each part as indicated, then line up the opposing arrow tips at the seam.</p>");
    }
    if steps.iter().any(|s| {
        s["joint"] == "Butt"
            && s["parent"].is_string()
            && !marked.contains_key(s["part"].as_str().unwrap_or_default())
    }) {
        html.push_str("<aside>Some Butt arrows could not be placed safely. Match the seam IDs instead.</aside>");
    }
    let mut stock = BTreeMap::new();
    for (s, sheet) in sheets.iter().enumerate() {
        for p in &sheet.placements {
            let mut outline = p.part.clone();
            outline
                .entities
                .retain(|e| matches!(e.layer.as_str(), "OUTLINE" | "HOLES"));
            stock.insert(
                p.part.label.as_str(),
                (s + 1, p.rotate, profile_segments(&outline).ok()),
            );
        }
    }
    for p in parts {
        if steps.iter().any(|v| v["parent"] == p.label) {
            stock.insert(
                &p.label,
                (0, false, profile_segments(&p.island.profile).ok()),
            );
        }
    }
    let mut done = BTreeSet::new();
    let mut previous = Vec::new();
    let mut layer = Vec::new();
    let mut station = None;
    let mut gap = 0.;
    for (i, p) in parts.iter().enumerate() {
        let id = &p.label;
        let children: Vec<_> = steps.iter().filter(|v| v["parent"] == *id).collect();
        for child in &children {
            let n = child["step"].as_u64().unwrap();
            let piece = child["part"].as_str().unwrap();
            write!(html,"<article id='step-{n}'><section><label><input type='checkbox'> Step {n} &nbsp; {piece}</label><small>Sheet {:03} · Turn {}° clockwise · Parent {id}</small>",child["sheet"].as_u64().unwrap_or_default(),child["turn_clockwise_deg"]).unwrap();
            let seams = child["seams"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            write!(
                html,
                "<p>Match {seams}. {}</p>",
                child["seat"].as_str().unwrap()
            )
            .unwrap();
            if let Some(mate) = child["mate"].as_str() {
                write!(
                    html,
                    "<p>Join to {mate} at {} · {} · Approach XYZ {}</p>",
                    child["join"].as_str().unwrap(),
                    child["joint"].as_str().unwrap(),
                    child["direction_xyz"]
                )
                .unwrap();
                if child["joint"] == "Butt" {
                    html.push_str(
                        "<aside>Support and align the butt seam. Bonding may be needed.</aside>",
                    )
                }
            }
            if marked.contains_key(piece) {
                html.push_str("<small>Orange arrows · Match across the seam</small>");
            }
            if let Some(w) = child["warning"].as_str() {
                write!(html, "<aside>Stop · {}</aside>", escape(w)).unwrap()
            }
            html.push_str("</section>");
            if let Some((_, _, Some(shape))) = stock.get(piece) {
                html.push_str(&diagram(p, shape, &[], marked.get(piece).copied()))
            }
            html.push_str("</article>");
        }
        let number = steps
            .iter()
            .find(|step| step["part"] == *id)
            .and_then(|v| v["step"].as_u64())
            .unwrap_or(i as u64 + 1);
        write!(html,"<article id='step-{number}'><section><label><input type='checkbox'> Step {number} &nbsp; {id}</label><small>").unwrap();
        if let Some(station) = p.curved {
            write!(
                html,
                "Station {:.2} mm · XYZ {} mm",
                station.distance,
                vector(station.origin)
            )
            .unwrap();
        } else if let Some(radial) = p.radial {
            write!(html, "Rib angle {:.2}°", radial.angle).unwrap();
        } else if radial {
            write!(html, "Horizontal slice · Z {:.2} mm", p.plane).unwrap();
        } else if curved {
            write!(html, "Support plate · offset {:.2} mm", p.plane).unwrap();
        } else {
            write!(html, "Station {:.2} mm", p.plane).unwrap();
        }
        if !children.is_empty() {
            html.push_str(" · Insert the assembled parent after joining all pieces.")
        }
        let profile = stock.get(id.as_str()).and_then(|(sheet, rotate, profile)| {
            if *sheet > 0 {
                write!(
                    html,
                    " · Sheet {sheet:03}{}",
                    if *rotate {
                        " · Turn 90° clockwise from sheet"
                    } else {
                        ""
                    }
                )
                .unwrap();
            }
            profile.as_ref()
        });
        html.push_str("</small>");
        if let Some(dir) = p.approach(parts[0].set, families) {
            write!(html, "<small>Approach XYZ {}</small>", vector(dir)).unwrap();
        }
        if let Some(status) = &p.path {
            if status.is_empty() {
                html.push_str("<small>Path clear against earlier plates</small>");
            } else {
                write!(html, "<aside>Stop · {}</aside>", escape(status)).unwrap();
            }
        }
        if interlocked {
            let mates = p
                .slot_map()
                .map(|(i, m)| format!("{i} → {m}"))
                .collect::<Vec<_>>()
                .join(", ");
            if p.mates.is_empty() {
                html.push_str("<aside>No confirmed mate. Set aside for review.</aside>");
            } else if p.set == parts[0].set {
                write!(
                    html,
                    "<p>Hold in the jig. Leave slots clear for {mates}.</p>"
                )
                .unwrap();
            } else if p.path.as_ref().is_some_and(|s| !s.is_empty()) {
                write!(html, "<p>Check slot map {mates} before proceeding.</p>").unwrap();
            } else if mixed(p) || p.mates.keys().any(|m| !done.contains(m)) {
                write!(html,"<aside>Check approach and supports for {mates}. No single verified direction.</aside>").unwrap();
            } else {
                let dir = *p.mates.values().next().unwrap();
                let axes = families[p.set].axes;
                let angle = dot(dir, axes.0)
                    .atan2(dot(dir, axes.1))
                    .to_degrees()
                    .rem_euclid(360.);
                write!(html,"<p>Engage {mates} together. Slide toward the open ends of this part’s slots, <b>{angle:.1}° clockwise from diagram top</b> {}. Check that all slot roots seat together.</p>",vector(dir)).unwrap();
            }
        } else if radial || curved {
            let mates = p
                .slot_map()
                .map(|(i, m)| format!("{i} → {m}"))
                .collect::<Vec<_>>()
                .join(", ");
            if !mates.is_empty() {
                write!(html, "<p>Slot matches {mates}.</p>").unwrap();
            }
        } else if !curved {
            if station != Some(p.plane) {
                if let Some(last) = station {
                    gap = p.plane - last - thickness;
                }
                previous = std::mem::take(&mut layer);
                station = Some(p.plane);
            }
            if previous.is_empty() {
                html.push_str("<p>Locate on the base datum and hold in place.</p>");
            } else if let Some(shape) = profile {
                let supports = previous
                    .iter()
                    .filter_map(|(name, other): &(&str, &SliceProfile)| {
                        profiles_overlap(shape, other).then_some(*name)
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if supports.is_empty() {
                    html.push_str(
                        "<aside>No confirmed overlap. Provide independent support.</aside>",
                    );
                } else {
                    write!(
                        html,
                        "<p>Align over {supports} using the gray reference.</p>"
                    )
                    .unwrap();
                }
                if gap > 0.001 {
                    write!(
                        html,
                        "<aside>Leave a {gap:.2} mm face gap. Use a spacer or jig.</aside>"
                    )
                    .unwrap();
                } else if gap < -0.001 {
                    html.push_str(
                        "<aside>Layers overlap in depth. Check spacing before assembly.</aside>",
                    );
                }
            }
            if let Some(shape) = profile {
                layer.push((id.as_str(), shape));
            }
        }
        done.insert(id);
        html.push_str("</section>");
        if let Some(shape) = profile {
            html.push_str(&diagram(
                p,
                shape,
                &previous.iter().map(|(_, p)| *p).collect::<Vec<_>>(),
                children
                    .iter()
                    .filter_map(|s| marked.get(s["part"].as_str()?).copied()),
            ));
        } else {
            html.push_str("<aside>Missing sheet outline. Verify manually.</aside>");
        }
        html.push_str("</article>");
    }
    html.push_str("<h2>Final check</h2><p>Account for every ID. Check spacing, seating and alignment against preview step 0 before removing supports or fixing parts permanently.</p></main>");
    html
}

// In the insertion frame X is the slot axis and Y runs across the plate.
// An incoming piece moves from negative infinity to its final position.
// It hits earlier stock iff its leading edge travels past that stock's
// nearest edge on a common ray. No motion sampling is required.
const PATH_EPS: f64 = 1e-5;

fn projected(
    part: &Part,
    family: interlock::Family,
    line: [f64; 3],
    across: [f64; 3],
    chord: Option<f64>,
) -> Option<Vec<BoundarySegment>> {
    let point = |p: [f64; 2]| {
        [line, across].map(|v| p[0] * dot(v, family.axes.0) + p[1] * dot(v, family.axes.1))
    };
    let edges = boundary_segments_with_chord(&part.island.profile.entities, chord).ok()?;
    if edges.is_empty() {
        return None;
    }
    Some(
        edges
            .into_iter()
            .map(|e| BoundarySegment {
                a: point(e.a),
                b: point(e.b),
            })
            .collect(),
    )
}

fn along(e: &BoundarySegment, y: f64) -> f64 {
    e.a[0] + (e.b[0] - e.a[0]) * (y - e.a[1]) / (e.b[1] - e.a[1])
}

fn span(e: &BoundarySegment) -> [f64; 2] {
    [e.a[1].min(e.b[1]), e.a[1].max(e.b[1])]
}

fn coplanar_hit(moving: &[BoundarySegment], fixed: &[BoundarySegment], sign: f64) -> bool {
    moving.iter().any(|m| {
        fixed.iter().any(|f| {
            let [a, b] = span(m);
            let [c, d] = span(f);
            let lo = a.max(c);
            let hi = b.min(d);
            hi - lo > PATH_EPS
                && [lo, hi]
                    .iter()
                    .any(|&y| sign * (along(m, y) - along(f, y)) > PATH_EPS)
        })
    })
}

// Clip two projected side edges to the intersection of the finite-thickness
// plates. At an oblique crossing their transverse coordinates are coupled.
fn angled_hit(
    m: &BoundarySegment,
    f: &BoundarySegment,
    centers: [f64; 2],
    cos: f64,
    limit: f64,
    sign: f64,
) -> bool {
    let [a, b] = span(m).map(|v| v - centers[0]);
    let [c, d] = span(f).map(|v| v - centers[1]);
    if b - a <= PATH_EPS || d - c <= PATH_EPS {
        return false;
    }
    let mut polygon = vec![[a, c], [b, c], [b, d], [a, d]];
    for [u, v] in [[1., cos], [-1., -cos], [cos, 1.], [-cos, -1.]] {
        let distance = |p: [f64; 2]| u * p[0] + v * p[1] - limit;
        let mut last = *polygon.last().unwrap();
        let mut next = Vec::new();
        for p in polygon {
            let x = distance(last);
            let y = distance(p);
            if (x < 0.) != (y < 0.) {
                next.push(std::array::from_fn(|i| {
                    last[i] + (p[i] - last[i]) * x / (x - y)
                }));
            }
            if y < 0. {
                next.push(p);
            }
            last = p;
        }
        if next.len() < 3 {
            return false;
        }
        polygon = next;
    }
    polygon
        .iter()
        .any(|p| sign * (along(m, p[0] + centers[0]) - along(f, p[1] + centers[1])) > PATH_EPS)
}

fn crossing_hit(
    edges: [&[BoundarySegment]; 2],
    planes: [f64; 2],
    cos: f64,
    sin: f64,
    thickness: f64,
    sign: f64,
) -> bool {
    let centers = [
        (planes[1] - cos * planes[0]) / sin,
        (planes[0] - cos * planes[1]) / sin,
    ];
    let half = thickness * (1. + cos.abs()) / (2. * sin);
    let width = half - PATH_EPS;
    if width <= 0. {
        return true;
    }
    let [m, f] = [0, 1].map(|i| interlock::band_limits(edges[i], centers[i], width));
    if m[0] > m[1] || f[0] > f[1] {
        return false;
    }
    let overlap = if sign > 0. { m[1] - f[0] } else { f[1] - m[0] };
    if overlap <= PATH_EPS {
        return false;
    }
    if cos.abs() < 1e-9 {
        return true;
    }
    let in_band = |e: &BoundarySegment, center: f64| {
        let [lo, hi] = span(e);
        lo < center + half && hi > center - half
    };
    edges[0].iter().filter(|e| in_band(e, centers[0])).any(|a| {
        edges[1]
            .iter()
            .filter(|e| in_band(e, centers[1]))
            .any(|b| angled_hit(a, b, centers, cos, thickness * sin / 2. - PATH_EPS, sign))
    })
}

struct InsertionPaths {
    line: [f64; 3],
    cos: f64,
    sin: f64,
    thickness: f64,
    outlines: Vec<Option<Vec<BoundarySegment>>>,
}

impl InsertionPaths {
    fn new(
        parts: &[Part],
        families: [interlock::Family; 2],
        interlocked: bool,
        thickness: f64,
    ) -> Self {
        let cos = dot(families[0].normal, families[1].normal);
        let axis = cross(families[0].normal, families[1].normal);
        let sin = dot(axis, axis).sqrt();
        let line = axis.map(|x| x / sin.max(PATH_EPS));
        let across = [
            cross(line, families[0].normal),
            cross(families[1].normal, line),
        ];
        let outlines = parts
            .iter()
            .map(|p| {
                if interlocked && sin > PATH_EPS {
                    projected(p, families[p.set], line, across[p.set], None)
                } else {
                    None
                }
            })
            .collect();
        Self {
            line,
            cos,
            sin,
            thickness,
            outlines,
        }
    }

    fn needs_sweep(&self, moving: &Part, fixed: &Part, slide: bool) -> bool {
        let distance = moving.plane - fixed.plane;
        let separation = if slide { distance.abs() } else { distance };
        moving.set != fixed.set || separation < self.thickness - PATH_EPS
    }

    fn hits(&self, [moving, fixed]: [&Part; 2], [i, j]: [usize; 2], slide: bool) -> Option<bool> {
        if !self.needs_sweep(moving, fixed, slide) {
            return Some(false);
        }
        if moving.set == fixed.set && !slide {
            return Some((moving.plane - fixed.plane).abs() > PATH_EPS);
        }
        let (a, b) = (self.outlines[i].as_ref()?, self.outlines[j].as_ref()?);
        let sign = if slide {
            dot(*moving.mates.values().next()?, self.line).signum()
        } else {
            0.0
        };
        Some(if moving.set == fixed.set {
            coplanar_hit(a, b, sign)
        } else {
            crossing_hit(
                [a, b],
                [moving.plane, fixed.plane],
                self.cos,
                self.sin,
                self.thickness,
                sign,
            )
        })
    }

    fn work(&self, moving: &Part, fixed: &Part, [i, j]: [usize; 2], slide: bool) -> usize {
        if !self.needs_sweep(moving, fixed, slide) || (!slide && moving.set == fixed.set) {
            return 1;
        }
        let [a, b] = [i, j].map(|n| self.outlines[n].as_ref().map_or(0, Vec::len));
        a.saturating_mul(b).max(1)
    }
}

pub(super) fn validate(
    parts: &mut [Part],
    families: [interlock::Family; 2],
    interlocked: bool,
    thickness: f64,
) -> Value {
    let paths = InsertionPaths::new(parts, families, interlocked, thickness);
    let mut issues = Vec::new();
    for i in 0..parts.len() {
        let (earlier, rest) = parts.split_at_mut(i);
        let p = &mut rest[0];
        let slide = earlier.first().is_some_and(|first| p.set != first.set);
        let mut conflicts = Vec::new();
        let mut reason = None;
        if interlocked && (p.mates.is_empty() || paths.outlines[i].is_none()) {
            reason = Some("Missing verified joint, direction or cut profile");
        } else if slide && mixed(p) {
            reason = Some("Slots require opposing insertion directions");
        } else {
            for (j, other) in earlier.iter().enumerate() {
                match paths.hits([p, other], [i, j], slide) {
                    Some(true) => conflicts.push(other.label.as_str()),
                    Some(false) => (),
                    None => reason = Some("Earlier cut profile unavailable"),
                }
            }
        }
        p.path = Some(if conflicts.is_empty() && reason.is_none() {
            String::new()
        } else {
            let mut message = reason.unwrap_or_default().to_owned();
            if !conflicts.is_empty() {
                if !message.is_empty() {
                    message.push_str(". ");
                }
                message.push_str(&format!("Possible collision with {}", conflicts.join(", ")));
            }
            issues.push(json!({"step":i+1,"part":p.label,"obstacles":conflicts,"reason":message}));
            message
        });
    }
    json!({"steps":parts.len(),"clear":!parts.is_empty() && issues.is_empty(),"issues":issues})
}

pub(super) const ORDER_WORK_LIMIT: usize = 1_000_000;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum OrderFailure {
    NoOrder,
    Budget,
    Unavailable,
    ReplayFailed,
}

pub(super) fn alternative<'a>(
    parts: &[Part<'a>],
    families: [interlock::Family; 2],
    thickness: f64,
    mut search_budget: usize,
) -> Result<(Vec<Part<'a>>, Value), OrderFailure> {
    if parts.len() > 128 {
        return Err(OrderFailure::Budget);
    }
    let paths = InsertionPaths::new(parts, families, true, thickness);
    let first = parts.first().ok_or(OrderFailure::Unavailable)?.set;
    if parts.iter().zip(&paths.outlines).any(|(p, edges)| {
        edges.is_none()
            || p.mates
                .values()
                .next()
                .is_none_or(|dir| dot(*dir, paths.line).abs() <= PATH_EPS)
    }) || !parts.iter().any(|p| p.set != first)
    {
        return Err(OrderFailure::Unavailable);
    }
    for fixture in [first, 1 - first] {
        if parts.iter().any(|p| p.set != fixture && mixed(p)) {
            continue;
        }
        let Some(order) = order_for_fixture(parts, &paths, fixture, &mut search_budget)? else {
            continue;
        };
        let mut replay_budget = ORDER_WORK_LIMIT;
        for (position, &i) in order.iter().enumerate() {
            for &j in &order[..position] {
                replay_budget = replay_budget
                    .checked_sub(paths.work(&parts[i], &parts[j], [i, j], parts[i].set != fixture))
                    .ok_or(OrderFailure::Budget)?;
            }
        }
        let mut candidate: Vec<_> = order.into_iter().map(|i| parts[i].clone()).collect();
        let replay = validate(&mut candidate, families, true, thickness);
        return if replay["clear"] == true {
            Ok((candidate, replay))
        } else {
            Err(OrderFailure::ReplayFailed)
        };
    }
    Err(OrderFailure::NoOrder)
}

fn order_for_fixture(
    parts: &[Part],
    paths: &InsertionPaths,
    fixture: usize,
    budget: &mut usize,
) -> Result<Option<Vec<usize>>, OrderFailure> {
    let mut successors = vec![Vec::new(); parts.len()];
    let mut prerequisites = vec![0; parts.len()];
    for (i, moving) in parts.iter().enumerate() {
        let slide = moving.set != fixture;
        for (j, fixed) in parts.iter().enumerate() {
            if i == j || (!slide && fixed.set != fixture) {
                continue;
            }
            *budget = budget
                .checked_sub(paths.work(moving, fixed, [i, j], slide))
                .ok_or(OrderFailure::Budget)?;
            if paths
                .hits([moving, fixed], [i, j], slide)
                .ok_or(OrderFailure::Unavailable)?
            {
                if moving.set != fixed.set {
                    return Ok(None);
                }
                // This obstacle has to be placed after the moving part.
                successors[i].push(j);
                prerequisites[j] += 1;
            }
        }
    }
    let mut order = Vec::with_capacity(parts.len());
    for set in [fixture, 1 - fixture] {
        let group = parts.iter().enumerate().filter(|(_, p)| p.set == set);
        let mut ready: BTreeSet<_> = group
            .clone()
            .filter(|(i, _)| prerequisites[*i] == 0)
            .map(|(i, _)| i)
            .collect();
        let end = order.len() + group.count();
        while let Some(i) = ready.pop_first() {
            order.push(i);
            for &j in &successors[i] {
                prerequisites[j] -= 1;
                if prerequisites[j] == 0 {
                    ready.insert(j);
                }
            }
        }
        if order.len() != end {
            return Ok(None);
        }
    }
    Ok(Some(order))
}

#[cfg(test)]
mod insertion_tests {
    use super::*;

    #[test]
    fn alternate_prefix_replays_insertion_and_split_dependencies() {
        let families = [[1., 0., 0.], [0., 1., 0.]].map(|normal| interlock::Family {
            normal,
            axes: plane_axes(normal, 0.),
        });
        let line = cross(families[0].normal, families[1].normal);
        let islands = [(-2., 0., 0), (4., 6., 1), (0., 2., 1)].map(|(lo, hi, set)| {
            let across = if set == 0 {
                cross(line, families[0].normal)
            } else {
                cross(families[1].normal, line)
            };
            let axes = families[set].axes;
            let project = |[x, y]: [f64; 2]| {
                [axes.0, axes.1].map(|axis| x * dot(line, axis) + y * dot(across, axis))
            };
            SliceIsland {
                names: Vec::new(),
                profile: DxfPart {
                    slice: 1,
                    label: String::new(),
                    entities: rect(lo, hi, -3., 3.)
                        .iter()
                        .map(|edge| {
                            let [x, y] = project(edge.a);
                            let [u, v] = project(edge.b);
                            DxfEntity {
                                kind: "LINE".to_owned(),
                                layer: "CUT".to_owned(),
                                pairs: [(10, x), (20, y), (11, u), (21, v)]
                                    .map(|(code, value)| (code, value.to_string()))
                                    .to_vec(),
                            }
                        })
                        .collect(),
                    min_x: 0.,
                    min_y: 0.,
                    max_x: 0.,
                    max_y: 0.,
                },
            }
        });
        let mut parts = ["A-1", "B-1.1", "B-1.2"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| Part {
                label: label.to_owned(),
                island: &islands[i],
                set: usize::from(i != 0),
                plane: 0.,
                roots: BTreeMap::new(),
                path: None,
                mates: BTreeMap::from([(
                    if i == 0 { "B-1.2" } else { "A-1" }.to_owned(),
                    if i == 0 { line } else { line.map(|x| -x) },
                )]),
                radial: None,
                curved: None,
            })
            .collect::<Vec<_>>();
        let blocked = validate(&mut parts, families, true, 3.);
        assert_eq!(blocked["issues"][0]["part"], "B-1.2");
        assert!(matches!(
            alternative(&parts, families, 3., 1),
            Err(OrderFailure::Budget)
        ));
        let (candidate, replay) = alternative(&parts, families, 3., ORDER_WORK_LIMIT).unwrap();
        assert_eq!(replay["clear"], true);
        assert_eq!(
            candidate
                .iter()
                .map(|part| part.label.as_str())
                .collect::<Vec<_>>(),
            ["A-1", "B-1.2", "B-1.1"]
        );
        assert_eq!(parts[1].label, "B-1.1");
        let seams = [
            json!({"parent":"A-1","id":"A-1-J1","joint":"Puzzle","axis":0,
            "pieces":["A-1-S1","A-1-S2"]}),
        ];
        assert!(replay_split_steps(&candidate, families, &seams, 0.));
        assert!(!replay_split_steps(&candidate, families, &seams, -0.1));
    }

    fn rect(x: f64, end: f64, y: f64, top: f64) -> Vec<BoundarySegment> {
        let points = [[x, y], [end, y], [end, top], [x, top]];
        (0..4)
            .map(|i| BoundarySegment {
                a: points[i],
                b: points[(i + 1) % 4],
            })
            .collect()
    }
    #[test]
    fn swept_collision_despite_separated_final_positions() {
        let moving = rect(4., 8., -3., 3.);
        let fixed = rect(-8., -4., -3., 3.);
        for sign in [1., -1.] {
            assert_eq!(
                crossing_hit([&moving, &fixed], [0., 0.], 0., 1., 3., sign),
                sign > 0.
            );
            assert_eq!(coplanar_hit(&moving, &fixed, sign), sign > 0.);
        }
        let thin = rect(-12., -11.9995, 1.4, 1.49);
        assert!(crossing_hit([&moving, &thin], [0., 0.], 0., 1., 3., 1.));
        assert!(!crossing_hit([&moving, &thin], [10., 0.], 0., 1., 3., 1.));
    }
    #[test]
    fn angled_corner_and_tangency() {
        let sin = 0.75_f64.sqrt();
        let m = rect(0., 2., 2., 2.2);
        let remote = rect(-4., -3., 2., 2.2);
        let near = rect(-4., -3., -2.2, -2.);
        assert!(!crossing_hit([&m, &remote], [0., 0.], 0.5, sin, 3., 1.));
        assert!(crossing_hit([&m, &near], [0., 0.], 0.5, sin, 3., 1.));
        let m = rect(0., 2., -3., 3.);
        let f = rect(2., 4., -3., 3.);
        assert!(!crossing_hit([&m, &f], [0., 0.], 0., 1., 3., 1.));
        assert!(!coplanar_hit(&m, &f, 1.));
    }
}
