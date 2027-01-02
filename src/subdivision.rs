use super::*;
use interlock::{JointRules, Mate};
type Point = [f64; 2];

pub(super) struct Config {
    usable: Point,
    rotation: bool,
    cap: usize,
    direction: String,
    rules: JointRules,
    forced: Option<(usize, &'static str)>,
}
pub(super) struct Seam {
    pub id: String,
    pub at: f64,
    pub joint: &'static str,
    axis: usize,
    pub length: f64,
    rank: usize,
    start: f64,
    overridden: bool,
}
pub(super) struct Plan {
    pub pieces: Vec<DxfPart>,
    pub seams: Vec<Seam>,
    pub review: bool,
    widths: Vec<f64>,
    pub areas: Vec<Option<f64>>,
    pub fitted: Vec<DxfPart>,
}
impl Plan {
    pub fn prepare(
        &mut self,
        p: &Value,
        guide_only: &mut std::collections::BTreeMap<String, DxfPart>,
    ) -> Result<Vec<Value>, PluginError> {
        let profiles = self
            .pieces
            .iter()
            .map(profile_segments)
            .collect::<Result<Vec<_>, _>>()?;
        let mut occupied = vec![Vec::<(Point, Point)>::new(); self.pieces.len()];
        for (i, piece) in self.pieces.iter_mut().enumerate() {
            let shape = &profiles[i];
            let center = [
                (shape.min_x + shape.max_x) / 2.,
                (shape.min_y + shape.max_y) / 2.,
            ];
            let (at, h) = interior_label(&piece.label, shape)
                .or_else(|| {
                    [3., 2., 1.5, 1., 0.75]
                        .into_iter()
                        .map(|h: f64| h.min(preferred_label_height(shape)))
                        .find(|&h| label_fits(&piece.label, center, h, shape))
                        .map(|h| (center, h))
                })
                .ok_or_else(|| {
                    invalid(
                        "split_parts",
                        format!(
                            "{} has no space for an ID. Increase usable stock.",
                            piece.label
                        ),
                    )
                })?;
            occupied[i].push((
                at,
                [label_width_mm(&piece.label, h) / 2. + 0.5, h / 2. + 0.5],
            ));
            piece.entities.push(text_entity(&piece.label, at, h));
        }
        let mut out = vec![];
        for (i, s) in self.seams.iter().enumerate() {
            let axis = s.axis;
            let arrow_requested = p["split_alignment_arrows"] == true && s.joint == "Butt";
            let point = |side: usize, dist: f64, t: f64| {
                let mut v = [0.; 2];
                v[axis] = s.at + if side == 0 { -dist } else { dist };
                v[1 - axis] = s.start + t;
                v
            };
            let mut arrows = false;
            let show_guide = s.joint == "Butt" && p["export_assembly"] == true;
            if arrow_requested || show_guide {
                let clearance = number(p, "minimum_clearance_mm", 0.)?.max(0.5);
                let station = (1..20).map(|k| s.length * k as f64 / 20.).find(|&t| {
                    (0..2).all(|side| {
                        let center = point(side, 4., t);
                        // A clearance envelope around each full stroke protects slots, holes and labels.
                        let free = occupied[i + side].iter().all(|(c, half)| {
                            (center[axis] - c[axis]).abs() > 2. + half[axis]
                                || (center[1 - axis] - c[1 - axis]).abs() > 1.25 + half[1 - axis]
                        });
                        free && (0..=16).all(|k| {
                            profile_contains(
                                &profiles[i + side],
                                point(side, 2. + k as f64 / 4., t),
                                clearance + 1.26,
                            )
                        })
                    })
                });
                if let Some(t) = station {
                    for side in 0..2 {
                        let piece = &mut self.pieces[i + side];
                        let target = if arrow_requested {
                            piece
                        } else {
                            guide_only
                                .entry(piece.label.clone())
                                .or_insert_with(|| piece.clone())
                        };
                        let [x, y] = point(side, 2., t);
                        for (d, b) in [(6., 0.), (3.5, -1.), (3.5, 1.)] {
                            let [u, v] = point(side, d, t + b);
                            target.entities.push(DxfEntity {
                                kind: "LINE".into(),
                                layer: "ENGRAVE_GUIDES".into(),
                                pairs: vec![
                                    (10, x.to_string()),
                                    (20, y.to_string()),
                                    (11, u.to_string()),
                                    (21, v.to_string()),
                                ],
                            });
                        }
                        let mut half = [1.5; 2];
                        half[axis] = 2.5;
                        if arrow_requested {
                            occupied[i + side].push((point(side, 4., t), half));
                        }
                    }
                    arrows = true;
                }
            }
            for side in 0..2 {
                let idx = i + side;
                let mut placed = false;
                'size: for h in [2., 1.25, 0.8] {
                    let half = [label_width_mm(&s.id, h) / 2. + 0.5, h / 2. + 0.5];
                    for d in [1., 4., 8., 12., 16.] {
                        for k in 1..16 {
                            let c = point(side, d + half[axis], s.length * k as f64 / 16.);
                            if occupied[idx]
                                .iter()
                                .all(|(a, b)| (0..2).any(|j| (c[j] - a[j]).abs() > half[j] + b[j]))
                                && label_fits(&s.id, c, h, &profiles[idx])
                            {
                                let mut e = text_entity(&s.id, c, h);
                                e.layer = "SEAM_IDS".into();
                                self.pieces[idx].entities.push(e);
                                occupied[idx].push((c, half));
                                placed = true;
                                break 'size;
                            }
                        }
                    }
                }
                if !placed {
                    return Err(invalid(
                        "split_parts",
                        format!(
                            "No clear space for {} on {}. Increase usable stock.",
                            s.id, self.pieces[idx].label
                        ),
                    ));
                }
            }
            let sides = [&self.pieces[i], &self.pieces[i + 1]];
            let dims = sides.map(|v| placement_size(v, false));
            let reason = if s.overridden {
                "seam override"
            } else if p["split_joint"].as_str().is_some_and(|j| j != "Automatic") {
                "job choice"
            } else {
                "feasible material ranking"
            };
            let warning = if (arrow_requested || show_guide) && !arrows {
                "Both arrows omitted. No clear shared station."
            } else {
                ""
            };
            let mut detail = format!(
                "{} · {} ({reason}) · {} {:.2} mm · {} {:.2} × {:.2} and {} {:.2} × {:.2} mm. {warning}",
                s.id,
                s.joint,
                if axis == 0 { "Vertical" } else { "Horizontal" },
                s.at,
                sides[0].label,
                dims[0].0,
                dims[0].1,
                sides[1].label,
                dims[1].0,
                dims[1].1
            );
            if s.joint == "Butt" {
                detail.push_str(" Straight joint. Bonding, support or a jig may be needed.")
            }
            out.push(json!({"id":s.id,"parent":s.id.rsplit_once("-J").unwrap().0,"joint":s.joint,"axis":axis,"length_mm":s.length,"at_mm":s.at,"pieces":sides.map(|v|v.label.as_str()),"sizes_mm":dims,"reason":reason,"arrows":arrows && arrow_requested,"guide_arrows":arrows,"warning":warning,"detail":detail,"review":self.review}));
        }
        Ok(out)
    }
    fn score(&self) -> [f64; 4] {
        let min = self.widths.iter().copied().fold(f64::INFINITY, f64::min);
        let max = self.widths.iter().copied().fold(0., f64::max);
        [
            self.pieces.len() as f64,
            self.seams.iter().map(|s| s.length).sum(),
            -min,
            max - min,
        ]
    }
    fn better(&self, b: &Self) -> bool {
        for (x, y) in self.score().into_iter().zip(b.score()) {
            if (x - y).abs() > EPSILON {
                return x < y;
            }
        }
        for (x, y) in self.seams.iter().zip(&b.seams) {
            if x.axis != y.axis {
                return x.axis > y.axis;
            }
            if (x.at - y.at).abs() > EPSILON {
                return x.at < y.at;
            }
        }
        self.seams
            .iter()
            .map(|s| s.rank)
            .cmp(b.seams.iter().map(|s| s.rank))
            .is_lt()
    }
}

pub(super) fn polygon(
    label: &str,
    slice: usize,
    pts: &[Point],
    mut holes: Vec<DxfEntity>,
) -> Option<DxfPart> {
    if pts.len() < 3 {
        return None;
    }
    let mut pairs = vec![(90, pts.len().to_string()), (70, "1".into())];
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for &p in pts {
        for i in 0..2 {
            if !p[i].is_finite() {
                return None;
            }
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
            pairs.push((10 + 10 * i as i32, p[i].to_string()));
        }
    }
    holes.push(DxfEntity {
        kind: "LWPOLYLINE".into(),
        layer: "OUTLINE".into(),
        pairs,
    });
    Some(DxfPart {
        label: label.into(),
        slice,
        entities: holes,
        min_x: lo[0],
        min_y: lo[1],
        max_x: hi[0],
        max_y: hi[1],
    })
}

fn outline(p: &DxfPart) -> Option<Vec<Point>> {
    let mut edges = boundary_segments(p.entities.iter().filter(|e| e.layer == "OUTLINE")).ok()?;
    if edges.len() > 2048 {
        return None;
    }
    let first = edges.pop()?;
    let mut ring = vec![first.a];
    let mut end = first.b;
    while distance2(end, first.a) > 1e-10 {
        ring.push(end);
        let i = edges
            .iter()
            .position(|e| distance2(e.a, end) <= 1e-10 || distance2(e.b, end) <= 1e-10)?;
        let e = edges.swap_remove(i);
        end = if distance2(e.a, end) <= 1e-10 {
            e.b
        } else {
            e.a
        };
    }
    (edges.is_empty() && ring.len() >= 3).then_some(ring)
}

struct Region {
    last_axis: usize,
    ring: Vec<Point>,
    holes: Vec<DxfEntity>,
    bounds: [Point; 2],
    // Protected bounding boxes of earlier mating edges in parent coordinates.
    protected: Vec<[Point; 2]>,
}

fn bounds(e: &DxfEntity) -> Option<[Point; 2]> {
    let mut b = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    include_entity_bounds(e, &mut b).ok()?;
    Some([[b.0, b.1], [b.2, b.3]])
}

impl Region {
    fn exclusions(&self) -> impl Iterator<Item = [Point; 2]> + '_ {
        self.holes
            .iter()
            .filter_map(bounds)
            .chain(self.protected.iter().copied())
    }
    fn crossings(&self, axis: usize, at: f64) -> Option<[(usize, Point); 2]> {
        let mut hits = Vec::new();
        for (i, &p) in self.ring.iter().enumerate() {
            let q = self.ring[(i + 1) % self.ring.len()];
            if (p[axis] - at).abs() < EPSILON {
                return None;
            }
            if (p[axis] < at) != (q[axis] < at) {
                let mut hit = p;
                let b = 1 - axis;
                hit[b] += (q[b] - p[b]) * (at - p[axis]) / (q[axis] - p[axis]);
                hit[axis] = at;
                hits.push((i, hit));
            }
        }
        hits.sort_by(|x, y| x.1[1 - axis].total_cmp(&y.1[1 - axis]));
        hits.try_into().ok()
    }

    fn divide(
        &self,
        axis: usize,
        at: f64,
        hits: [(usize, Point); 2],
        mate: Mate,
        guard: f64,
    ) -> Option<[Region; 2]> {
        let b = 1 - axis;
        let extent = mate.extent;
        let reach = extent + guard;
        if self
            .exclusions()
            .any(|[lo, hi]| lo[axis] < at + reach - EPSILON && hi[axis] > at - reach + EPSILON)
        {
            return None;
        }
        // No other edge may enter the swept joint band, including slot mouths.
        for (i, &p) in self.ring.iter().enumerate() {
            let q = self.ring[(i + 1) % self.ring.len()];
            if hits.iter().any(|h| h.0 == i) {
                if mate.flat_ends && (q[b] - p[b]).abs() > EPSILON {
                    return None;
                }
            } else if p[axis].min(q[axis]) < at + reach - EPSILON
                && p[axis].max(q[axis]) > at - reach + EPSILON
            {
                return None;
            }
        }
        let mut zone = [hits[0].1, hits[1].1];
        zone[0][axis] -= extent;
        zone[1][axis] += extent;
        let mut protected = self.protected.clone();
        protected.push(zone);
        let mut result = Vec::new();
        for (side, path) in mate.paths.into_iter().enumerate() {
            let mut ring = Vec::new();
            for (i, &p) in self.ring.iter().enumerate() {
                if (p[axis] < at) == (side == 0) {
                    ring.push(p);
                    if let Some(idx) = hits.iter().position(|h| h.0 == i) {
                        let point = |[x, y]: Point| {
                            let mut v = hits[0].1;
                            v[axis] += x;
                            v[b] += y;
                            v
                        };
                        if idx == 0 {
                            ring.extend(path.iter().copied().map(point))
                        } else {
                            ring.extend(path.iter().rev().copied().map(point))
                        }
                    }
                }
            }
            let mut child_bounds = self.bounds;
            child_bounds[1 - side][axis] = at;
            let holes = self
                .holes
                .iter()
                .filter(|e| bounds(e).is_some_and(|v| (v[0][axis] < at) == (side == 0)))
                .cloned()
                .collect();
            result.push(Region {
                last_axis: axis,
                ring,
                holes,
                bounds: child_bounds,
                protected: protected.clone(),
            });
        }
        result.try_into().ok()
    }
}

impl Config {
    pub fn new(p: &Value, t: f64, usable: Point, rotation: bool) -> Result<Self, PluginError> {
        let cap = match p.get("split_max_pieces") {
            None => 10,
            Some(x) => x
                .as_u64()
                .filter(|n| (2..=10).contains(n))
                .ok_or_else(|| invalid("split_max_pieces", "Choose 2 to 10 whole pieces."))?
                as usize,
        };
        let direction = p
            .get("split_direction")
            .map_or("Automatic", |x| x.as_str().unwrap_or(""));
        if !matches!(direction, "Automatic" | "Horizontal" | "Vertical") {
            return Err(invalid(
                "split_direction",
                "Choose Automatic, Horizontal or Vertical.",
            ));
        }
        Ok(Self {
            usable,
            rotation,
            cap,
            direction: direction.into(),
            rules: JointRules::new(p, t)?,
            forced: None,
        })
    }

    pub fn override_joint(&mut self, number: usize, name: &str) -> Result<(), PluginError> {
        let joint = ["Butt", "Finger", "Puzzle"]
            .into_iter()
            .find(|j| *j == name)
            .ok_or_else(|| invalid("split_override", "Unknown joint override."))?;
        self.forced = Some((number, joint));
        Ok(())
    }

    pub fn plan(&self, parent: &DxfPart, mut fuel: usize) -> Result<Plan, String> {
        let fail = |why: &str| {
            format!(
                "{}: {why}. Increase stock size, resize the part or revise the split settings.",
                parent.label
            )
        };
        let Some(ring) = outline(parent) else {
            return Err(fail(
                "Unsupported or incomplete outline. Search interrupted",
            ));
        };
        let region = Region {
            last_axis: 0,
            ring,
            holes: parent
                .entities
                .iter()
                .filter(|e| e.layer == "HOLES")
                .cloned()
                .collect(),
            bounds: [[parent.min_x, parent.min_y], [parent.max_x, parent.max_y]],
            protected: vec![],
        };
        let rectangle = region.holes.is_empty()
            && region.ring.len() == 4
            && region.ring.iter().all(|v| {
                (0..2).all(|i| region.bounds.iter().any(|b| (v[i] - b[i]).abs() < EPSILON))
            });
        let mut capped = false;
        for count in 2..=self.cap {
            if self.forced.is_some_and(|(n, _)| n >= count) {
                continue;
            }
            let mut search = Search {
                rectangle,
                total: count,
                cfg: self,
                parent,
                fuel: &mut fuel,
                capped: &mut capped,
            };
            if let Some(mut plan) = search
                .solve(&region, count)
                .map_err(|_| fail("Split search interrupted by work budget"))?
            {
                for (i, p) in plan.pieces.iter_mut().enumerate() {
                    p.label = format!("{}-S{}", parent.label, i + 1)
                }
                for (i, s) in plan.seams.iter_mut().enumerate() {
                    s.id = format!("{}-J{}", parent.label, i + 1)
                }
                return Ok(plan);
            }
        }
        let reason = if capped {
            format!("No safe layout within piece limit {}", self.cap)
        } else {
            format!("No safe {} seam among tested candidates", self.rules.choice)
        };
        Err(fail(&reason))
    }
}

struct Search<'a> {
    total: usize,
    rectangle: bool,
    cfg: &'a Config,
    parent: &'a DxfPart,
    fuel: &'a mut usize,
    capped: &'a mut bool,
}
impl Search<'_> {
    fn spend(&mut self, cost: usize) -> Result<(), ()> {
        *self.fuel = self.fuel.checked_sub(cost).ok_or(())?;
        Ok(())
    }
    fn solve(&mut self, r: &Region, count: usize) -> Result<Option<Plan>, ()> {
        let cfg = self.cfg;
        let rules = &cfg.rules;
        let [lo, hi] = r.bounds;
        let dims = [hi[0] - lo[0], hi[1] - lo[1]];
        let limits = if cfg.rotation {
            [cfg.usable[0].max(cfg.usable[1]); 2]
        } else {
            cfg.usable
        };
        if (0..2).any(|i| dims[i] > limits[i] * count as f64 + EPSILON) {
            if count == cfg.cap {
                *self.capped = true
            }
            return Ok(None);
        }
        if count == 1 {
            let width = dims[r.last_axis];
            let Some(mut p) = polygon(
                &self.parent.label,
                self.parent.slice,
                &r.ring,
                r.holes.clone(),
            ) else {
                return Ok(None);
            };
            let (w, h) = placement_size(&p, false);
            if w.min(h) + EPSILON < rules.min_piece
                || !fits_stock(w, h, cfg.usable[0], cfg.usable[1], cfg.rotation)
            {
                return Ok(None);
            }
            self.spend(1 + r.ring.len().pow(2) / 4096)?;
            let area = part_material_area(&p);
            let fitted = p.clone();
            if offset_paths(&mut p, rules.kerf).is_err() {
                return Ok(None);
            }
            let (w, h) = placement_size(&p, false);
            if !fits_stock(w, h, cfg.usable[0], cfg.usable[1], cfg.rotation) {
                return Ok(None);
            }
            return Ok(Some(Plan {
                pieces: vec![p],
                seams: vec![],
                review: rules.review,
                widths: vec![width],
                areas: vec![area],
                fitted: vec![fitted],
            }));
        }
        let mut best: Option<Plan> = None;
        for axis in [1, 0] {
            if cfg.direction == if axis == 0 { "Horizontal" } else { "Vertical" } {
                continue;
            }
            // A transverse cut would sever an earlier seam. Each strip must fit the uncut span.
            if (self.rectangle && !r.protected.is_empty() && r.last_axis != axis)
                || dims[1 - axis] > limits[1 - axis] + EPSILON
            {
                continue;
            }
            let max = if cfg.rotation && dims[1 - axis] > cfg.usable[1 - axis] + EPSILON {
                cfg.usable[1 - axis]
            } else {
                limits[axis]
            };
            let equal = lo[axis] + dims[axis] / count as f64;
            let forced = cfg.forced.filter(|(n, _)| *n == self.total - count + 1);
            let order = forced
                .as_ref()
                .map_or(rules.order.as_slice(), |(_, j)| std::slice::from_ref(j));
            'joints: for (rank, joint) in order.iter().copied().enumerate() {
                let extent = rules.extent(joint);
                let guard = rules.guard();
                let mut candidates = vec![
                    equal,
                    lo[axis] + max
                        - extent
                        - rules.kerf
                        - (lo[axis] - r.ring.iter().map(|v| v[axis]).fold(f64::INFINITY, f64::min))
                            .max(0.),
                    hi[axis] - (count - 1) as f64 * (max - rules.kerf) + extent,
                ];
                for [l, h] in r.exclusions() {
                    candidates.extend([l[axis] - guard - extent, h[axis] + guard + extent]);
                }
                for v in &r.ring {
                    candidates.extend([v[axis] - guard - extent, v[axis] + guard + extent])
                }
                candidates.retain(|&x| {
                    x > lo[axis] + EPSILON
                        && x < hi[axis] - EPSILON
                        && x <= lo[axis] + max + EPSILON
                        && hi[axis] - x <= max * (count - 1) as f64 + EPSILON
                });
                candidates.sort_by(|x, y| {
                    (x - equal)
                        .abs()
                        .total_cmp(&(y - equal).abs())
                        .then(x.total_cmp(y))
                });
                candidates.dedup_by(|x, y| (*x - *y).abs() < EPSILON);
                for at in candidates {
                    self.spend(1 + r.ring.len() / 100)?;
                    let Some(hits) = r.crossings(axis, at) else {
                        continue;
                    };
                    let length = hits[1].1[1 - axis] - hits[0].1[1 - axis];
                    let Some(mate) = rules.mate(joint, length, axis) else {
                        continue;
                    };
                    let Some([a, b]) = r.divide(axis, at, hits, mate, guard) else {
                        continue;
                    };
                    let Some(mut left) = self.solve(&a, 1)? else {
                        continue;
                    };
                    let Some(right) = self.solve(&b, count - 1)? else {
                        continue;
                    };
                    left.pieces.extend(right.pieces);
                    left.widths.extend(right.widths);
                    left.areas.extend(right.areas);
                    left.fitted.extend(right.fitted);
                    left.review |= right.review || joint == "Butt";
                    left.seams.push(Seam {
                        id: String::new(),
                        at,
                        joint,
                        axis,
                        length,
                        rank,
                        start: hits[0].1[1 - axis],
                        overridden: forced.is_some(),
                    });
                    left.seams.extend(right.seams);
                    if best.as_ref().is_none_or(|old| left.better(old)) {
                        best = Some(left)
                    }
                    // On rectangular stock, equal parallel strips have the optimal seam
                    // length and balance. Later joint ranks cannot improve that layout.
                    if self.rectangle
                        && (at - equal).abs() < EPSILON
                        && best.as_ref().is_some_and(|p| {
                            p.seams.iter().enumerate().all(|(i, s)| {
                                s.axis == axis
                                    && (s.at
                                        - lo[axis]
                                        - (i + 1) as f64 * dims[axis] / count as f64)
                                        .abs()
                                        < EPSILON
                            })
                        })
                    {
                        break 'joints;
                    }
                }
            }
        }
        Ok(best)
    }
}
