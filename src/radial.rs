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
            read_edges(
                source,
                &format!("{name} Section"),
                frame,
                offset,
                repair_limit,
                i,
            )
            .map_err(|error| {
                invalid(
                    "section",
                    format!("R-{i}: {}", plugin_error_message(&error)),
                )
            })?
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
