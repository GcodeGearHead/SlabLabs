use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) type Connection = (String, String, [f64; 3], [[f64; 2]; 2]);

pub(super) struct Part<'a> {
    pub label: String,
    pub island: &'a SliceIsland,
    set: usize,
    plane: f64,
    roots: BTreeMap<String, [f64; 2]>,
    path: Option<String>,
    mates: BTreeMap<String, [f64; 3]>,
}

pub(super) fn plan<'a>(
    sets: [&'a [SliceBody]; 2],
    connections: &[Connection],
    interlocked: bool,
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
                    label: slice_part_label(['A', 'B'][set], slice, i),
                    island,
                    set,
                    plane: slice.plane_offset_mm,
                    roots: BTreeMap::new(),
                    path: None,
                    mates: BTreeMap::new(),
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
        if self.set == first_set {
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
            json!({
                "step": i + 1, "part": p.label, "station_mm": p.plane,
                "sheet": placement.map(|v| v.0),
                "turn_clockwise_deg": placement.map(|v| if v.1 { 90 } else { 0 }),
                "direction_xyz": p.approach(parts[0].set, families),
                "status": status, "warning": p.path.as_deref().filter(|s| !s.is_empty()),
                "slots": p.slot_map().map(|(number, mate)| json!({
                    "number":number, "mate":mate, "root_mm":p.roots.get(mate)
                })).collect::<Vec<_>>()
            })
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
                let family = families[p.set];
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
        write!(html,"<article id='step-{number}'><section><label><input type='checkbox'> Step {number} &nbsp; {id}</label><small>Station {:.2} mm",p.plane).unwrap();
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
        } else {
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
) -> Option<Vec<BoundarySegment>> {
    let point = |p: [f64; 2]| {
        [line, across].map(|v| p[0] * dot(v, family.axes.0) + p[1] * dot(v, family.axes.1))
    };
    let edges = boundary_segments(&part.island.profile.entities).ok()?;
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

pub(super) fn validate(
    parts: &mut [Part],
    families: [interlock::Family; 2],
    interlocked: bool,
    thickness: f64,
) -> Value {
    let cos = dot(families[0].normal, families[1].normal);
    let axis = cross(families[0].normal, families[1].normal);
    let sin = dot(axis, axis).sqrt();
    let line = axis.map(|x| x / sin.max(PATH_EPS));
    let across = [
        cross(line, families[0].normal),
        cross(families[1].normal, line),
    ];
    let outlines: Vec<_> = parts
        .iter()
        .map(|p| {
            if interlocked && sin > PATH_EPS {
                projected(p, families[p.set], line, across[p.set])
            } else {
                None
            }
        })
        .collect();
    let mut issues = Vec::new();
    for i in 0..parts.len() {
        let (earlier, rest) = parts.split_at_mut(i);
        let p = &mut rest[0];
        let slide = earlier.first().is_some_and(|first| p.set != first.set);
        let mut conflicts = Vec::new();
        let mut reason = None;
        if interlocked && (sin <= PATH_EPS || p.mates.is_empty() || outlines[i].is_none()) {
            reason = Some("Missing verified joint, direction or cut profile");
        } else if slide && mixed(p) {
            reason = Some("Slots require opposing insertion directions");
        } else {
            let sign = if slide {
                dot(*p.mates.values().next().unwrap(), line).signum()
            } else {
                0.
            };
            for (j, other) in earlier.iter().enumerate() {
                if p.set == other.set {
                    let distance = p.plane - other.plane;
                    if distance >= thickness - PATH_EPS {
                        continue;
                    }
                    if !slide && distance.abs() <= PATH_EPS {
                        continue;
                    }
                    if !slide {
                        conflicts.push(other.label.as_str());
                        continue;
                    }
                }
                let (Some(a), Some(b)) = (&outlines[i], &outlines[j]) else {
                    reason = Some("Earlier cut profile unavailable");
                    continue;
                };
                let hit = if p.set == other.set {
                    coplanar_hit(a, b, sign)
                } else {
                    crossing_hit([a, b], [p.plane, other.plane], cos, sin, thickness, sign)
                };
                if hit {
                    conflicts.push(other.label.as_str());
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

#[cfg(test)]
mod insertion_tests {
    use super::*;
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
