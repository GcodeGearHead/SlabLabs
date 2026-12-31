use super::*;

pub(super) const EPSILON: f64 = 1e-6;
const EDGE_OVERRUN_MM: f64 = 0.02;

#[derive(Clone, Copy)]
pub(super) struct Family {
    pub normal: [f64; 3],
    pub axes: ([f64; 3], [f64; 3]),
}

pub(super) struct JointGeometry {
    line: [f64; 3],
    across: [[f64; 3]; 2],
    pub width: f64,
    fit_deficit: f64,
}

pub(super) fn projected_span(thickness: f64, cos: f64, sin: f64) -> f64 {
    let half = thickness / (2. * sin.abs());
    let shift = half * cos.abs();
    let low = (-half - shift).min(-thickness / 2.);
    let high = (half + shift).max(thickness / 2.);
    high - low
}

impl JointGeometry {
    pub fn new(
        a: Family,
        b: Family,
        thickness: f64,
        kerf: f64,
        fit: f64,
    ) -> Result<Option<Self>, PluginError> {
        let intersection = cross(a.normal, b.normal);
        let sin = dot(intersection, intersection).sqrt();
        if parallel_normals(sin) {
            return Ok(None);
        }
        let line = intersection.map(|value| value / sin);
        let cos = dot(a.normal, b.normal).abs();
        // Clear the other plate at both faces of this plate. The span includes
        // the lateral shift across this plate's thickness at an oblique angle.
        let width = projected_span(thickness, cos, sin) + fit;
        if !width.is_finite() || width - kerf <= EPSILON {
            return Err(invalid(
                "fit_tolerance_mm",
                "the angle-adjusted slot width plus fit tolerance minus kerf must be positive",
            ));
        }
        Ok(Some(Self {
            line,
            across: [cross(line, a.normal), cross(b.normal, line)],
            width,
            fit_deficit: (-fit).max(0.0),
        }))
    }
}

#[derive(Clone, Copy)]
pub(super) struct CountClearance {
    pub edge: f64,
    pub pitch: f64,
}

pub(super) fn count_clearance(
    params: &Value,
    distribution: &str,
    thickness: f64,
) -> Result<CountClearance, PluginError> {
    let standard = CountClearance {
        edge: thickness / 2.,
        pitch: thickness,
    };
    if params[distribution] != "count" || params["set2_enabled"] != true {
        return Ok(standard);
    }
    let a = slice_direction(params)?;
    let b = slice_direction_2(params)?;
    let line = cross(a, b);
    let sin = dot(line, line).sqrt();
    if parallel_normals(sin) {
        return Ok(standard);
    }
    let width =
        projected_span(thickness, dot(a, b).abs(), sin) + number(params, "fit_tolerance_mm", 0.)?;
    let wall = material_wall_minimum(params, thickness)?;
    let relief = CncTool::from_params(params)?.map_or(0., CncTool::relief_reach);
    Ok(CountClearance {
        edge: standard
            .edge
            .max(sin * (width / 2. + wall + relief) + LINEAR_MM),
        pitch: thickness.max(sin * (width + wall + 2. * relief) + LINEAR_MM),
    })
}

struct Island {
    edges: Vec<BoundarySegment>,
    targets: Vec<String>,
}

fn projected_island(
    island: &SliceIsland,
    family: Family,
    line: [f64; 3],
    across: [f64; 3],
    chord: Option<f64>,
) -> Result<Island, PluginError> {
    let coordinates =
        [line, across].map(|axis| [dot(axis, family.axes.0), dot(axis, family.axes.1)]);
    let project = |p: [f64; 2]| coordinates.map(|v| p[0] * v[0] + p[1] * v[1]);
    let edges = boundary_segments_with_chord(&island.profile.entities, chord)?;
    let edges = if chord.is_some() {
        radial::closed_edges(
            &sheet_export::cut_rings(edges)
                .map_err(|why| invalid("section", format!("Invalid mating profile: {why}")))?,
        )
    } else {
        edges
    };
    let edges = edges
        .into_iter()
        .map(|edge| BoundarySegment {
            a: project(edge.a),
            b: project(edge.b),
        })
        .collect();
    Ok(Island {
        edges,
        targets: island.names.clone(),
    })
}

fn profiles(
    slices: &[SliceBody],
    family: Family,
    line: [f64; 3],
    across: [f64; 3],
) -> Result<Vec<Vec<Island>>, PluginError> {
    slices
        .iter()
        .map(|slice| {
            slice
                .islands
                .iter()
                .map(|island| projected_island(island, family, line, across, None))
                .collect()
        })
        .collect()
}

fn material_intervals(edges: &[BoundarySegment], across: f64) -> Vec<[f64; 2]> {
    let mut hits = Vec::new();
    for edge in edges {
        if (edge.a[1] > across) != (edge.b[1] > across) {
            let fraction = (across - edge.a[1]) / (edge.b[1] - edge.a[1]);
            hits.push(edge.a[0] + fraction * (edge.b[0] - edge.a[0]));
        }
    }
    hits.sort_unstable_by(f64::total_cmp);
    hits.chunks_exact(2)
        .filter_map(|pair| (pair[1] - pair[0] > EPSILON).then_some([pair[0], pair[1]]))
        .collect()
}

pub(super) fn band_limits(edges: &[BoundarySegment], across: f64, half_width: f64) -> [f64; 2] {
    let low = across - half_width;
    let high = across + half_width;
    let mut limits = [f64::INFINITY, f64::NEG_INFINITY];
    for edge in edges {
        let delta = edge.b[1] - edge.a[1];
        let (start, end) = if delta.abs() < EPSILON {
            if edge.a[1] < low || edge.a[1] > high {
                continue;
            }
            (0.0, 1.0)
        } else {
            let t0 = (low - edge.a[1]) / delta;
            let t1 = (high - edge.a[1]) / delta;
            (t0.min(t1).max(0.0), t0.max(t1).min(1.0))
        };
        if start <= end {
            let x = edge.a[0] + start * (edge.b[0] - edge.a[0]);
            let y = edge.a[0] + end * (edge.b[0] - edge.a[0]);
            limits[0] = limits[0].min(x.min(y));
            limits[1] = limits[1].max(x.max(y));
        }
    }
    limits
}

struct SharedRun {
    limits: [f64; 2],
    islands: [usize; 2],
}

fn shared_runs(islands: [&[Island]; 2], centers: [f64; 2]) -> Vec<SharedRun> {
    let intervals = |set: usize| {
        let mut runs = Vec::new();
        for (index, island) in islands[set].iter().enumerate() {
            runs.extend(
                material_intervals(&island.edges, centers[set])
                    .into_iter()
                    .map(|limits| (limits, index)),
            );
        }
        runs.sort_unstable_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        runs
    };
    let a = intervals(0);
    let b = intervals(1);
    let (mut i, mut j) = (0, 0);
    let mut shared = Vec::new();
    while let (Some((left, island_a)), Some((right, island_b))) = (a.get(i), b.get(j)) {
        let low = left[0].max(right[0]);
        let high = left[1].min(right[1]);
        if high - low > EPSILON {
            shared.push(SharedRun {
                limits: [low, high],
                islands: [*island_a, *island_b],
            });
        }
        if left[1] <= right[1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    shared
}

fn mating_pairs(runs: Vec<SharedRun>) -> std::collections::BTreeMap<[usize; 2], Vec<SharedRun>> {
    let mut pairs = std::collections::BTreeMap::<[usize; 2], Vec<SharedRun>>::new();
    for run in runs {
        pairs.entry(run.islands).or_default().push(run);
    }
    pairs
}

fn balanced_split(runs: &[SharedRun]) -> Option<f64> {
    let mut remaining = runs
        .iter()
        .map(|run| run.limits[1] - run.limits[0])
        .sum::<f64>()
        / 2.0;
    for run in runs {
        let length = run.limits[1] - run.limits[0];
        if remaining <= length {
            return Some(run.limits[0] + remaining);
        }
        remaining -= length;
    }
    None
}

struct Slot {
    island: usize,
    joint: usize,
    cut_from_low: bool,
    cut: [[f64; 2]; 2],
    // The part left on the centerline is what engages the mating notch.
    retained: [f64; 2],
    points: [[f64; 2]; 4],
    targets: Vec<String>,
}

#[derive(Clone, Copy)]
pub(super) struct CncTool {
    diameter: f64,
    dogbones: bool,
}

impl CncTool {
    pub(super) fn relief_reach(self) -> f64 {
        if self.dogbones {
            self.radius() - self.corner_offset()
        } else {
            0.
        }
    }

    pub fn from_params(p: &Value) -> Result<Option<Self>, PluginError> {
        if !profiles::cnc_active(p) {
            return Ok(None);
        }
        let diameter = number(p, "cnc_bit_diameter_mm", 0.)?;
        if diameter <= 0. {
            return Err(invalid(
                "cnc_bit_diameter_mm",
                "Enter a CNC bit diameter greater than zero under Manufacturing.",
            ));
        }
        Ok(Some(Self {
            diameter,
            dogbones: p["cnc_dogbones"] != false,
        }))
    }

    pub fn check_width(self, id: &str, width: f64) -> Result<(), PluginError> {
        if width + LINEAR_MM < self.diameter {
            return Err(invalid(
                "cnc_bit_diameter_mm",
                format!(
                    "{id}: slot is {width:.3} mm wide, narrower than the {:.3} mm CNC bit. Choose a smaller bit or adjust the joint.",
                    self.diameter
                ),
            ));
        }
        Ok(())
    }

    pub fn summary(self, joints: usize) -> Value {
        json!({"bit_diameter_mm":self.diameter,"dogbone_reliefs":if self.dogbones {4*joints} else {0}})
    }

    fn radius(self) -> f64 {
        // A little clearance lets CAM offset the finished relief around the bit.
        self.diameter / 2. + 0.02
    }

    fn corner_offset(self) -> f64 {
        self.diameter * std::f64::consts::FRAC_1_SQRT_2 / 2.
    }

    fn centers(self, points: [[f64; 2]; 4]) -> [[f64; 2]; 2] {
        let toward = |a: [f64; 2], b: [f64; 2]| {
            let length = distance2(a, b).sqrt();
            std::array::from_fn::<_, 2, _>(|i| (b[i] - a[i]) / length)
        };
        [[1, 0, 2], [2, 3, 1]].map(|[root, mouth, opposite]| {
            let along = toward(points[root], points[mouth]);
            let across = toward(points[root], points[opposite]);
            let offset = self.corner_offset();
            std::array::from_fn(|i| points[root][i] + offset * (along[i] + across[i]))
        })
    }

    fn validate_slots<'a>(
        self,
        slice: &SliceBody,
        slots: impl IntoIterator<Item = (String, &'a Slot)>,
        wall: f64,
    ) -> Result<(), PluginError> {
        let mut walls = BTreeMap::<usize, Vec<BoundarySegment>>::new();
        let mut prior = Vec::<(usize, String, [[f64; 2]; 2], [BoundarySegment; 4])>::new();
        let minimum = self.radius() + wall;
        let is_inside = |point: [f64; 2], edges: &[BoundarySegment]| {
            material_intervals(edges, point[1])
                .iter()
                .any(|[lo, hi]| *lo < point[0] && point[0] < *hi)
        };
        let is_close = |point, edges: &[BoundarySegment]| {
            edges
                .iter()
                .any(|edge| point_segment_distance2(point, edge) < minimum.powi(2))
        };
        for (id, slot) in slots {
            self.check_width(&id, slot.cut[1][1] - slot.cut[1][0])?;
            if !self.dogbones {
                continue;
            }
            if let Entry::Vacant(entry) = walls.entry(slot.island) {
                let edges = boundary_segments_with_chord(
                    &slice.islands[slot.island].profile.entities,
                    Some(LINEAR_MM),
                )?;
                entry.insert(edges);
            }
            let boundary = &walls[&slot.island];
            let centers = self.centers(slot.points);
            if centers
                .iter()
                .any(|&center| !is_inside(center, boundary) || is_close(center, boundary))
            {
                return Err(invalid(
                    "cnc_dogbones",
                    format!(
                        "{id}: dogbone relief leaves less than {wall:.3} mm of material at the slot root. Use a smaller bit or change the slice placement."
                    ),
                ));
            }
            let edges = std::array::from_fn(|i| BoundarySegment {
                a: slot.points[i],
                b: slot.points[(i + 1) % 4],
            });
            for (_, other, other_centers, other_edges) in prior
                .iter()
                .filter(|(island, _, _, _)| *island == slot.island)
            {
                let cuts_into = |center, outline: &[BoundarySegment]| {
                    is_inside(center, outline) || is_close(center, outline)
                };
                if centers.iter().any(|&center| {
                    cuts_into(center, other_edges)
                        || other_centers
                            .iter()
                            .any(|&p| distance2(center, p) < (minimum + self.radius()).powi(2))
                }) || other_centers
                    .iter()
                    .any(|&center| cuts_into(center, &edges))
                {
                    return Err(invalid(
                        "cnc_dogbones",
                        format!(
                            "{id}: dogbone relief leaves less than {wall:.3} mm of material beside {other}. Use a smaller bit or change the slice spacing."
                        ),
                    ));
                }
            }
            prior.push((slot.island, id, centers, edges));
        }
        Ok(())
    }
}

fn slot(
    island: &Island,
    family: Family,
    joint: &JointGeometry,
    set: usize,
    center: f64,
    mid: f64,
    cut_from_low: bool,
    retained: [f64; 2],
    island_index: usize,
    joint_index: usize,
) -> Slot {
    let half_width = joint.width / 2.0;
    let limits = band_limits(&island.edges, center, half_width);
    let entry = if cut_from_low {
        limits[0] - EDGE_OVERRUN_MM
    } else {
        limits[1] + EDGE_OVERRUN_MM
    };
    let project = |along, across| {
        [family.axes.0, family.axes.1]
            .map(|axis| along * dot(joint.line, axis) + across * dot(joint.across[set], axis))
    };
    Slot {
        island: island_index,
        joint: joint_index,
        cut_from_low,
        cut: [
            [entry.min(mid), entry.max(mid)],
            [center - half_width, center + half_width],
        ],
        retained,
        points: [
            project(entry, center - half_width),
            project(mid, center - half_width),
            project(mid, center + half_width),
            project(entry, center + half_width),
        ],
        targets: island.targets.clone(),
    }
}

fn clears_retained_stock(cut: &Slot, other: &Slot) -> bool {
    cut.island != other.island
        || other.cut[1][1] < cut.cut[1][0] - EPSILON
        || other.cut[1][0] > cut.cut[1][1] + EPSILON
        || [other.cut[0], other.retained]
            .iter()
            .all(|span| cut.cut[0][1] < span[0] - EPSILON || cut.cut[0][0] > span[1] + EPSILON)
}

fn has_slot_walls(island: &Island, slot: &Slot, mid: f64) -> bool {
    // At the end of a usable slot, stock must surround its full width.
    // A cut wider than a small island would otherwise sever it.
    [slot.cut[1][0] - EPSILON, slot.cut[1][1] + EPSILON]
        .into_iter()
        .all(|side| {
            material_intervals(&island.edges, side)
                .iter()
                .any(|span| span[0] + EPSILON < mid && mid < span[1] - EPSILON)
        })
}

fn stock_stays_connected(island: &Island, cuts: &[&Slot]) -> bool {
    // Sweep across the stock. Between boundary vertices, slot edges and
    // slot/boundary intersections, each remaining material span is continuous.
    let mut levels = Vec::new();
    for edge in &island.edges {
        levels.push(edge.a[1]);
        levels.push(edge.b[1]);
        let dx = edge.b[0] - edge.a[0];
        if dx.abs() > EPSILON {
            for cut in cuts {
                for x in cut.cut[0] {
                    let t = (x - edge.a[0]) / dx;
                    if t > 0.0 && t < 1.0 {
                        levels.push(edge.a[1] + t * (edge.b[1] - edge.a[1]));
                    }
                }
            }
        }
    }
    levels.extend(cuts.iter().flat_map(|slot| slot.cut[1]));
    levels.sort_unstable_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= EPSILON);

    let spans_at = |y| {
        let mut spans = material_intervals(&island.edges, y);
        for slot in cuts {
            if slot.cut[1][0] < y && y < slot.cut[1][1] {
                let [left, right] = slot.cut[0];
                spans = spans
                    .into_iter()
                    .flat_map(|[lo, hi]| {
                        [[lo, hi.min(left)], [lo.max(right), hi]]
                            .into_iter()
                            .filter(|[a, b]| b - a > EPSILON)
                    })
                    .collect();
            }
        }
        spans
    };
    fn root(parents: &mut [usize], mut part: usize) -> usize {
        while parents[part] != part {
            parents[part] = parents[parents[part]];
            part = parents[part];
        }
        part
    }

    let mut parents = Vec::new();
    let mut previous: Vec<[f64; 2]> = Vec::new();
    let mut previous_start = 0;
    for band in levels.windows(2) {
        let inset = (band[1] - band[0]) * 1e-7;
        let mut bottom = spans_at(band[0] + inset);
        let mut top = spans_at(band[1] - inset);
        if bottom.len() != top.len() {
            // A span can taper below the numeric resolution at a vertex.
            bottom = spans_at((band[0] + band[1]) / 2.0);
            top = bottom.clone();
        }
        let start = parents.len();
        for (index, span) in bottom.iter().enumerate() {
            parents.push(start + index);
            for (other, prior) in previous.iter().enumerate() {
                if span[1].min(prior[1]) - span[0].max(prior[0]) > EPSILON {
                    let group = root(&mut parents, previous_start + other);
                    let current = root(&mut parents, start + index);
                    parents[group] = current;
                }
            }
        }
        previous = top;
        previous_start = start;
    }
    !parents.is_empty()
        && (1..parents.len()).all(|part| root(&mut parents, part) == root(&mut parents, 0))
}

type PlannedJoint = ([usize; 2], [usize; 2], [bool; 2]);

fn plan_slots(
    sets: [&[SliceBody]; 2],
    profiles: &[Vec<Vec<Island>>; 2],
    families: [Family; 2],
    geometry: &JointGeometry,
    verify_stock: bool,
) -> ([Vec<Vec<Slot>>; 2], Report, Vec<PlannedJoint>) {
    let sin = dot(families[1].normal, geometry.across[0]);
    let cos = dot(families[0].normal, families[1].normal);
    let mut candidates = Vec::new();
    for (a, slice_a) in sets[0].iter().enumerate() {
        for (b, slice_b) in sets[1].iter().enumerate() {
            let centers = [
                (slice_b.plane_offset_mm - cos * slice_a.plane_offset_mm) / sin,
                (slice_a.plane_offset_mm - cos * slice_b.plane_offset_mm) / sin,
            ];
            let islands = [profiles[0][a].as_slice(), profiles[1][b].as_slice()];
            for (pair, runs) in mating_pairs(shared_runs(islands, centers)) {
                candidates.push(([a, b], pair, centers, runs));
            }
        }
    }

    // Give islands with few mating options first choice of non-conflicting cuts.
    let mut options = profiles.each_ref().map(|slices| {
        slices
            .iter()
            .map(|islands| vec![0usize; islands.len()])
            .collect::<Vec<_>>()
    });
    for (slices, pair, _, _) in &candidates {
        for set in 0..2 {
            options[set][slices[set]][pair[set]] += 1;
        }
    }
    candidates.sort_by_key(|(slices, pair, _, _)| {
        let counts = std::array::from_fn::<_, 2, _>(|set| options[set][slices[set]][pair[set]]);
        (
            counts[0].min(counts[1]),
            counts[0].max(counts[1]),
            *slices,
            *pair,
        )
    });

    let plan_orientation = |reverse: bool, independent_set: Option<usize>| {
        let mut slots: [Vec<Vec<Slot>>; 2] =
            std::array::from_fn(|set| (0..sets[set].len()).map(|_| Vec::new()).collect());
        let mut report = Report::default();
        let mut joints = Vec::new();
        let mut rejected_length = 0.0;
        let mut island_directions = std::collections::BTreeMap::new();
        for (slices, pair, centers, runs) in &candidates {
            let (slices, pair, centers) = (*slices, *pair, *centers);
            let Some(mid) = balanced_split(runs) else {
                continue;
            };
            let plan = |reverse| {
                let proposals = std::array::from_fn::<_, 2, _>(|set| {
                    let island = &profiles[set][slices[set]][pair[set]];
                    let cut_from_low = (set == 0) != reverse;
                    let retained = if cut_from_low {
                        [mid, runs.last().unwrap().limits[1]]
                    } else {
                        [runs[0].limits[0], mid]
                    };
                    slot(
                        island,
                        families[set],
                        geometry,
                        set,
                        centers[set],
                        mid,
                        cut_from_low,
                        retained,
                        pair[set],
                        joints.len(),
                    )
                });
                for (set, proposal) in proposals.iter().enumerate() {
                    let island = &profiles[set][slices[set]][pair[set]];
                    let earlier = &slots[set][slices[set]];
                    if !has_slot_walls(island, proposal, mid) {
                        return Err("insufficient stock at slot walls");
                    }
                    if !earlier.iter().all(|other| {
                        clears_retained_stock(proposal, other)
                            && clears_retained_stock(other, proposal)
                    }) {
                        return Err("slot interferes with another joint");
                    }
                    if verify_stock
                        && !stock_stays_connected(
                            island,
                            &earlier
                                .iter()
                                .filter(|other| other.island == proposal.island)
                                .chain(std::iter::once(proposal))
                                .collect::<Vec<_>>(),
                        )
                    {
                        return Err("slot would split the part");
                    }
                }
                Ok(proposals)
            };
            // Disconnected bodies in one section can enter the assembly from
            // different sides. Keep all slots of any one such body aligned.
            let independent_body = independent_set
                .filter(|&set| sets[set][slices[set]].body_names.len() > 1)
                .and_then(|set| profiles[set][slices[set]][pair[set]].targets.first());
            let chosen = independent_body.and_then(|body| island_directions.get(body).copied());
            let first = chosen.unwrap_or(reverse);
            let plan = plan(first).map(|slots| (slots, first)).or_else(|reason| {
                if independent_body.is_some() && chosen.is_none() {
                    plan(!first).map(|slots| (slots, !first))
                } else {
                    Err(reason)
                }
            });
            let proposals = match plan {
                Ok((proposals, reversed)) => {
                    if let Some(body) = independent_body {
                        island_directions.insert(body.clone(), reversed);
                    }
                    proposals
                }
                Err(reason) => {
                    rejected_length += runs
                        .iter()
                        .map(|run| run.limits[1] - run.limits[0])
                        .sum::<f64>();
                    report
                        .rejected
                        .push(crossing_issue(sets, profiles, slices, pair, reason));
                    continue;
                }
            };
            joints.push((slices, pair, [false; 2]));
            for (set, proposal) in proposals.into_iter().enumerate() {
                slots[set][slices[set]].push(proposal);
            }
        }
        (slots, report, joints, rejected_length)
    };

    let mut best = plan_orientation(false, None);
    for (reverse, independent) in [
        (true, None),
        (false, Some(1)),
        (true, Some(1)),
        (false, Some(0)),
        (true, Some(0)),
    ] {
        if best.1.rejected.is_empty() {
            break;
        }
        if independent.is_some_and(|set| sets[set].iter().all(|slice| slice.body_names.len() < 2)) {
            continue;
        }
        let alternate = plan_orientation(reverse, independent);
        if alternate.3 + EPSILON < best.3 {
            best = alternate;
        }
    }
    let (slots, report, joints, _) = best;
    (slots, report, joints)
}

#[derive(Default)]
pub(super) struct Report {
    pub connections: Vec<assembly::Connection>,
    pub joints: usize,
    pub joint_ids: Vec<String>,
    pub inspection_joints: Vec<Value>,
    pub unjoined: Vec<(String, Vec<String>)>,
    pub disconnected: Vec<(String, String)>,
    pub weak_parts: Vec<Value>,
    pub rejected: Vec<Value>,
    pub interferences: Vec<Value>,
    pub unchecked_crossings: u64,
    pub unchecked_bodies: Vec<String>,
}

impl Report {
    pub fn has_errors(&self) -> bool {
        !self.unjoined.is_empty()
            || !self.disconnected.is_empty()
            || !self.rejected.is_empty()
            || !self.interferences.is_empty()
            || self.unchecked_crossings > 0
    }

    fn dialog_hint(&self) -> String {
        let show_parts = |parts: &[&str]| {
            let shown = parts
                .iter()
                .copied()
                .take(12)
                .collect::<Vec<_>>()
                .join(", ");
            if parts.len() > 12 {
                format!("{shown} and {} more", parts.len() - 12)
            } else {
                shown
            }
        };
        let mut lines = Vec::new();
        if !self.unjoined.is_empty() {
            let parts = self
                .unjoined
                .iter()
                .map(|(part, _)| part.as_str())
                .collect::<Vec<_>>();
            lines.push(format!("Error: no joint on {}.", show_parts(&parts)));
        }
        if !self.disconnected.is_empty() {
            let parts = self
                .disconnected
                .iter()
                .map(|(part, _)| part.as_str())
                .collect::<Vec<_>>();
            lines.push(format!(
                "Error: separate assembly at {}.",
                show_parts(&parts)
            ));
        }
        for issue in self.rejected.iter().take(4) {
            let name = |set: usize| issue["parts"][set].as_str().unwrap_or("unknown part");
            lines.push(format!(
                "Error: {} / {}: {}.",
                name(0),
                name(1),
                issue["reason"].as_str().unwrap_or("unverified cut")
            ));
        }
        if self.rejected.len() > 4 {
            lines.push(format!("{} more crossing errors.", self.rejected.len() - 4));
        }
        let mut widths = std::collections::BTreeMap::<_, Vec<_>>::new();
        for web in &self.weak_parts {
            widths
                .entry(weak_wall_detail(web))
                .or_default()
                .push(web["part"].as_str().unwrap_or("unknown part"));
        }
        let mut shown = 0;
        for (detail, parts) in widths.iter().take(3) {
            shown += parts.len();
            lines.push(format!("Warning: {}: {detail}.", show_parts(parts)));
        }
        if self.weak_parts.len() > shown {
            lines.push(format!(
                "{} more weak-stock warnings.",
                self.weak_parts.len() - shown
            ));
        }
        if lines.is_empty() {
            lines.push(format!(
                "{} planned joints passed the section checks.",
                self.joints
            ));
        }
        if self.has_errors() {
            lines.push("Adjust spacing or direction. Run verifies the solids and preserves the model for review.".into());
        } else {
            if !self.weak_parts.is_empty() {
                lines.push(
                    "Increase the material beside the slot or change the slice spacing.".into(),
                );
            }
            lines.push("Run checks for split stock and solid interference.".into());
        }
        let mut hint = format!("Estimate: {}", lines.join(" "));
        if hint.len() > 1024 {
            let end = hint.floor_char_boundary(1000);
            hint.truncate(end);
            hint.push_str(" See Messages after Run.");
        }
        hint
    }
}

pub(super) fn weak_wall_detail(web: &Value) -> String {
    let joints = web["joint_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" and ");
    let reason = web["reason"].as_str().unwrap_or("thin web");
    let width = web["width_mm"].as_f64().unwrap_or(0.0);
    let minimum = web["minimum_mm"].as_f64().unwrap_or(0.0);
    let location = if reason == "thin slot wall" {
        "slot root at"
    } else {
        "at"
    };
    format!("{reason}, {location} {joints}, {width:.3} mm (minimum {minimum:.3} mm)")
}

pub(super) fn dialog_checks(
    params: &Value,
    body: &Value,
    [min, max]: [[f64; 3]; 2],
    thickness: f64,
) -> Option<(String, Vec<Value>)> {
    let directions = [
        slice_direction(params).ok()?,
        slice_direction_2(params).ok()?,
    ];
    let axes = [
        number(params, "rotation_z_deg", 90.0).ok()?,
        number(params, "set2_rotation_z_deg", 0.0).ok()?,
    ];
    let families = std::array::from_fn(|set| Family {
        normal: directions[set],
        axes: plane_axes(directions[set], axes[set]),
    });
    let kerf = path_kerf(params).ok()?;
    let fit = number(params, "fit_tolerance_mm", 0.0).ok()?;
    let geometry = match JointGeometry::new(families[0], families[1], thickness, kerf, fit) {
        Ok(Some(geometry)) => geometry,
        Ok(None) => return Some(("Error: parallel slice directions make no interlocking slots. Change Slice Direction 2.".into(), Vec::new())),
        Err(_) => return Some(("Error: the angle-adjusted slot width, fit tolerance and kerf leave no usable slot.".into(), Vec::new())),
    };
    if params["hollow_model"].as_bool().unwrap_or(false) {
        return Some((
            "Run checks joints on the hollowed shape and keeps the model for review.".into(),
            Vec::new(),
        ));
    }
    let pos = |set, mode, spacing, count| {
        slice_positions(
            params,
            min,
            max,
            directions[set],
            mode,
            spacing,
            count,
            thickness,
        )
        .ok()
        .map(|(positions, _, _)| positions)
    };
    let offsets = [
        pos(0, "distribution", "spacing_mm", "slice_count")?,
        pos(
            1,
            "set2_distribution",
            "set2_spacing_mm",
            "set2_slice_count",
        )?,
    ];
    let omitted = [
        parse_slice_omissions(params, "omit_slices_a", offsets[0].len()).ok()?,
        parse_slice_omissions(params, "omit_slices_b", offsets[1].len()).ok()?,
    ];
    // Field hooks have a much smaller fuel limit than a preview or Run.
    let [a, b] = [0, 1].map(|set| offsets[set].len() - omitted[set].len());
    if a == 0 || b == 0 {
        return Some((
            "Error: retain at least one slice in each set.".into(),
            Vec::new(),
        ));
    }
    if a * b > 180 {
        return None;
    }
    let mesh = dialog_mesh(params, body, a + b)?;
    let [a, b] = [0, 1].map(|set| {
        offsets[set]
            .iter()
            .enumerate()
            .filter(|(index, _)| !omitted[set].contains(&(index + 1)))
            .map(|(index, &offset)| {
                mesh_check_slice(&mesh, families[set], ['A', 'B'][set], index + 1, offset)
            })
            .collect::<Option<Vec<_>>>()
    });
    let [a, b] = [a?, b?];
    if a.is_empty() || b.is_empty() {
        return Some(("Error: both sets need a usable section.".into(), Vec::new()));
    }
    let sets = [a.as_slice(), b.as_slice()];
    // A single section can split into many islands. Reserve dialog fuel for the profile selectors.
    let [left, right] = sets.map(|set| set.iter().map(|slice| slice.islands.len()).sum::<usize>());
    if left.saturating_mul(right) > 36 {
        return None;
    }
    let profiles = [
        profiles(sets[0], families[0], geometry.line, geometry.across[0]).ok()?,
        profiles(sets[1], families[1], geometry.line, geometry.across[1]).ok()?,
    ];
    let (slots, mut report, joints) = plan_slots(sets, &profiles, families, &geometry, false);
    let ids: Vec<_> = joints
        .iter()
        .map(|&(slices, pair, _)| joint_parts(sets, slices, pair).join("/"))
        .collect();
    let planned_pairs = joints
        .iter()
        .flat_map(|(slices, pair, _)| {
            let a = &profiles[0][slices[0]][pair[0]].targets;
            let b = &profiles[1][slices[1]][pair[1]].targets;
            a.iter()
                .flat_map(move |a| b.iter().map(move |b| (a.as_str(), b.as_str())))
        })
        .collect();
    report.joints = joints.len();
    let minimum = material_wall_minimum(params, thickness).ok()?;
    let webs = weak_webs(&slots, &profiles, minimum);
    summarize_parts(sets, &planned_pairs, webs, &ids, &mut report);
    let planned = joints
        .iter()
        .map(|&(slices, pair, _)| {
            let mut row = crossing_issue(sets, &profiles, slices, pair, "");
            row["status"] = json!("estimated");
            row
        })
        .collect();
    Some((
        report.dialog_hint(),
        inspection_rows(planned, &report.rejected, fit),
    ))
}

pub(super) fn dialog_mesh(params: &Value, body: &Value, count: usize) -> Option<MeshGeometry> {
    let source = body["name"].as_str()?;
    let raw = commands::run(
        "model.mesh",
        &json!({"body":source,"tolerance":0.30}).to_string(),
    )
    .ok()?;
    if raw.len() > 70_000 {
        return None;
    }
    let mesh: Value = serde_json::from_str(&raw).ok()?;
    if count * mesh["triangles"].as_array()?.len() > 6_000 {
        return None;
    }
    let components = run_json("component.list", json!({"bodies":true,"compact":false})).ok()?;
    let (source_min, source_max) = bbox(body).ok()?;
    let mut mesh = mesh_geometry(&mesh, &components, source_min, source_max).ok()?;
    if let Some(scale) = size_factors(params, body).ok()? {
        let center = bbox_center(source_min, source_max);
        for point in &mut mesh.positions {
            for axis in 0..3 {
                point[axis] = center[axis] + (point[axis] - center[axis]) * scale[axis];
            }
        }
    }
    Some(mesh)
}

pub(super) fn stack_hint(
    params: &Value,
    body: &Value,
    [min, max]: [[f64; 3]; 2],
    thickness: f64,
) -> Option<String> {
    if params["hollow_model"] == true {
        return None;
    }
    let normal = slice_direction(params).ok()?;
    let family = Family {
        normal,
        axes: plane_axes(normal, number(params, "rotation_z_deg", 90.).ok()?),
    };
    let (offsets, _, _) = slice_positions(
        params,
        min,
        max,
        normal,
        "distribution",
        "spacing_mm",
        "slice_count",
        thickness,
    )
    .ok()?;
    let omit = parse_slice_omissions(params, "omit_slices_a", offsets.len()).ok()?;
    // Bound the extra overlap checks within the dialog hook fuel limit.
    if offsets.len() > 4 {
        return None;
    }
    let mesh = dialog_mesh(params, body, offsets.len())?;
    let mut slices = Vec::new();
    let mut thin = Vec::new();
    for (index, offset) in offsets.into_iter().enumerate() {
        if omit.contains(&(index + 1)) {
            continue;
        }
        let mut slice = mesh_check_slice(&mesh, family, 'A', index + 1, offset)?;
        order_stack_islands(&mut slice.islands);
        if slice.islands.iter().any(|island| {
            part_width(&island.profile).min(part_height(&island.profile)) + 1e-6 < thickness
        }) {
            thin.push(format!("A-{}", index + 1));
        }
        slices.push(slice);
    }
    let unsupported = unsupported_assembly_islands(&slices);
    let mut notes = Vec::new();
    if !thin.is_empty() {
        notes.push(format!("Thin sections: {}", thin.join(", ")))
    }
    if !unsupported.is_empty() {
        notes.push(format!(
            "{} may lack material overlap with the preceding retained layer. Change spacing or support these islands during assembly",
            unsupported.join(", ")
        ))
    }
    if notes.is_empty() {
        return None;
    }
    Some(format!("Estimate: {}.", notes.join(". ")))
}

pub(super) fn mesh_check_slice(
    mesh: &MeshGeometry,
    family: Family,
    set: char,
    number: usize,
    offset: f64,
) -> Option<SliceBody> {
    let safe_offset = avoid_mesh_vertex_plane(mesh, family.normal, offset);
    let mut loops = mesh_section_loops(mesh, family.normal, family.axes, safe_offset)?;
    for contour in &mut loops {
        let mut simple = Vec::new();
        for (index, &point) in contour.iter().enumerate() {
            let a = contour[(index + contour.len() - 1) % contour.len()];
            let b = contour[(index + 1) % contour.len()];
            let det = (point[0] - a[0]) * (b[1] - a[1]) - (point[1] - a[1]) * (b[0] - a[0]);
            if det.abs() > EPSILON {
                simple.push(point);
            }
        }
        if simple.len() >= 3 {
            *contour = simple;
        }
    }
    loops.sort_by(|a, b| {
        let first = |points: &[[f64; 2]]| points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        first(a).total_cmp(&first(b))
    });
    let edges: Vec<Vec<_>> = loops
        .iter()
        .map(|points| {
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(&a, &b)| BoundarySegment { a, b })
                .collect()
        })
        .collect();
    let contains = |outer: usize, inner: usize| {
        let [x, y] = loops[inner][0];
        material_intervals(&edges[outer], y)
            .iter()
            .any(|[lo, hi]| *lo < x && x < *hi)
    };
    let depth = (0..loops.len())
        .map(|i| {
            (0..loops.len())
                .filter(|&j| i != j && contains(j, i))
                .count()
        })
        .collect::<Vec<_>>();
    let mut slice = SliceBody {
        slice_number: number,
        offset_mm: offset,
        plane_offset_mm: safe_offset,
        profile: None,
        islands: Vec::new(),
        body_names: Vec::new(),
    };
    for outer in (0..loops.len()).filter(|&i| depth[i] % 2 == 0) {
        let members = (0..loops.len())
            .filter(|&i| i == outer || (depth[i] == depth[outer] + 1 && contains(outer, i)));
        let entities = members
            .map(|i| DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: String::new(),
                pairs: std::iter::once((70, "1".into()))
                    .chain(
                        loops[i]
                            .iter()
                            .flat_map(|[x, y]| [(10, x.to_string()), (20, y.to_string())]),
                    )
                    .collect(),
            })
            .collect();
        let bounds = |axis: usize| {
            loops[outer]
                .iter()
                .map(|p| p[axis])
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                })
        };
        let (min_x, max_x) = bounds(0);
        let (min_y, max_y) = bounds(1);
        let name = format!("{set}-{number}.{}", slice.islands.len() + 1);
        slice.islands.push(SliceIsland {
            names: vec![name.clone()],
            profile: DxfPart {
                slice: number,
                label: name.clone(),
                entities,
                min_x,
                min_y,
                max_x,
                max_y,
            },
        });
        slice.body_names.push(name);
    }
    Some(slice)
}

fn cut_slot_rectangles(
    name: &str,
    family: Family,
    origin: [f64; 3],
    thickness: f64,
    targets: &[String],
    rectangles: impl IntoIterator<Item = [[f64; 2]; 4]>,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<Value, PluginError> {
    let sketch = format!("{name} Profile");
    run_json(
        "sketch.create",
        json!({"plane":{"origin":origin,"x_dir":family.axes.0,
        "y_dir":family.axes.1},"name":sketch}),
    )?;
    let cut = (|| {
        for points in rectangles {
            run_json(
                "sketch.line",
                json!({"points":points,"closed":true,"infer":false}),
            )?;
        }
        run_json(
            "solid.extrude",
            json!({"sketch":sketch,"profiles":"all","distance":thickness + 2.0,
            "direction":"symmetric","operation":"cut","targets":targets,"name":name}),
        )
    })()
    .inspect_err(|_| cancel_sketch())?;
    sketches.push(sketch);
    features.push(name.to_owned());
    Ok(cut)
}

fn cut_planned_slot(
    name: &str,
    family: Family,
    origin: [f64; 3],
    thickness: f64,
    slot: &Slot,
    cnc: Option<CncTool>,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<Value, PluginError> {
    let cut = cut_slot_rectangles(
        name,
        family,
        origin,
        thickness,
        &slot.targets,
        [slot.points],
        sketches,
        features,
    )?;
    if let Some(tool) = cnc.filter(|tool| tool.dogbones) {
        for body in &slot.targets {
            check_perpendicular_cut(&cut, body, name, "cnc_dogbones")?;
        }
        for (i, center) in tool.centers(slot.points).into_iter().enumerate() {
            let name = format!("{name} Dogbone {}", i + 1);
            let sketch = format!("{name} Profile");
            run_json(
                "sketch.create",
                json!({"plane":{"origin":origin,"x_dir":family.axes.0,"y_dir":family.axes.1},"name":sketch}),
            )?;
            let relief = (|| {
                run_json(
                    "sketch.circle.center",
                    json!({"sketch":sketch,"center":center,"diameter":tool.radius()*2.}),
                )?;
                run_json(
                    "solid.extrude",
                    json!({"sketch":sketch,"profiles":"all","distance":thickness+2.,
                        "direction":"symmetric","operation":"cut","targets":slot.targets,"name":name}),
                )
            })().inspect_err(|_| cancel_sketch())?;
            for body in &slot.targets {
                check_perpendicular_cut(&relief, body, &name, "cnc_dogbones")?;
            }
            sketches.push(sketch);
            features.push(name);
        }
    }
    Ok(cut)
}

pub(super) enum PerpendicularPlates<'a> {
    Radial(&'a radial::Config),
    Spline(&'a [curved::Station], Family),
}

fn preview_slot_batch<'a>(
    label: &str,
    field: &str,
    slice: &SliceBody,
    frame: Family,
    thickness: f64,
    slots: impl IntoIterator<Item = &'a Slot>,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<bool, PluginError> {
    let slots: Vec<_> = slots.into_iter().collect();
    let [body] = slice.body_names.as_slice() else {
        return Ok(false);
    };
    if slots.len() < 2
        || slots.iter().any(|slot| slot.targets != slice.body_names)
        || slots.iter().enumerate().any(|(i, slot)| {
            slots[..i]
                .iter()
                .any(|other| slots_overlap(&slot.points, &other.points, 2. * LINEAR_MM))
        })
    {
        return Ok(false);
    }
    // Independent through-cuts on one body use the same plane and depth.
    let name = regeneration::label(format!("{label} Preview Slots"));
    let origin = frame.normal.map(|x| x * slice.plane_offset_mm);
    let outcome = cut_slot_rectangles(
        &name,
        frame,
        origin,
        thickness,
        &slice.body_names,
        slots.iter().map(|slot| slot.points),
        sketches,
        features,
    )?;
    check_perpendicular_cut(&outcome, body, label, field)?;
    Ok(true)
}

pub(super) fn cut_perpendicular_slots(
    ribs: &mut [SliceBody],
    horizontal: &mut [SliceBody],
    mode: PerpendicularPlates<'_>,
    thickness: f64,
    kerf: f64,
    fit: f64,
    wall_minimum: f64,
    cnc: Option<CncTool>,
    preview: bool,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<Vec<assembly::Connection>, PluginError> {
    let width = thickness + fit;
    if width - kerf <= EPSILON {
        return Err(invalid(
            "fit_tolerance_mm",
            "Center-slice slot width plus fit allowance minus kerf must be positive.",
        ));
    }
    let (label_prefix, name_prefix, field, support_frame) = match &mode {
        PerpendicularPlates::Radial(_) => ('R', "Radial", "radial_center_support", radial::CENTER),
        PerpendicularPlates::Spline(_, frame) => ('S', "Spline", "curved_support", *frame),
    };
    let mut plans = Vec::new();
    let mut support_slots = vec![Vec::new(); horizontal.len()];
    for rib in ribs.iter() {
        checkpoint(false)?;
        let id = format!("{label_prefix}-{}", rib.slice_number);
        let [island] = rib.islands.as_slice() else {
            return Err(invalid(
                field,
                format!("{id} needs one connected slice for a single inward approach."),
            ));
        };
        let (frame, line, minimum_root) = match &mode {
            PerpendicularPlates::Radial(config) => {
                let frame = config.family(rib.slice_number);
                (
                    frame,
                    frame.axes.0,
                    Some(dot(config.axis, frame.axes.0) + config.sector_clearance(width)),
                )
            }
            PerpendicularPlates::Spline(stations, _) => {
                let station = stations[rib.slice_number - 1];
                (
                    station.family,
                    station.support_approach.unwrap().map(|x| -x),
                    None,
                )
            }
        };
        let tangent = cross(support_frame.normal, line);
        let geometry = JointGeometry {
            line,
            across: [support_frame.normal, tangent],
            width,
            fit_deficit: 0.,
        };
        let cross_offset = dot(frame.normal, tangent) * rib.plane_offset_mm;
        let projected_rib =
            projected_island(island, frame, line, geometry.across[0], Some(LINEAR_MM))?;
        let mut pairs = Vec::new();
        for (i, plate) in horizontal.iter().enumerate() {
            let support = projected_island(
                &plate.islands[0],
                support_frame,
                line,
                tangent,
                Some(LINEAR_MM),
            )?;
            let joint = format!("{id} / C-{}", plate.slice_number);
            if let Some(tool) = cnc {
                tool.check_width(&joint, width)?;
            }
            let pair = plan_perpendicular_pair(
                &joint,
                field,
                [frame, support_frame],
                &geometry,
                [&projected_rib, &support],
                [plate.plane_offset_mm, cross_offset],
                minimum_root,
                thickness,
                wall_minimum,
            )?;
            if matches!(mode, PerpendicularPlates::Spline(_, _)) {
                if support_slots[i]
                    .iter()
                    .any(|other| slots_overlap(other, &pair[1].points, wall_minimum))
                {
                    return Err(invalid(
                        field,
                        format!(
                            "{joint}: support slots overlap or leave too little stock. Use fewer slices or thinner stock."
                        ),
                    ));
                }
                support_slots[i].push(pair[1].points);
            }
            pairs.push(pair);
        }
        let rib_slots = pairs.iter().map(|pair| &pair[0]).collect::<Vec<_>>();
        if !stock_stays_connected(&projected_rib, &rib_slots) {
            return Err(invalid(
                field,
                format!("{id} would split after cutting all support slots."),
            ));
        }
        plans.push((frame, line, pairs));
    }

    if let Some(tool) = cnc.filter(|tool| tool.dogbones) {
        let label = |rib: &SliceBody, plate: &SliceBody| {
            format!(
                "{label_prefix}-{} / C-{}",
                rib.slice_number, plate.slice_number
            )
        };
        for (rib, (_, _, pairs)) in ribs.iter().zip(&plans) {
            tool.validate_slots(
                rib,
                horizontal
                    .iter()
                    .zip(pairs)
                    .map(|(plate, pair)| (label(rib, plate), &pair[0])),
                wall_minimum,
            )?;
        }
        for (i, plate) in horizontal.iter().enumerate() {
            tool.validate_slots(
                plate,
                ribs.iter()
                    .zip(&plans)
                    .map(|(rib, (_, _, pairs))| (label(rib, plate), &pairs[i][1])),
                wall_minimum,
            )?;
        }
    }

    let batch = preview && cnc.is_none_or(|tool| !tool.dogbones);
    let mut batched_plates = vec![false; horizontal.len()];
    if batch {
        for (index, plate) in horizontal.iter().enumerate() {
            batched_plates[index] = preview_slot_batch(
                &format!("{name_prefix} C-{}", plate.slice_number),
                field,
                plate,
                support_frame,
                thickness,
                plans.iter().map(|(_, _, pairs)| &pairs[index][1]),
                sketches,
                features,
            )?;
        }
    }
    let mut connections = Vec::new();
    for (rib, (frame, line, pairs)) in ribs.iter_mut().zip(plans) {
        let label = format!("{label_prefix}-{}", rib.slice_number);
        let origin = frame.normal.map(|x| x * rib.plane_offset_mm);
        let body = rib.body_names[0].clone();
        let batched_rib = batch
            && preview_slot_batch(
                &format!("{name_prefix} {label}"),
                field,
                rib,
                frame,
                thickness,
                pairs.iter().map(|pair| &pair[0]),
                sketches,
                features,
            )?;
        for (index, (plate, [rib_cut, plate_cut])) in horizontal.iter().zip(pairs).enumerate() {
            let plate_id = format!("C-{}", plate.slice_number);
            let joint = format!("{label} / {plate_id}");
            if !batched_rib {
                let name = regeneration::label(format!("{name_prefix} slot {joint}"));
                let outcome = cut_planned_slot(
                    &name, frame, origin, thickness, &rib_cut, cnc, sketches, features,
                )?;
                check_perpendicular_cut(&outcome, &body, &joint, field)?;
            }
            if !batched_plates[index] {
                let name = regeneration::label(format!("{name_prefix} slot {plate_id} / {label}"));
                let plate_origin = support_frame.normal.map(|x| x * plate.plane_offset_mm);
                let outcome = cut_planned_slot(
                    &name,
                    support_frame,
                    plate_origin,
                    thickness,
                    &plate_cut,
                    cnc,
                    sketches,
                    features,
                )?;
                check_perpendicular_cut(&outcome, &plate.body_names[0], &joint, field)?;
            }
            let root =
                |points: [[f64; 2]; 4]| std::array::from_fn(|i| (points[1][i] + points[2][i]) / 2.);
            connections.push((
                body.clone(),
                plate.body_names[0].clone(),
                line.map(|x| -x),
                [root(rib_cut.points), root(plate_cut.points)],
            ));
        }
        capture_cut_profiles(rib, frame, origin, label_prefix)?;
        if rib.islands.len() != 1 {
            return Err(invalid(
                field,
                format!("{label} lost its connected cut profile."),
            ));
        }
    }
    for plate in horizontal.iter_mut() {
        let origin = support_frame.normal.map(|x| x * plate.plane_offset_mm);
        capture_cut_profiles(plate, support_frame, origin, 'C')?;
        if plate.islands.len() != 1 {
            return Err(invalid(
                field,
                format!("C-{} lost its connected cut profile.", plate.slice_number),
            ));
        }
    }
    Ok(connections)
}

fn slots_overlap(a: &[[f64; 2]; 4], b: &[[f64; 2]; 4], margin: f64) -> bool {
    [a, b]
        .into_iter()
        .flat_map(|r| [[r[1], r[0]], [r[2], r[1]]])
        .all(|[p, q]| {
            let dx = p[0] - q[0];
            let dy = p[1] - q[1];
            let length = dx.hypot(dy);
            let bounds = |r: &[[f64; 2]; 4]| {
                r.iter()
                    .map(|v| (v[0] * dx + v[1] * dy) / length)
                    .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                        [lo.min(x), hi.max(x)]
                    })
            };
            let [a, b] = [bounds(a), bounds(b)];
            a[1].min(b[1]) - a[0].max(b[0]) + margin > LINEAR_MM
        })
}

fn plan_perpendicular_pair(
    id: &str,
    field: &str,
    families: [Family; 2],
    geometry: &JointGeometry,
    projected: [&Island; 2],
    centers: [f64; 2],
    minimum_root: Option<f64>,
    thickness: f64,
    wall_minimum: f64,
) -> Result<[Slot; 2], PluginError> {
    let invalid_joint = |reason| invalid(field, format!("{id}: {reason}"));
    let line = geometry.line;
    let [rib_profile, plate_profile] = projected;
    let runs = shared_runs(
        [
            std::slice::from_ref(rib_profile),
            std::slice::from_ref(plate_profile),
        ],
        centers,
    );
    let [run] = runs.as_slice() else {
        return Err(invalid(
            field,
            format!(
                "{id}: expected one mating span, found {}. Adjust the slice placement or support count.",
                runs.len()
            ),
        ));
    };
    let [lo, hi] = run.limits;
    let mid = lo + (hi - lo) / 2.;
    if hi - mid < wall_minimum.max(LINEAR_MM) || minimum_root.is_some_and(|minimum| mid < minimum) {
        return Err(invalid_joint(
            "insufficient stock between slot roots. Reduce rib count or stock thickness.",
        ));
    }
    let mut cuts = [
        slot(
            rib_profile,
            families[0],
            geometry,
            0,
            centers[0],
            mid,
            true,
            [mid, hi],
            0,
            0,
        ),
        slot(
            plate_profile,
            families[1],
            geometry,
            1,
            centers[1],
            mid,
            false,
            [lo, mid],
            0,
            0,
        ),
    ];
    if !has_slot_walls(rib_profile, &cuts[0], mid) || !has_slot_walls(plate_profile, &cuts[1], mid)
    {
        return Err(invalid_joint(
            "a mating slot would break or miss the surrounding stock.",
        ));
    }
    if wall_minimum > 0. {
        for (projected, cut) in projected.iter().zip(&mut cuts) {
            let [lo, hi] = cut.cut[1];
            cut.cut[1] = [lo - wall_minimum, hi + wall_minimum];
            let has_walls = has_slot_walls(projected, cut, mid);
            cut.cut[1] = [lo, hi];
            if !has_walls {
                return Err(invalid_joint("slot walls are below the material minimum."));
            }
        }
    }
    // Extend beyond the entire outline so a rounded or tessellated lip cannot close the slot mouth.
    for (set, family) in families.into_iter().enumerate() {
        let edge = |p: &BoundarySegment| [p.a[0], p.b[0]];
        let end = if set == 0 {
            projected[set]
                .edges
                .iter()
                .flat_map(edge)
                .fold(lo, f64::min)
                - thickness
        } else {
            projected[set]
                .edges
                .iter()
                .flat_map(edge)
                .fold(hi, f64::max)
                + thickness
        };
        for corner in [0, 3] {
            let p = cuts[set].points[corner];
            let axes = [family.axes.0, family.axes.1].map(|axis| dot(axis, line));
            let advance = end - (p[0] * axes[0] + p[1] * axes[1]);
            cuts[set].points[corner] = std::array::from_fn(|i| p[i] + axes[i] * advance);
        }
        cuts[set].cut[0] = [end.min(mid), end.max(mid)];
    }
    Ok(cuts)
}

fn check_perpendicular_cut(
    result: &Value,
    body: &str,
    id: &str,
    field: &str,
) -> Result<(), PluginError> {
    if ["created_bodies", "removed_bodies"]
        .into_iter()
        .any(|key| result[key].as_array().is_some_and(|v| !v.is_empty()))
        || !result["changed_bodies"]
            .as_array()
            .is_some_and(|names| names.iter().any(|name| name == body))
    {
        return Err(invalid(
            field,
            format!("{id} could not retain one connected slotted body."),
        ));
    }
    Ok(())
}

pub(super) fn cut_slots(
    mut sets: [&mut [SliceBody]; 2],
    families: [Family; 2],
    geometry: &JointGeometry,
    thickness: f64,
    wall_minimum: f64,
    capture_layout: bool,
    cnc: Option<CncTool>,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<Report, PluginError> {
    // The host can return bodies in a different order from the sketch regions.
    // Section the actual solids before assigning individual cut targets.
    for (set, slices) in sets.iter_mut().enumerate() {
        let family = families[set];
        let label = if set == 0 { 'A' } else { 'B' };
        for slice in slices.iter_mut() {
            if slice.islands.len() > 1 || slice.body_names.len() > 1 {
                let origin = family.normal.map(|axis| axis * slice.plane_offset_mm);
                capture_cut_profiles(slice, family, origin, label)?;
            }
        }
    }
    let profiles = [
        profiles(sets[0], families[0], geometry.line, geometry.across[0])?,
        profiles(sets[1], families[1], geometry.line, geometry.across[1])?,
    ];
    let (slots, mut report, mut joints) =
        plan_slots([sets[0], sets[1]], &profiles, families, geometry, true);
    let ids: Vec<_> = joints
        .iter()
        .map(|&(slices, pair, _)| joint_parts([sets[0], sets[1]], slices, pair).join("/"))
        .collect();
    let mut measured_webs = weak_webs(&slots, &profiles, wall_minimum);

    let mut directions = vec![[0.0; 3]; joints.len()];
    let mut roots = vec![[[0.0; 2]; 2]; joints.len()];
    for (set, group) in slots.iter().enumerate() {
        for slot in group.iter().flatten() {
            roots[slot.joint][set] =
                std::array::from_fn(|i| (slot.points[1][i] + slot.points[2][i]) / 2.0);
        }
    }
    for slot in slots[0].iter().flatten() {
        directions[slot.joint] = geometry
            .line
            .map(|x| if slot.cut_from_low { -x } else { x });
    }
    for (set, (slices, slots)) in sets.iter_mut().zip(slots).enumerate() {
        let family = families[set];
        let label = if set == 0 { 'A' } else { 'B' };
        for (slice, slots) in slices.iter_mut().zip(slots) {
            let touched = !slots.is_empty();
            let origin = family.normal.map(|axis| axis * slice.plane_offset_mm);
            if let Some(tool) = cnc {
                tool.validate_slots(
                    slice,
                    slots.iter().map(|slot| (ids[slot.joint].clone(), slot)),
                    wall_minimum,
                )?;
            }
            for (index, slot) in slots.iter().enumerate() {
                let id = &ids[slot.joint];
                if slot.targets.is_empty() {
                    return Err(PluginError::Unsupported(format!(
                        "Joint {id} has no cut target in set {label}."
                    )));
                }
                let name = regeneration::label(format!(
                    "Interlock {label}-{} Slot {}",
                    slice.slice_number,
                    index + 1
                ));
                let cut = cut_planned_slot(
                    &name, family, origin, thickness, slot, cnc, sketches, features,
                )?;
                let names = |field| {
                    cut.get(field)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                };
                let added = names("created_bodies");
                let removed = names("removed_bodies");
                let changed = names("changed_bodies");
                if !added.is_empty() || !removed.is_empty() {
                    return Err(PluginError::Unsupported(format!(
                        "Joint {id} split or removed stock in set {label}. Increase the slice spacing or angle."
                    )));
                }
                joints[slot.joint].2[set] = slot.targets.iter().all(|body| changed.contains(body));
            }
            if touched && capture_layout {
                capture_cut_profiles(slice, family, origin, label)?;
            }
        }
    }

    let mut final_targets = std::collections::BTreeMap::new();
    for (set, slices) in ['A', 'B'].into_iter().zip(sets.iter()) {
        for slice in slices.iter() {
            for (index, island) in slice.islands.iter().enumerate() {
                for name in &island.names {
                    final_targets
                        .entry(name.as_str())
                        .and_modify(|label| *label = None)
                        .or_insert_with(|| Some(slice_part_label(set, slice, index)));
                }
            }
        }
    }
    let mut confirmed_pairs = std::collections::HashSet::new();
    for (number, (slices, islands, cut)) in joints.into_iter().enumerate() {
        let [a, b] = [0, 1].map(|set| &profiles[set][slices[set]][islands[set]].targets);
        if cut == [true, true] {
            report.joints += 1;
            report.joint_ids.push(ids[number].clone());
            let mut row = crossing_issue([sets[0], sets[1]], &profiles, slices, islands, "");
            let [part_a, part_b] = joint_parts([sets[0], sets[1]], slices, islands);
            let exact = [(a, &part_a), (b, &part_b)].into_iter().all(|(targets, part)| {
                matches!(targets.as_slice(), [name] if final_targets.get(name.as_str()).and_then(Option::as_ref) == Some(part))
            });
            if exact {
                row["status"] = json!("verified");
                row["slots"] = json!([
                    {"part":part_a, "mate":part_b, "reference":ids[number], "root_mm":roots[number][0]},
                    {"part":part_b, "mate":part_a, "reference":format!("{part_b}/{part_a}"), "root_mm":roots[number][1]}
                ]);
            } else {
                row["status"] = json!("missing_mate");
                row["reason"] = json!("A slot does not identify a unique surviving part.");
            }
            report.inspection_joints.push(row);
            for a in a {
                for b in b {
                    confirmed_pairs.insert((a.as_str(), b.as_str()));
                    report.connections.push((
                        a.clone(),
                        b.clone(),
                        directions[number],
                        roots[number],
                    ));
                }
            }
        } else {
            report.rejected.push(crossing_issue(
                [sets[0], sets[1]],
                &profiles,
                slices,
                islands,
                "the cuts did not both leave a verified part",
            ));
            measured_webs.retain(|web| web.joints.into_iter().all(|joint| joint != number));
        }
    }
    summarize_parts(
        [sets[0], sets[1]],
        &confirmed_pairs,
        measured_webs,
        &ids,
        &mut report,
    );
    verify_crossings(&sets, geometry, thickness, &confirmed_pairs, &mut report)?;
    Ok(report)
}

fn joint_parts(sets: [&[SliceBody]; 2], slices: [usize; 2], pair: [usize; 2]) -> [String; 2] {
    [0, 1].map(|set| slice_part_label(['A', 'B'][set], &sets[set][slices[set]], pair[set]))
}

fn crossing_issue(
    sets: [&[SliceBody]; 2],
    profiles: &[Vec<Vec<Island>>; 2],
    slices: [usize; 2],
    pair: [usize; 2],
    reason: &str,
) -> Value {
    let parts = joint_parts(sets, slices, pair);
    json!({
        "joint_id": parts.join("/"),
        "bodies": [ &profiles[0][slices[0]][pair[0]].targets, &profiles[1][slices[1]][pair[1]].targets ],
        "parts": parts,
        "reason": reason,
    })
}

pub(super) fn inspection_rows(mut rows: Vec<Value>, rejected: &[Value], fit: f64) -> Vec<Value> {
    rows.extend(rejected.iter().cloned().map(|mut row| {
        row["status"] = json!("rejected");
        row
    }));
    let label_order = |label: &Value| {
        let digits = label
            .as_str()
            .unwrap_or_default()
            .get(2..)
            .unwrap_or_default();
        let (slice, island) = digits.split_once('.').unwrap_or((digits, "0"));
        (
            slice.parse::<usize>().unwrap_or(0),
            island.parse::<usize>().unwrap_or(0),
        )
    };
    rows.sort_by_key(|row| [label_order(&row["parts"][0]), label_order(&row["parts"][1])]);
    for (i, row) in rows.iter_mut().enumerate() {
        row["number"] = json!(i + 1);
        row["type"] = json!("Half-lap");
        row["fit_allowance_mm"] = json!(fit);
    }
    rows
}

struct WeakWeb {
    body: String,
    joints: [usize; 2],
    width: f64,
    minimum: f64,
    reason: &'static str,
}

fn weak_webs(
    slots: &[Vec<Vec<Slot>>; 2],
    profiles: &[Vec<Vec<Island>>; 2],
    minimum: f64,
) -> Vec<WeakWeb> {
    let mut webs = Vec::new();
    for (slots, profiles) in slots.iter().zip(profiles) {
        for (slots, islands) in slots.iter().zip(profiles) {
            for (index, slot) in slots.iter().enumerate() {
                let island = &islands[slot.island];
                let end = if slot.cut_from_low {
                    slot.cut[0][1]
                } else {
                    slot.cut[0][0]
                };
                let transverse = island
                    .edges
                    .iter()
                    .map(|edge| BoundarySegment {
                        a: [edge.a[1], edge.a[0]],
                        b: [edge.b[1], edge.b[0]],
                    })
                    .collect::<Vec<_>>();
                let center = (slot.cut[1][0] + slot.cut[1][1]) / 2.0;
                let mut record = |width: f64, other: usize, reason| {
                    if width < minimum - EPSILON {
                        for body in &island.targets {
                            webs.push(WeakWeb {
                                body: body.clone(),
                                joints: [slot.joint, other],
                                width: width.max(0.0),
                                minimum,
                                reason,
                            });
                        }
                    }
                };
                if let Some([low, high]) = material_intervals(&transverse, end)
                    .into_iter()
                    .find(|[a, b]| *a < center && center < *b)
                {
                    record(
                        (slot.cut[1][0] - low).min(high - slot.cut[1][1]),
                        slot.joint,
                        "thin slot wall",
                    );
                }
                for other in slots[..index]
                    .iter()
                    .filter(|other| other.island == slot.island)
                {
                    let along = [
                        slot.cut[0][0].max(other.cut[0][0]),
                        slot.cut[0][1].min(other.cut[0][1]),
                    ];
                    let sides = if slot.cut[1][0] < other.cut[1][0] {
                        [slot.cut[1][1], other.cut[1][0]]
                    } else {
                        [other.cut[1][1], slot.cut[1][0]]
                    };
                    if along[1] - along[0] <= EPSILON {
                        continue;
                    }
                    // Measure only a web backed by stock, rather than a gap in a concave outline.
                    let across = (sides[0] + sides[1]) / 2.0;
                    if material_intervals(&island.edges, across)
                        .iter()
                        .any(|[lo, hi]| hi.min(along[1]) - lo.max(along[0]) > EPSILON)
                    {
                        let web = sides[1] - sides[0];
                        let reason = if web <= EPSILON {
                            "overlapping slots"
                        } else {
                            "thin web between slots"
                        };
                        record(web, other.joint, reason);
                    }
                }
            }
        }
    }
    webs
}

fn summarize_parts(
    sets: [&[SliceBody]; 2],
    pairs: &std::collections::HashSet<(&str, &str)>,
    webs: Vec<WeakWeb>,
    joint_ids: &[String],
    report: &mut Report,
) {
    use std::collections::{BTreeMap, BTreeSet};
    let mut labels = BTreeMap::new();
    for (set, slices) in ['A', 'B'].into_iter().zip(sets) {
        for slice in slices {
            for (index, island) in slice.islands.iter().enumerate() {
                let label = slice_part_label(set, slice, index);
                for name in &island.names {
                    labels.insert(name.as_str(), label.clone());
                }
            }
        }
    }

    let mut neighbors = BTreeMap::<_, Vec<_>>::new();
    for &(a, b) in pairs {
        neighbors.entry(a).or_default().push(b);
        neighbors.entry(b).or_default().push(a);
    }
    let mut pending = neighbors.keys().copied().collect::<BTreeSet<_>>();
    let mut assemblies = Vec::new();
    while let Some(seed) = pending.pop_first() {
        let mut group = vec![seed];
        let mut index = 0;
        while let Some(name) = group.get(index).copied() {
            group.extend(
                neighbors[name]
                    .iter()
                    .copied()
                    .filter(|next| pending.remove(next)),
            );
            index += 1;
        }
        assemblies.push(group);
    }
    assemblies.sort_by_key(|group| std::cmp::Reverse(group.len()));

    let mut unjoined = BTreeMap::<_, Vec<_>>::new();
    for (&name, label) in &labels {
        if !neighbors.contains_key(name) {
            unjoined
                .entry(label.clone())
                .or_default()
                .push(name.to_string());
        }
    }
    report.unjoined = unjoined.into_iter().collect();
    report.disconnected = assemblies
        .into_iter()
        .skip(1)
        .flatten()
        .filter_map(|name| {
            labels
                .get(name)
                .map(|label| (label.clone(), name.to_string()))
        })
        .collect();
    report.disconnected.sort();

    let mut weak_parts = BTreeMap::<_, Vec<WeakWeb>>::new();
    for web in webs {
        weak_parts
            .entry((web.body.clone(), web.reason))
            .or_default()
            .push(web);
    }
    report.weak_parts = weak_parts
        .into_values()
        .filter_map(|mut webs| {
            webs.sort_by(|a, b| a.width.total_cmp(&b.width).then(a.joints.cmp(&b.joints)));
            let web = &webs[0];
            let label = labels.get(web.body.as_str())?;
            let locations = webs
                .iter()
                .map(|web| {
                    let mut ids = web.joints.map(|id| &joint_ids[id]).to_vec();
                    ids.sort_unstable();
                    ids.dedup();
                    json!({"joint_ids":ids,"width_mm":web.width})
                })
                .collect::<Vec<_>>();
            Some(
                json!({"part":label,"body":web.body,"reason":web.reason,"width_mm":web.width,
            "minimum_mm":web.minimum,"joint_ids":locations[0]["joint_ids"],"locations":locations}),
            )
        })
        .collect();
}

fn verify_crossings(
    sets: &[&mut [SliceBody]; 2],
    geometry: &JointGeometry,
    thickness: f64,
    confirmed_pairs: &std::collections::HashSet<(&str, &str)>,
    report: &mut Report,
) -> Result<(), PluginError> {
    let names = sets.each_ref().map(|slices| {
        slices
            .iter()
            .flat_map(|slice| &slice.body_names)
            .collect::<Vec<_>>()
    });
    if names[0].is_empty() || names[1].is_empty() {
        return Ok(());
    }
    let measured = run_json(
        "inspect.interference",
        json!({"bodies":names[0],"against":names[1],"budget_s":5.0}),
    )?;
    for overlap in measured["interferences"].as_array().into_iter().flatten() {
        let (Some(a), Some(b), Some(volume)) = (
            overlap["a"].as_str(),
            overlap["b"].as_str(),
            overlap["volume_mm3"].as_f64(),
        ) else {
            continue;
        };
        // At a cut joint, the slot wall strips can overlap in CAD until the
        // laser removes them. Bound that volume by their total width, stock
        // thickness and the overlap box's extent along the crossing line.
        let mut allowed_volume = 1e-4;
        if confirmed_pairs.contains(&(a, b)) || confirmed_pairs.contains(&(b, a)) {
            let bounds = &overlap["bbox"];
            let span: f64 = (0..3)
                .map(|axis| {
                    let low = bounds["min"][axis].as_f64().unwrap_or(0.0);
                    let high = bounds["max"][axis].as_f64().unwrap_or(low);
                    (high - low) * geometry.line[axis].abs()
                })
                .sum();
            allowed_volume += geometry.fit_deficit * thickness * span;
        }
        if volume > allowed_volume {
            report
                .interferences
                .push(json!({"bodies":[[a],[b]],"volume_mm3":volume}));
        }
    }
    report.interferences.sort_by(|a, b| {
        b["volume_mm3"]
            .as_f64()
            .unwrap()
            .total_cmp(&a["volume_mm3"].as_f64().unwrap())
    });
    report.unchecked_crossings = measured["pairs_not_checked"].as_u64().unwrap_or(0)
        + measured["skipped_pairs"].as_u64().unwrap_or(0);
    for pair in measured["unchecked"].as_array().into_iter().flatten() {
        if let (Some(a), Some(b)) = (pair["a"].as_str(), pair["b"].as_str()) {
            report
                .unchecked_bodies
                .extend([a.to_string(), b.to_string()]);
        }
    }
    Ok(())
}

pub(super) fn capture_cut_profiles(
    slice: &mut SliceBody,
    family: Family,
    origin: [f64; 3],
    label: char,
) -> Result<(), PluginError> {
    let mut islands = Vec::new();
    for body in &slice.body_names {
        let sketch = regeneration::label(format!(
            "Interlock {label}-{} Export Section",
            slice.slice_number
        ));
        let fitted = read_cut_section(&sketch, family, origin, slice.slice_number, |sketch| {
            run_json("sketch.fit_curves_to_section", json!({"body":body}))?;
            let loose = run_json("sketch.loose_ends", json!({"sketch":sketch}))?;
            if loose["open"]
                .as_array()
                .is_some_and(|ends| !ends.is_empty())
            {
                return Err(invalid(
                    "section",
                    "the fitted cut section has open endpoints",
                ));
            }
            Ok(())
        });
        let parts = match fitted {
            Ok(parts) if !parts.is_empty() => parts,
            Err(error) if !is_invalid_section_error(&error) => return Err(error),
            fitted => {
                let fit_issue = fitted
                    .err()
                    .map(|error| plugin_error_message(&error))
                    .unwrap_or_else(|| "no fitted material profiles".into());
                let design = run_json(
                    "document.inspect",
                    json!({"bodies":true,"measure":true,"timeline":false}),
                )?;
                let entry = design["bodies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|entry| entry["name"].as_str() == Some(body))
                    .ok_or_else(|| {
                        invalid("body", format!("cut slice body `{body}` was not found"))
                    })?;
                let (min, max) = bbox(entry)?;
                let value = run_json("model.mesh", json!({"body":body,"tolerance":0.01}))?;
                let components =
                    run_json("component.list", json!({"bodies":true,"compact":false}))?;
                let mesh = mesh_geometry(&value, &components, min, max)?;
                let offset = avoid_mesh_vertex_plane(&mesh, family.normal, slice.plane_offset_mm);
                let loops = mesh_section_loops(&mesh, family.normal, family.axes, offset)
                    .ok_or_else(|| {
                        invalid(
                            "section",
                            format!(
                                "could not recover the cut profile for {label}-{} ({fit_issue})",
                                slice.slice_number,
                            ),
                        )
                    })?;
                read_cut_section(&sketch, family, origin, slice.slice_number, |_| {
                    for points in loops {
                        run_json(
                            "sketch.line",
                            json!({"points":points,"closed":true,"infer":false}),
                        )?;
                    }
                    Ok(())
                })?
            }
        };
        if parts.is_empty() {
            return Err(PluginError::Unsupported(format!(
                "Interlock {label}-{} left no exportable profile for {body}",
                slice.slice_number
            )));
        }
        islands.extend(parts.into_iter().map(|profile| SliceIsland {
            names: vec![body.clone()],
            profile,
        }));
    }
    slice.islands = islands;
    Ok(())
}

fn read_cut_section(
    sketch: &str,
    family: Family,
    origin: [f64; 3],
    slice_number: usize,
    draw: impl FnOnce(&str) -> Result<(), PluginError>,
) -> Result<Vec<DxfPart>, PluginError> {
    run_json(
        "sketch.create",
        json!({"plane":{"origin":origin,"x_dir":family.axes.0,"y_dir":family.axes.1},"name":sketch}),
    )?;
    let section = (|| {
        draw(sketch)?;
        let detail = run_json("sketch.inspect", json!({"sketch":sketch}))?;
        let indices = material_profile_indices(&detail)?;
        let (_, parts) = sketch_profile_parts(&detail, slice_number, Some(&indices), true)?;
        Ok(parts)
    })();
    cancel_sketch();
    section
}

// Coordinates are (normal displacement, distance along the nominal seam).
pub(super) struct Mate {
    pub paths: [Vec<[f64; 2]>; 2],
    pub extent: f64,
    pub flat_ends: bool,
}
pub(super) struct JointRules {
    pub order: Vec<&'static str>,
    pub choice: String,
    pub review: bool,
    pub kerf: f64,
    pub min_piece: f64,
    t: f64,
    fit: f64,
    feature: f64,
    wall: f64,
    clearance: f64,
    width: f64,
    depth: f64,
    head: f64,
    neck: f64,
    reach: f64,
    grain: String,
    timber: bool,
    foam: bool,
}

impl JointRules {
    pub fn new(p: &Value, t: f64) -> Result<Self, PluginError> {
        let choice = p
            .get("split_joint")
            .map_or("Automatic", |x| x.as_str().unwrap_or(""));
        let material = p["material_type"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let timber = matches!(material.as_str(), "solid timber" | "timber" | "solid wood");
        let mut unknown = false;
        let mut order = match material.as_str() {
            "plywood" | "birch plywood" => vec!["Finger", "Puzzle", "Butt"],
            "mdf" | "cardboard" => vec!["Finger", "Butt", "Puzzle"],
            "acrylic" => vec!["Butt", "Puzzle", "Finger"],
            "foam board" | "foamboard" => vec!["Butt", "Finger"],
            _ if timber => vec!["Finger", "Butt", "Puzzle"],
            _ => {
                unknown = true;
                vec!["Butt"]
            }
        };
        if let Some(name) = ["Finger", "Puzzle", "Butt"]
            .into_iter()
            .find(|&j| j == choice)
        {
            if unknown {
                order = vec![name];
            } else {
                order.retain(|&j| j == name);
            }
        } else if choice != "Automatic" {
            return Err(invalid(
                "split_joint",
                "Choose Automatic, Butt, Finger or Puzzle.",
            ));
        }
        let dim = |key, default| -> Result<f64, PluginError> {
            let v = nonnegative(p, key, 0.)?;
            Ok(if v == 0. { default } else { v })
        };
        let fit = number(p, "fit_tolerance_mm", 0.)?;
        let feature = nonnegative(p, "minimum_feature_mm", 0.)?;
        let wall = nonnegative(p, "minimum_wall_mm", 0.)?;
        let clearance = nonnegative(p, "minimum_clearance_mm", 0.)?;
        let min_piece = nonnegative(p, "minimum_piece_mm", 0.)?;
        let grain = p["grain_direction"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        Ok(Self {
            order,
            choice: choice.into(),
            review: unknown || fit < 0. || [feature, wall, clearance, min_piece].contains(&0.),
            kerf: path_kerf(p)?,
            t,
            fit,
            feature,
            wall,
            clearance,
            min_piece,
            width: dim("split_finger_width_mm", 2. * t)?,
            depth: dim("split_finger_depth_mm", 2. * t)?,
            head: dim("split_puzzle_head_mm", 3. * t)?,
            neck: dim("split_puzzle_neck_mm", 2. * t)?,
            reach: dim("split_puzzle_reach_mm", 4. * t)?,
            timber,
            foam: matches!(material.as_str(), "foam board" | "foamboard"),
            grain,
        })
    }
    pub fn guard(&self) -> f64 {
        self.wall.max(self.clearance).max(EPSILON * 2.) + self.kerf
    }
    pub fn extent(&self, j: &str) -> f64 {
        match j {
            "Finger" => self.depth / 2.,
            "Puzzle" => self.reach + self.fit.max(0.) / 2.,
            _ => 0.,
        }
    }
    pub fn mate(&self, j: &str, len: f64, axis: usize) -> Option<Mate> {
        if len <= self.feature.max(self.kerf) + EPSILON {
            return None;
        }
        let paths = match j {
            "Butt" => [vec![[0., 0.], [0., len]], vec![[0., 0.], [0., len]]],
            "Finger" => {
                if self.timber
                    && !matches!(
                        (self.grain.as_str(), axis),
                        ("x" | "horizontal" | "along x", 0) | ("y" | "vertical" | "along y", 1)
                    )
                {
                    return None;
                }
                self.fingers(len)?
            }
            "Puzzle" if !self.foam => self.puzzle(len)?,
            _ => return None,
        };
        Some(Mate {
            paths,
            extent: self.extent(j),
            flat_ends: j == "Finger",
        })
    }
    fn fingers(&self, len: f64) -> Option<[Vec<[f64; 2]>; 2]> {
        let min = (1.5 * self.t).max(self.feature).max(self.kerf + EPSILON);
        if self.depth <= self.kerf || self.depth < self.feature || self.width < min {
            return None;
        }
        let mut counts: Vec<usize> = (2..=((len / min).floor() as usize).min(256))
            .step_by(2)
            .collect();
        counts.sort_by(|&a, &b| {
            (len / a as f64 - self.width)
                .abs()
                .total_cmp(&(len / b as f64 - self.width).abs())
        });
        for n in counts {
            let w = len / n as f64;
            let end = w - (n - 2) as f64 * self.fit / 4.;
            if end - self.fit.abs() / 4. < min - EPSILON || (n > 2 && w + self.fit < min - EPSILON)
            {
                continue;
            }
            let paths = [1., -1.].map(|role| {
                let mut path = Vec::with_capacity(n * 2);
                let mut y = 0.;
                for i in 0..n {
                    let sign = if i % 2 == 0 { 1. } else { -1. };
                    let x = sign * self.depth / 2.;
                    path.push([x, y]);
                    y += if i == 0 || i == n - 1 {
                        end - sign * role * self.fit / 4.
                    } else if sign == role {
                        w
                    } else {
                        w + self.fit
                    };
                    path.push([x, if i == n - 1 { len } else { y }]);
                }
                path
            });
            return Some(paths);
        }
        None
    }

    fn puzzle(&self, len: f64) -> Option<[Vec<[f64; 2]>; 2]> {
        let root = self.t / 2.;
        let centre = self.reach - self.head / 2.;
        let span = self.head.max(self.neck + 2. * root) + self.fit.max(0.);
        let pitch = 8. * self.t;
        let clear = (2. * self.t).max(self.guard());
        if self.neck >= self.head
            || self.neck + self.fit.min(0.) < self.feature.max(self.kerf + EPSILON)
            || root <= self.kerf / 2.
            || centre <= root + span / 2.
            || span + 2. * clear > len + EPSILON
        {
            return None;
        }
        let count = if pitch - span < self.guard() {
            1
        } else {
            1 + ((len - 2. * clear - span) / pitch).floor() as usize
        };
        if count > 32 {
            return None;
        }
        let mut paths = [vec![[0., 0.]], vec![[0., 0.]]];
        for i in 0..count {
            let y = (len - (count - 1) as f64 * pitch) / 2. + i as f64 * pitch;
            let sign = if i % 2 == 0 { 1. } else { -1. };
            for (side, path) in paths.iter_mut().enumerate() {
                let off = if i % 2 == side { 0. } else { self.fit / 2. };
                let radius = self.head / 2. + off;
                let half = self.neck / 2. + off;
                let mut flank = Vec::new();
                for k in 0..=16 {
                    let a = k as f64 * std::f64::consts::FRAC_PI_2 / 16.;
                    flank.push([root * (1. - a.cos()), -half - root + root * a.sin()]);
                }
                let run = centre - root;
                for k in 0..20 {
                    let u = k as f64 / 20.;
                    let v = 1. - u;
                    let x = root
                        + run * (v * v * v / 3. + 1.5 * v * v * u + 1.75 * v * u * u + u * u * u);
                    flank.push([x, -half - (radius - half) * u * u * (3. - 2. * u)]);
                }
                let map = |[x, h]: [f64; 2]| [sign * x, y + h];
                path.extend(flank.iter().copied().map(map));
                for k in 0..=64 {
                    let a = (k as f64 / 64. - 0.5) * std::f64::consts::PI;
                    path.push(map([centre + radius * a.cos(), radius * a.sin()]));
                }
                path.extend(flank.into_iter().rev().map(|[x, h]| map([x, -h])));
            }
        }
        for path in &mut paths {
            path.push([0., len])
        }
        Some(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interlock_splits_occupied_length_across_a_gap() {
        let runs = [
            SharedRun {
                limits: [-6.0, -4.0],
                islands: [0, 0],
            },
            SharedRun {
                limits: [1.0, 7.0],
                islands: [0, 0],
            },
        ];
        assert_eq!(balanced_split(&runs), Some(3.0));
        assert_eq!(balanced_split(&[]), None);
    }
    #[test]
    fn interlock_balances_small_islands_independently() {
        let pairs = mating_pairs(vec![
            SharedRun {
                limits: [-40.0, -4.0],
                islands: [0, 0],
            },
            SharedRun {
                limits: [2.0, 4.0],
                islands: [0, 1],
            },
        ]);
        assert_eq!(balanced_split(&pairs[&[0, 0]]), Some(-22.0));
        assert_eq!(balanced_split(&pairs[&[0, 1]]), Some(3.0));
    }

    #[test]
    fn interlock_pairs_opposing_entries_or_rejects_both_slots() {
        let families = [[0., 0., 1.], [0., 1., 0.]].map(|normal| Family {
            normal,
            axes: plane_axes(normal, 0.),
        });
        let slices = [2, 4].map(|slice_number| SliceBody {
            slice_number,
            offset_mm: 0.,
            plane_offset_mm: 0.,
            profile: None,
            islands: Vec::new(),
            body_names: vec![slice_number.to_string()],
        });
        let sets = slices.each_ref().map(std::slice::from_ref);
        let corners = [[-5., -3.], [5., -3.], [5., 3.], [-5., 3.]];
        let profiles = slices.each_ref().map(|slice| {
            vec![vec![Island {
                edges: (0..4)
                    .map(|i| BoundarySegment {
                        a: corners[i],
                        b: corners[(i + 1) % 4],
                    })
                    .collect(),
                targets: slice.body_names.clone(),
            }]]
        });
        let plan = |fit| {
            let geometry = JointGeometry::new(families[0], families[1], 3., 0.25, fit)
                .unwrap()
                .unwrap();
            plan_slots(sets, &profiles, families, &geometry, true)
        };
        let (slots, report, joints) = plan(0.5);
        assert!(report.rejected.is_empty());
        assert_eq!(joints.len(), 1);
        let (a, b) = (&slots[0][0][0], &slots[1][0][0]);
        assert!(a.cut_from_low && !b.cut_from_low);
        assert_eq!(a.cut[0][1], b.cut[0][0]);
        assert_eq!(a.cut[1], [-1.75, 1.75]);
        assert_eq!(a.cut[1], b.cut[1]);
        for minimum in [1.249, 1.250, 1.250 + EPSILON / 2.0] {
            assert!(weak_webs(&slots, &profiles, minimum).is_empty());
        }
        let webs = weak_webs(&slots, &profiles, 1.251);
        assert_eq!(webs.len(), 2);
        assert!(
            webs.iter()
                .all(|web| web.width == 1.25 && web.joints == [0, 0])
        );

        let (slots, report, joints) = plan(3.25);
        assert!(joints.is_empty() && slots.iter().flatten().all(Vec::is_empty));
        assert_eq!(report.rejected[0]["joint_id"], "A-2/B-4");
        assert_eq!(
            report.rejected[0]["reason"],
            "insufficient stock at slot walls"
        );
    }

    #[test]
    fn interlock_rejects_slots_that_separate_remaining_stock() {
        let corners = [[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let island = Island {
            edges: (0..4)
                .map(|i| BoundarySegment {
                    a: corners[i],
                    b: corners[(i + 1) % 4],
                })
                .collect(),
            targets: Vec::new(),
        };
        let mut notch = Slot {
            island: 0,
            joint: 0,
            cut_from_low: true,
            cut: [[-1.0, 5.0], [2.0, 4.0]],
            retained: [5.0, 10.0],
            points: [[0.0; 2]; 4],
            targets: Vec::new(),
        };
        assert!(stock_stays_connected(&island, &[&notch]));
        let neighbor = Slot {
            cut: [[-1., 5.], [3.5, 5.5]],
            targets: Vec::new(),
            ..notch
        };
        assert!(!clears_retained_stock(&notch, &neighbor));
        notch.cut[0][1] = 11.0;
        assert!(!stock_stays_connected(&island, &[&notch]));
    }
}
use std::collections::{BTreeMap, btree_map::Entry};
