use super::*;

pub(super) const FIELDS: &[&str] = &[
    "radial_axis_x_mm",
    "radial_axis_y_mm",
    "radial_count",
    "radial_start_deg",
    "radial_exclusions",
    "radial_center_support",
    "radial_horizontal_count",
];

pub(super) const CENTER: interlock::Family = interlock::Family {
    normal: [0., 0., 1.],
    axes: ([1., 0., 0.], [0., 1., 0.]),
};

pub(super) struct Config {
    pub axis: [f64; 3],
    pub count: usize,
    pub pitch: f64,
    pub clearance: f64,
    pub center_support: bool,
    horizontal_count: usize,
    start: f64,
    excluded: std::collections::HashSet<usize>,
}

pub(super) fn active(params: &Value) -> bool {
    params["slice_mode"] == "Radial"
}

impl Config {
    pub fn new(params: &Value, thickness: f64) -> Result<Self, PluginError> {
        let count = integer(params, "radial_count", 8)?;
        if !(1..=64).contains(&count) {
            return Err(invalid("radial_count", "Choose 1 to 64 ribs."));
        }
        let horizontal_count = integer(params, "radial_horizontal_count", 1)?;
        if !(1..=64).contains(&horizontal_count) {
            return Err(invalid(
                "radial_horizontal_count",
                "Choose 1 to 64 horizontal slices.",
            ));
        }
        let excluded = parse_slice_omissions(params, "radial_exclusions", count)?;
        if excluded.len() == count {
            return Err(invalid(
                "radial_exclusions",
                "Keep at least one requested rib.",
            ));
        }
        let axis = [
            number(params, "radial_axis_x_mm", 0.)?,
            number(params, "radial_axis_y_mm", 0.)?,
            0.,
        ];
        let pitch = 360. / count as f64;
        // Keep the entire plate, including its stock thickness, within its angular sector.
        let clearance = if count == 1 {
            0.
        } else {
            thickness / 2. * (pitch / 2.).to_radians().tan().recip() + 2. * LINEAR_MM
        };
        Ok(Self {
            axis,
            count,
            pitch,
            clearance,
            center_support: params["radial_center_support"].as_bool().unwrap_or(true),
            horizontal_count,
            excluded,
            start: number(params, "radial_start_deg", 0.)?.rem_euclid(360.),
        })
    }

    pub fn horizontal_stations(
        &self,
        min: f64,
        max: f64,
        thickness: f64,
        fit: f64,
        wall: f64,
    ) -> Result<Vec<f64>, PluginError> {
        if !self.center_support {
            return Ok(Vec::new());
        }
        let pitch = (max - min) / self.horizontal_count as f64;
        let required = if self.horizontal_count > 1 {
            thickness + fit.max(0.) + wall
        } else {
            thickness
        };
        if pitch + LINEAR_MM < required {
            return Err(invalid(
                "radial_horizontal_count",
                format!(
                    "Horizontal slices are {pitch:.3} mm apart. At least {required:.3} mm is needed for stock and slot clearance. Reduce the count."
                ),
            ));
        }
        Ok((0..self.horizontal_count)
            .map(|i| min + (i as f64 + 0.5) * pitch)
            .collect())
    }

    pub fn sector_clearance(&self, width: f64) -> f64 {
        if self.count == 1 {
            0.
        } else {
            width / 2. * (self.pitch / 2.).to_radians().tan().recip() + 2. * LINEAR_MM
        }
    }

    pub fn angle(&self, rib: usize) -> f64 {
        (self.start + (rib - 1) as f64 * self.pitch).rem_euclid(360.)
    }

    pub fn family(&self, rib: usize) -> interlock::Family {
        let (sin, cos) = self.angle(rib).to_radians().sin_cos();
        let clean = |x: f64| if x.abs() < 1e-14 { 0. } else { x };
        let axes = ([clean(cos), clean(sin), 0.], [0., 0., 1.]);
        interlock::Family {
            normal: cross(axes.0, axes.1),
            axes,
        }
    }

    pub fn settings(&self, slices: &[SliceBody]) -> Value {
        json!({"axis_origin_mm": self.axis, "axis_direction": [0,0,1],
            "spacing_deg":self.pitch, "inner_clearance_mm":self.clearance,
            "ribs":(1..=self.count).map(|i|json!({"id":format!("R-{i}"),
                "angle_deg":self.angle(i), "status":if self.excluded.contains(&i) {"excluded"}
                else if slices.iter().any(|slice| slice.slice_number == i) {"ready"}
                else {"missed"}})).collect::<Vec<_>>()})
    }
}

pub(super) fn create_support_slice(
    source: &str,
    mesh: &MeshGeometry,
    mesh_source: bool,
    frame: interlock::Family,
    mode: &str,
    field: &str,
    number: usize,
    z: f64,
    thickness: f64,
    repair_limit: f64,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<SliceBody, PluginError> {
    let id = format!("C-{number}");
    let name = regeneration::label(format!("{mode} {id}"));
    let loops = if mesh_source {
        let safe = avoid_mesh_vertex_plane(mesh, frame.normal, z);
        Some(
            mesh_section_loops(mesh, frame.normal, frame.axes, safe).ok_or_else(|| {
                invalid(
                    field,
                    format!(
                        "{id} has no closed support section at {z:.3} mm along the plate normal."
                    ),
                )
            })?,
        )
    } else {
        None
    };
    let (profile, islands, body_names) = create_slice(
        source,
        frame.normal,
        frame.axes,
        z,
        thickness,
        &name,
        true,
        true,
        number,
        repair_limit,
        sketches,
        features,
        loops.as_deref(),
        false,
    )?
    .ok_or_else(|| {
        invalid(
            field,
            format!("{id} has no material at {z:.3} mm along the plate normal."),
        )
    })?;
    if islands.len() != 1
        || body_names.len() != 1
        || cut_profile_issue(&islands[0].profile).is_some()
    {
        return Err(invalid(
            field,
            format!("{id} needs one connected, closed support section."),
        ));
    }
    Ok(SliceBody {
        slice_number: number,
        offset_mm: z,
        plane_offset_mm: z,
        profile,
        islands,
        body_names,
    })
}

pub(super) fn closed_edges(rings: &[Vec<[f64; 2]>]) -> Vec<BoundarySegment> {
    rings
        .iter()
        .flat_map(|ring| {
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&a, &b)| BoundarySegment { a, b })
        })
        .collect()
}

fn ring_contains(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|&(&a, &b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}

fn axis_crosses(edges: &[BoundarySegment], x: f64) -> bool {
    // Sample open vertical intervals, then require a midpoint strictly inside material.
    let mut heights = Vec::new();
    for edge in edges {
        if (edge.a[0] > x) != (edge.b[0] > x) {
            let t = (x - edge.a[0]) / (edge.b[0] - edge.a[0]);
            heights.push(edge.a[1] + t * (edge.b[1] - edge.a[1]));
        }
    }
    heights.sort_by(f64::total_cmp);
    let profile = SliceProfile {
        segments: edges.to_vec(),
        min_x: f64::NEG_INFINITY,
        min_y: f64::NEG_INFINITY,
        max_x: f64::INFINITY,
        max_y: f64::INFINITY,
    };
    heights
        .chunks_exact(2)
        .any(|p| profile_contains(&profile, [x, p[0] + (p[1] - p[0]) / 2.], LINEAR_MM))
}

fn half_section(edges: &[BoundarySegment], cut: f64) -> Result<Vec<Vec<[f64; 2]>>, &'static str> {
    let mut segments = Vec::new();
    let mut ends = Vec::new();
    for edge in edges {
        let snap = |[x, y]: [f64; 2]| {
            if (x - cut).abs() <= 1e-6 {
                [cut, y]
            } else {
                [x, y]
            }
        };
        let [mut a, mut b] = [snap(edge.a), snap(edge.b)];
        if a[0] <= cut && b[0] <= cut {
            continue;
        }
        if (a[0] < cut) != (b[0] < cut) {
            let t = (cut - a[0]) / (b[0] - a[0]);
            let end = [cut, a[1] + t * (b[1] - a[1])];
            if a[0] < cut {
                a = end;
            } else {
                b = end;
            }
        }
        if distance2(a, b) <= 1e-10 {
            continue;
        }
        ends.extend([a, b].into_iter().filter(|p| p[0] == cut).map(|p| p[1]));
        segments.push(BoundarySegment { a, b });
    }
    // Every odd-degree endpoint on the trim line needs a closing edge. Pair in height order.
    ends.sort_by(f64::total_cmp);
    let open: Vec<_> = ends
        .chunk_by(|a, b| (a - b).abs() <= 1e-5)
        .filter(|cluster| cluster.len() % 2 == 1)
        .map(|cluster| cluster[0])
        .collect();
    if open.len() % 2 != 0 {
        return Err("unpaired radial trim endpoints");
    }
    segments.extend(open.chunks_exact(2).map(|p| BoundarySegment {
        a: [cut, p[0]],
        b: [cut, p[1]],
    }));
    sheet_export::cut_rings(segments)
}

struct CadFace {
    normal: [f64; 3],
    edges: Vec<([f64; 3], [f64; 3])>,
}

fn cad_distance2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn planar_cad_faces(raw_faces: &Value, raw_edges: &Value) -> Option<Vec<CadFace>> {
    let faces = raw_faces["faces"].as_array()?;
    let edges = raw_edges["edges"].as_array()?;
    if faces.is_empty() || edges.is_empty() {
        return None;
    }
    let mut names = std::collections::BTreeMap::new();
    let mut result = Vec::new();
    let mut vertices = Vec::new();
    let mut weld = |point| {
        if let Some(&vertex) = vertices.iter().find(|&&v| cad_distance2(v, point) <= 1e-10) {
            vertex
        } else {
            vertices.push(point);
            point
        }
    };
    for face in faces {
        if face["exact"] != true || face["surface_type"] != "plane" {
            return None;
        }
        let normal = vec3(&face["plane_normal"]).ok()?;
        if dot(normal, normal) < 1e-12 {
            return None;
        }
        if names.insert(face["name"].as_str()?, result.len()).is_some() {
            return None;
        }
        result.push(CadFace {
            normal: normalize_unchecked(normal),
            edges: Vec::new(),
        });
    }
    for edge in edges {
        let a = weld(vec3(&edge["start"]).ok()?);
        let b = weld(vec3(&edge["end"]).ok()?);
        let length = cad_distance2(a, b).sqrt();
        if length <= 1e-7 || (edge["length"].as_f64()? - length).abs() > 1e-5 {
            return None;
        }
        let owners: Vec<_> = edge["name"].as_str()?.split('|').collect();
        if owners.len() != 2 || owners[0] == owners[1] {
            return None;
        }
        for owner in owners {
            result[*names.get(owner)?].edges.push((a, b));
        }
    }
    for face in &result {
        if face.edges.len() < 3 {
            return None;
        }
        let origin = face.edges[0].0;
        for point in face.edges.iter().flat_map(|&(a, b)| [a, b]) {
            if (dot(point, face.normal) - dot(origin, face.normal)).abs() > 1e-5 {
                return None;
            }
            if face
                .edges
                .iter()
                .flat_map(|&(a, b)| [a, b])
                .filter(|&p| cad_distance2(p, point) <= 1e-10)
                .count()
                != 2
            {
                return None;
            }
        }
    }
    Some(result)
}

// Intersect exact, straight CAD boundaries at the requested plane, including
// coincident edges. Face parity preserves holes and concave/multiple sections.
fn planar_cad_section(
    faces: &[CadFace],
    frame: interlock::Family,
    offset: f64,
) -> Option<Vec<BoundarySegment>> {
    let mut segments: Vec<BoundarySegment> = Vec::new();
    for face in faces {
        let along = cross(face.normal, frame.normal);
        if dot(along, along) < 1e-16 {
            continue;
        }
        let drop = (0..3).max_by(|&a, &b| face.normal[a].abs().total_cmp(&face.normal[b].abs()))?;
        let project = |p: [f64; 3]| [p[(drop + 1) % 3], p[(drop + 2) % 3]];
        let boundary: Vec<_> = face
            .edges
            .iter()
            .map(|&(a, b)| BoundarySegment {
                a: project(a),
                b: project(b),
            })
            .collect();
        let contains = |p: [f64; 2]| {
            let mut inside = false;
            for edge in &boundary {
                let (a, b) = (edge.a, edge.b);
                let delta = [b[0] - a[0], b[1] - a[1]];
                let t = ((p[0] - a[0]) * delta[0] + (p[1] - a[1]) * delta[1]) / distance2(a, b);
                if (0. ..=1.).contains(&t)
                    && distance2(p, [a[0] + t * delta[0], a[1] + t * delta[1]]) <= 1e-10
                {
                    return true;
                }
                if (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                {
                    inside = !inside;
                }
            }
            inside
        };
        let mut points = Vec::new();
        for &(a, b) in &face.edges {
            let da = dot(a, frame.normal) - offset;
            let db = dot(b, frame.normal) - offset;
            let mut add = |p| {
                if !points.iter().any(|&q| cad_distance2(p, q) <= 1e-10) {
                    points.push(p);
                }
            };
            if da.abs() <= 1e-7 {
                add(a);
            }
            if db.abs() <= 1e-7 {
                add(b);
            }
            if da.abs() > 1e-7 && db.abs() > 1e-7 && (da < 0.) != (db < 0.) {
                let t = da / (da - db);
                add(std::array::from_fn(|i| a[i] + t * (b[i] - a[i])));
            }
        }
        points.sort_by(|&a, &b| dot(a, along).total_cmp(&dot(b, along)));
        for pair in points.windows(2) {
            let midpoint = std::array::from_fn(|i| (pair[0][i] + pair[1][i]) / 2.);
            if !contains(project(midpoint)) {
                continue;
            }
            let project_section = |p| [dot(p, frame.axes.0), dot(p, frame.axes.1)];
            let edge = BoundarySegment {
                a: project_section(pair[0]),
                b: project_section(pair[1]),
            };
            if distance2(edge.a, edge.b) > 1e-10
                && !segments.iter().any(|s| {
                    distance2(s.a, edge.a) <= 1e-10 && distance2(s.b, edge.b) <= 1e-10
                        || distance2(s.a, edge.b) <= 1e-10 && distance2(s.b, edge.a) <= 1e-10
                })
            {
                segments.push(edge);
            }
        }
    }
    if segments.is_empty()
        || segments.iter().flat_map(|s| [s.a, s.b]).any(|p| {
            segments
                .iter()
                .flat_map(|s| [s.a, s.b])
                .filter(|&q| distance2(p, q) <= 1e-10)
                .count()
                != 2
        })
    {
        return None;
    }
    let rings = sheet_export::cut_rings(segments).ok()?;
    Some(closed_edges(&rings))
}

fn cad_section_error(rib: usize, angle: f64, detail: &str) -> PluginError {
    invalid(
        "section",
        format!(
            "R-{rib} at {angle:.3}°: SolidCraft returned an incomplete CAD section, and exact planar-face recovery could not build a closed outline. The requested rib angle is unchanged. Check body closure; curved faces or edges cannot use this recovery. Details: {detail}"
        ),
    )
}

fn read_edges(
    source: &str,
    name: &str,
    frame: interlock::Family,
    offset: f64,
    repair_limit: f64,
    index: usize,
) -> Result<Vec<BoundarySegment>, PluginError> {
    let origin = frame.normal.map(|x| x * offset);
    run_json(
        "sketch.create",
        json!({"plane":{"origin":origin,
        "x_dir":frame.axes.0,"y_dir":frame.axes.1},"name":name}),
    )?;
    let result = (|| {
        match run_json("sketch.fit_curves_to_section", json!({"body":source})) {
            Ok(reply)
                if reply["created"]["curves"]
                    .as_array()
                    .is_none_or(Vec::is_empty) =>
            {
                return Ok(Vec::new());
            }
            Err(error) if is_empty_section_error(&error) => return Ok(Vec::new()),
            Err(error) => return Err(error),
            Ok(_) => (),
        }
        repair_section_profile(name, repair_limit)?;
        let detail = run_json("sketch.inspect", json!({"sketch":name}))?;
        let material = material_profile_indices(&detail)?;
        let (_, islands) = sketch_profile_parts(&detail, index, Some(&material), true)?;
        if islands.is_empty() {
            return Err(invalid(
                "section",
                "No closed material contours. Repair the source section.",
            ));
        }
        let edges = boundary_segments_with_chord(
            islands.iter().flat_map(|part| &part.entities),
            Some(LINEAR_MM),
        )?;
        let rings = sheet_export::cut_rings(edges)
            .map_err(|why| invalid("section", format!("Invalid section: {why}")))?;
        Ok(closed_edges(&rings))
    })();
    run_json("sketch.cancel", json!({}))?;
    result
}

pub(super) fn create_sections(
    config: &Config,
    source: &str,
    mesh: &MeshGeometry,
    mesh_source: bool,
    thickness: f64,
    repair_limit: f64,
    preview: bool,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
    diagnostics: &mut Vec<SliceDiagnostic>,
) -> Result<Vec<SliceBody>, PluginError> {
    let mut cuts = Vec::new();
    let mut intersects = false;
    let mut missed = Vec::new();
    let mut recovery_faces = None;
    for i in 1..=config.count {
        checkpoint(false)?;
        let frame = config.family(i);
        let offset = dot(config.axis, frame.normal);
        let axis_x = dot(config.axis, frame.axes.0);
        let name = regeneration::label(format!("Radial R-{i}"));
        let diagnostic = |kind, detail| SliceDiagnostic {
            set: 'R',
            slice_number: i,
            offset_mm: offset,
            kind,
            detail,
        };
        if config.excluded.contains(&i) {
            diagnostics.push(diagnostic(
                "omitted",
                format!("Excluded at {:.2}°.", config.angle(i)),
            ));
            continue;
        }
        let edges = if mesh_source {
            let safe = avoid_mesh_vertex_plane(mesh, frame.normal, offset);
            if !mesh_plane_crosses_triangles(mesh, frame.normal, safe) {
                Vec::new()
            } else {
                let loops =
                    mesh_section_loops(mesh, frame.normal, frame.axes, safe).ok_or_else(|| {
                        invalid(
                            "section",
                            format!("R-{i} has an open mesh section. Repair the mesh."),
                        )
                    })?;
                closed_edges(&loops)
            }
        } else {
            let fitted = read_edges(
                source,
                &format!("{name} Section"),
                frame,
                offset,
                repair_limit,
                i,
            );
            match fitted {
                Ok(edges)
                    if !edges.is_empty()
                        || !mesh_plane_crosses_triangles(mesh, frame.normal, offset) =>
                {
                    edges
                }
                Err(error) if !is_invalid_section_error(&error) => return Err(error),
                failed => {
                    if recovery_faces.is_none() {
                        let faces = run_json("model.faces", json!({"body":source}))?;
                        let edges = run_json("model.edges", json!({"body":source}))?;
                        recovery_faces = Some(planar_cad_faces(&faces, &edges));
                    }
                    let edges = recovery_faces
                        .as_ref()
                        .and_then(Option::as_ref)
                        .and_then(|faces| planar_cad_section(faces, frame, offset))
                        .ok_or_else(|| {
                            cad_section_error(
                                i,
                                config.angle(i),
                                &failed
                                    .err()
                                    .map(|e| plugin_error_message(&e))
                                    .unwrap_or_else(|| "No section curves were returned.".into()),
                            )
                        })?;
                    diagnostics.push(diagnostic("section_recovered",format!("Exact CAD face-boundary recovery at {:.3}°; requested rib plane unchanged.",config.angle(i))));
                    edges
                }
            }
        };
        intersects |= axis_crosses(&edges, axis_x);
        let mut loops = half_section(&edges, axis_x + config.clearance).map_err(|why| {
            invalid(
                "section",
                format!("R-{i}: {why}. Repair the source or move the axis."),
            )
        })?;
        if loops.is_empty() {
            let text = format!(
                "R-{i} at {:.2}° has no material beyond the radial clearance. Move the axis, reduce stock thickness or exclude this rib.",
                config.angle(i)
            );
            missed.push(text.clone());
            diagnostics.push(diagnostic("radial_miss", text));
            continue;
        }
        // Put enclosing loops first for the sketch kernel. Interior loops remain holes.
        let depth: Vec<_> = loops
            .iter()
            .map(|ring| {
                loops
                    .iter()
                    .filter(|other| !std::ptr::eq(*other, ring) && ring_contains(other, ring[0]))
                    .count()
            })
            .collect();
        let mut ordered: Vec<_> = loops.drain(..).zip(depth).collect();
        ordered.sort_by_key(|(_, depth)| *depth);
        cuts.push((
            i,
            frame,
            offset,
            name,
            ordered
                .into_iter()
                .map(|(ring, _)| ring)
                .collect::<Vec<_>>(),
        ));
    }
    if !intersects {
        return Err(invalid(
            "radial_axis_x_mm",
            "Move the vertical axis inside the source body. The axis does not cross its material.",
        ));
    }
    if !preview && !missed.is_empty() {
        return Err(invalid("radial_exclusions", missed.join(" ")));
    }

    cuts.into_iter()
        .map(|(i, frame, offset, name, loops)| {
            let (profile, mut islands, body_names) = create_slice(
                source,
                frame.normal,
                frame.axes,
                offset,
                thickness,
                &name,
                true,
                true,
                i,
                repair_limit,
                sketches,
                features,
                Some(&loops),
                false,
            )?
            .ok_or_else(|| invalid("section", format!("R-{i} could not produce a closed rib.")))?;
            if islands.len() != body_names.len()
                || islands.is_empty()
                || islands
                    .iter()
                    .any(|island| cut_profile_issue(&island.profile).is_some())
            {
                return Err(invalid(
                    "section",
                    format!("R-{i} could not map closed cut paths to rib solids."),
                ));
            }
            islands.sort_by(|a, b| {
                a.profile
                    .min_x
                    .total_cmp(&b.profile.min_x)
                    .then(a.profile.min_y.total_cmp(&b.profile.min_y))
            });
            Ok(SliceBody {
                slice_number: i,
                offset_mm: offset,
                plane_offset_mm: offset,
                profile,
                islands,
                body_names,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prism_faces(rings: &[Vec<[f64; 2]>]) -> (Value, Value) {
        let mut faces = vec![
            json!({"name":"bottom","exact":true,"surface_type":"plane","plane_normal":[0,0,-1]}),
            json!({"name":"top","exact":true,"surface_type":"plane","plane_normal":[0,0,1]}),
        ];
        let mut edges = Vec::new();
        for (r, ring) in rings.iter().enumerate() {
            for i in 0..ring.len() {
                let a = ring[i];
                let b = ring[(i + 1) % ring.len()];
                let side = format!("side{r}-{i}");
                let previous = format!("side{r}-{}", (i + ring.len() - 1) % ring.len());
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                faces.push(json!({"name":side,"exact":true,"surface_type":"plane","plane_normal":[(b[1]-a[1])/length,(a[0]-b[0])/length,0]}));
                for (cap, z) in [("bottom", -10.), ("top", 10.)] {
                    edges.push(json!({"name":format!("{cap}|{side}"),"start":[a[0],a[1],z],"end":[b[0],b[1],z],"length":length}));
                }
                edges.push(json!({"name":format!("{previous}|{side}"),"start":[a[0],a[1],-10],"end":[a[0],a[1],10],"length":20}));
            }
        }
        (json!({"faces":faces}), json!({"edges":edges}))
    }

    #[test]
    fn exact_cad_section_keeps_edge_aligned_plane_and_offset() {
        let ring = vec![[-10., 3.], [0., -7.], [10., 3.], [0., 13.]];
        let (faces, edges) = prism_faces(&[ring]);
        let source = planar_cad_faces(&faces, &edges).unwrap();
        let frame = Config::new(&json!({"radial_axis_y_mm":3,"radial_count":4}), 3.)
            .unwrap()
            .family(1);
        let rings =
            sheet_export::cut_rings(planar_cad_section(&source, frame, -3.).unwrap()).unwrap();
        assert_eq!(rings.len(), 1);
        assert_eq!(frame.axes.0, [1., 0., 0.]);
        let bounds = rings[0].iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(mut lo, mut hi), p| {
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
                (lo, hi)
            },
        );
        assert_eq!(bounds, ([-10., -10.], [10., 10.]));
        assert!(
            slice_diagnostic_summary(&[SliceDiagnostic {
                set: 'R',
                slice_number: 1,
                offset_mm: -3.,
                kind: "section_recovered",
                detail: "Exact CAD recovery".into()
            }])
            .is_empty()
        );
        let mut result = json!({"job_revision":"test","interlocking":{},"insertion":{},"slice_diagnostics":[{"set":"R","slice":1,"kind":"section_recovered"}]}).as_object().unwrap().clone();
        let findings = export_findings(&result);
        assert_eq!(findings[0]["severity"], "information");
        assert_eq!(review_export("test", &findings, &json!({})), "clear");
        result["slice_diagnostics"][0]["kind"] = json!("invalid");
        assert_eq!(
            review_export(
                "test",
                &export_findings(&result),
                &json!({"acknowledge_warnings":true,"review_revision":"test"})
            ),
            "blocked"
        );
    }

    #[test]
    fn exact_cad_section_preserves_holes_and_disconnected_material() {
        let outside = vec![[-10., -10.], [10., -10.], [10., 10.], [-10., 10.]];
        let hole = vec![[-3., -3.], [3., -3.], [3., 3.], [-3., 3.]];
        let concave = vec![
            [-10., -10.],
            [10., -10.],
            [10., 10.],
            [3., 10.],
            [3., -3.],
            [-3., -3.],
            [-3., 10.],
            [-10., 10.],
        ];
        let frame = Config::new(&json!({}), 3.).unwrap().family(1);
        let (faces, edges) = prism_faces(&[outside.clone(), hole.clone()]);
        let source = planar_cad_faces(&faces, &edges).unwrap();
        assert_eq!(
            sheet_export::cut_rings(planar_cad_section(&source, CENTER, 10.).unwrap())
                .unwrap()
                .len(),
            2
        );
        for polygons in [vec![outside, hole], vec![concave]] {
            let (faces, edges) = prism_faces(&polygons);
            let source = planar_cad_faces(&faces, &edges).unwrap();
            let rings =
                sheet_export::cut_rings(planar_cad_section(&source, frame, 0.).unwrap()).unwrap();
            assert_eq!(rings.len(), 2);
            assert!(rings.iter().all(|r| r.iter().all(|p| p[0].abs() >= 3.)));
        }
    }

    #[test]
    fn exact_cad_recovery_rejects_open_and_curved_topology() {
        let (mut faces, edges) =
            prism_faces(&[vec![[-10., -10.], [10., -10.], [10., 10.], [-10., 10.]]]);
        faces["faces"][0]["surface_type"] = json!("cylinder");
        assert!(planar_cad_faces(&faces, &edges).is_none());
        faces["faces"].as_array_mut().unwrap().remove(0);
        assert!(planar_cad_faces(&faces, &edges).is_none());
        let error = plugin_error_message(&cad_section_error(
            1,
            0.,
            "Open endpoint has no partner within 0.01 mm",
        ));
        assert!(
            error.contains("R-1 at 0.000°")
                && error.contains("angle is unchanged")
                && error.contains("closed")
        );
    }

    #[test]
    fn exact_cad_section_welds_imported_dodecahedron_endpoints() {
        let raw: Vec<Value> =
            serde_json::from_str(include_str!("../tests/radial-dodecahedron.topology")).unwrap();
        let faces = planar_cad_faces(&raw[0], &raw[1]).unwrap();
        let config = Config::new(&json!({"radial_count":4}), 3.).unwrap();
        for i in 1..=4 {
            let edges = planar_cad_section(&faces, config.family(i), 0.).unwrap();
            let rings = sheet_export::cut_rings(edges).unwrap();
            assert_eq!(rings.len(), 1);
            assert_eq!(rings[0].len(), 6);
            assert!(rings[0].iter().any(|p| p[1] > 249.999));
            assert!(rings[0].iter().any(|p| p[1] < -249.999));
        }
    }

    #[test]
    fn radial_clipping_keeps_islands_and_opens_a_cut_hole() {
        let c = vec![
            [-4., -4.],
            [4., -4.],
            [4., -2.],
            [-2., -2.],
            [-2., 2.],
            [4., 2.],
            [4., 4.],
            [-4., 4.],
        ];
        let clipped = half_section(&closed_edges(&[c]), 0.).unwrap();
        assert_eq!(clipped.len(), 2);
        assert!(clipped.iter().flatten().all(|p| p[0] >= 0.));
        let outside = vec![[-4., -4.], [4., -4.], [4., 4.], [-4., 4.]];
        let hole = vec![[-1., -1.], [2., -1.], [2., 1.], [-1., 1.]];
        let edges = closed_edges(&[outside, hole]);
        assert_eq!(half_section(&edges, -2.).unwrap().len(), 2);
        assert_eq!(half_section(&edges, 0.).unwrap()[0].len(), 8);
        assert!(axis_crosses(&edges, 0.));
        assert!(!axis_crosses(&edges, 4.));
    }

    #[test]
    fn radial_angles_and_clearance_preserve_exclusions() {
        let config =
            Config::new(&json!({"radial_axis_x_mm":10,"radial_exclusions":"8"}), 3.).unwrap();
        assert_eq!(config.axis, [10., 0., 0.]);
        assert_eq!(config.angle(8), 315.);
        assert_eq!(config.family(1).axes.0, [1., 0., 0.]);
        assert_eq!(config.family(5).axes.0, [-1., 0., 0.]);
        assert!(config.clearance > 1.5 / (22.5_f64.to_radians().tan()));
        assert_eq!(config.settings(&[])["ribs"][7]["status"], "excluded");
        assert!(Config::new(&json!({"radial_count":2,"radial_exclusions":"1-2"}), 3.).is_err());
    }
}
