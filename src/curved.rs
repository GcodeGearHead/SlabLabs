use super::*;

type Point = [f64; 3];
const ANGLE_TOL: f64 = 0.01 * std::f64::consts::PI / 180.;
pub(super) const FIELDS: &[&str] = &[
    "curved_count",
    "curved_reference",
    "curved_roll_deg",
    "curved_support",
    "curved_support_count",
];

pub(super) fn active(params: &Value) -> bool {
    params["slice_mode"] == "Curved"
}

pub(super) struct Config {
    count: usize,
    reference: Point,
    roll: f64,
    pub support_count: usize,
}

impl Config {
    pub fn new(params: &Value) -> Result<Self, PluginError> {
        let count = integer(params, "curved_count", 5)?;
        if !(1..=64).contains(&count) {
            return Err(invalid("curved_count", "Choose 1 to 64 stations."));
        }
        let support_count = if params["curved_support"] == false {
            0
        } else {
            let count = integer(params, "curved_support_count", 1)?;
            if !(1..=64).contains(&count) {
                return Err(invalid(
                    "curved_support_count",
                    "Choose 1 to 64 support plates.",
                ));
            }
            count
        };
        let reference = match params["curved_reference"].as_str().unwrap_or("World Z") {
            "World X" => [1., 0., 0.],
            "World Y" => [0., 1., 0.],
            "World Z" => [0., 0., 1.],
            _ => {
                return Err(invalid(
                    "curved_reference",
                    "Choose a world reference axis.",
                ));
            }
        };
        let roll = number(params, "curved_roll_deg", 0.)?
            .rem_euclid(360.)
            .to_radians();
        Ok(Self {
            count,
            reference,
            roll,
            support_count,
        })
    }

    pub fn support_positions(
        &self,
        bounds: (f64, f64),
        thickness: f64,
        fit: f64,
        wall: f64,
    ) -> Result<Vec<f64>, PluginError> {
        let (lo, hi) = bounds;
        let pitch = (hi - lo) / self.support_count as f64;
        let needed = if self.support_count == 1 {
            thickness
        } else {
            thickness + fit.max(0.) + wall
        };
        if pitch + LINEAR_MM < needed {
            return Err(invalid(
                "curved_support_count",
                "Support plates would overlap or leave too little stock between slots. Reduce the support count or stock thickness.",
            ));
        }
        Ok((0..self.support_count)
            .map(|i| lo + (i as f64 + 0.5) * pitch)
            .collect())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Station {
    pub family: interlock::Family,
    pub origin: Point,
    pub distance: f64,
    pub support_approach: Option<Point>,
}

impl Station {
    pub fn offset(&self) -> f64 {
        dot(self.origin, self.family.normal)
    }
}

fn spine_error(message: impl std::fmt::Display) -> PluginError {
    invalid("curved_spine", message)
}

fn norm(p: Point) -> f64 {
    dot(p, p).sqrt()
}
fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(p: Point, s: f64) -> Point {
    p.map(|x| x * s)
}
fn vector(v: &Value) -> Option<Point> {
    let a = v.as_array()?;
    let result = [
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ];
    (a.len() == 3 && result.into_iter().all(precise_mm)).then_some(result)
}

fn sketch_point(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array()?;
    let point = [a.first()?.as_f64()?, a.get(1)?.as_f64()?];
    (a.len() == 2 && point.into_iter().all(precise_mm)).then_some(point)
}

enum Shape {
    Line(Point, Point),
    Arc {
        center: Point,
        start: Point,
        quarter: Point,
        sweep: f64,
    },
    Spline(Spline, Spline),
}

struct Spline {
    degree: usize,
    points: Vec<Point>,
    knots: Vec<f64>,
}

impl Spline {
    fn at(&self, t: f64) -> Point {
        let d = self.degree;
        let span = self
            .knots
            .partition_point(|k| *k <= t)
            .saturating_sub(1)
            .clamp(d, self.points.len() - 1);
        let mut active = [[0.; 3]; 4];
        active[..=d].copy_from_slice(&self.points[span - d..=span]);
        for level in 1..=d {
            for j in (level..=d).rev() {
                let i = span - d + j;
                let f = (t - self.knots[i]) / (self.knots[i + d + 1 - level] - self.knots[i]);
                active[j] = add(mul(active[j - 1], 1. - f), mul(active[j], f));
            }
        }
        active[d]
    }

    fn from_curve(curve: &Value, point: impl Fn(&Value) -> Option<Point>) -> Option<Shape> {
        if curve["periodic"] != false || curve["control"] != true || !curve["weights"].is_null() {
            return None;
        }
        let degree = curve["degree"].as_u64()? as usize;
        let points = curve["points_at"]
            .as_array()?
            .iter()
            .map(point)
            .collect::<Option<Vec<_>>>()?;
        let knots = curve["knots"]
            .as_array()?
            .iter()
            .map(Value::as_f64)
            .collect::<Option<Vec<_>>>()?;
        let n = points.len();
        if !(1..=3).contains(&degree)
            || n <= degree
            || n > 1024
            || knots.len() != n + degree + 1
            || knots.iter().any(|k| !k.is_finite())
            || knots[..=degree].iter().any(|&k| k != knots[degree])
            || knots[n..].iter().any(|&k| k != knots[n])
            || knots[degree..=n].windows(2).any(|k| k[0] >= k[1])
        {
            return None;
        }
        let derivative = points
            .windows(2)
            .enumerate()
            .map(|(i, p)| {
                mul(
                    sub(p[1], p[0]),
                    degree as f64 / (knots[i + degree + 1] - knots[i + 1]),
                )
            })
            .collect();
        let d = Spline {
            degree: degree - 1,
            points: derivative,
            knots: knots[1..knots.len() - 1].to_vec(),
        };
        Some(Shape::Spline(
            Spline {
                degree,
                points,
                knots,
            },
            d,
        ))
    }
}

struct Curve {
    id: String,
    shape: Shape,
    reverse: bool,
    plane_normal: Point,
}

impl Curve {
    fn from_host(
        sketch: &Value,
        id: &str,
        scale: Point,
        pivot: Point,
    ) -> Result<Self, PluginError> {
        let curve = sketch["curves"]
            .as_array()
            .and_then(|cs| cs.iter().find(|c| c["id"] == id))
            .ok_or_else(|| {
                spine_error(format!(
                    "Sketch curve {id} is missing. Pick the spine again."
                ))
            })?;
        let plane = &sketch["world_plane"];
        let (Some(origin), Some(x), Some(y)) = (
            vector(&plane["origin"]),
            vector(&plane["x_dir"]),
            vector(&plane["y_dir"]),
        ) else {
            return Err(spine_error(format!(
                "Curve {id} has no supported world sketch plane."
            )));
        };
        let world_vector = |u: [f64; 2]| -> Point {
            std::array::from_fn(|i| (x[i] * u[0] + y[i] * u[1]) * scale[i])
        };
        let model_origin = std::array::from_fn(|i| pivot[i] + (origin[i] - pivot[i]) * scale[i]);
        let world = |v: &Value| sketch_point(v).map(|p| add(model_origin, world_vector(p)));
        let shape = (|| Some(match curve["type"].as_str()? {
            "line" => Shape::Line(world(&curve["start_at"])?, world(&curve["end_at"])?),
            "arc" => {
                let c = sketch_point(&curve["center_at"])?;
                let a = sketch_point(&curve["start_at"])?;
                let b = sketch_point(&curve["end_at"])?;
                let start = [a[0]-c[0], a[1]-c[1]];
                let delta = (b[1]-c[1]).atan2(b[0]-c[0]) - start[1].atan2(start[0]);
                let sweep = if curve["clockwise"] == true { -(-delta).rem_euclid(std::f64::consts::TAU) }
                    else { delta.rem_euclid(std::f64::consts::TAU) };
                if sweep.abs() < 1e-10 { return None; }
                Shape::Arc { center: add(model_origin, world_vector(c)), start: world_vector(start),
                    quarter: world_vector([-start[1],start[0]]), sweep }
            }
            "spline" => Spline::from_curve(curve, world)?,
            _ => return None,
        }))().ok_or_else(|| spine_error(format!("Curve {id} needs an open line, arc, or a clamped control spline with explicit knots.")))?;
        Ok(Self {
            id: id.into(),
            shape,
            reverse: false,
            plane_normal: normalize_unchecked(cross(
                world_vector([1., 0.]),
                world_vector([0., 1.]),
            )),
        })
    }

    fn in_plane(&self, origin: Point, normal: Point) -> bool {
        let on_plane = |p| dot(sub(p, origin), normal).abs() <= LINEAR_MM;
        match &self.shape {
            Shape::Line(a, b) => on_plane(*a) && on_plane(*b),
            Shape::Arc {
                center,
                start,
                quarter,
                ..
            } => {
                on_plane(*center)
                    && on_plane(add(*center, *start))
                    && on_plane(add(*center, *quarter))
            }
            Shape::Spline(s, _) => s.points.iter().all(|&point| on_plane(point)),
        }
    }

    fn at(&self, t: f64) -> (Point, Point) {
        let t = if self.reverse { 1. - t } else { t };
        let (p, d) = match &self.shape {
            Shape::Line(a, b) => (add(*a, mul(sub(*b, *a), t)), sub(*b, *a)),
            Shape::Arc {
                center,
                start,
                quarter,
                sweep,
            } => {
                let (s, c) = (t * sweep).sin_cos();
                (
                    add(*center, add(mul(*start, c), mul(*quarter, s))),
                    mul(add(mul(*start, -s), mul(*quarter, c)), *sweep),
                )
            }
            Shape::Spline(s, d) => {
                let n = s.points.len();
                let domain = s.knots[n] - s.knots[s.degree];
                let t = s.knots[s.degree] + t * domain;
                (s.at(t), mul(d.at(t), domain))
            }
        };
        (p, if self.reverse { mul(d, -1.) } else { d })
    }

    fn unit(&self, t: f64) -> Result<Point, PluginError> {
        let tangent = self.at(t).1;
        let length = norm(tangent);
        if !length.is_finite() || length < 1e-9 {
            return Err(spine_error(format!(
                "Curve {} has an undefined tangent.",
                self.id
            )));
        }
        Ok(mul(tangent, 1. / length))
    }

    fn length(&self, from: f64, to: f64) -> f64 {
        const NODES: [(f64, f64); 5] = [
            (-0.906179845938664, 0.236926885056189),
            (-0.538469310105683, 0.478628670499366),
            (0., 0.568888888888889),
            (0.538469310105683, 0.478628670499366),
            (0.906179845938664, 0.236926885056189),
        ];
        let half = (to - from) / 2.;
        half * NODES
            .iter()
            .map(|&(x, w)| w * norm(self.at(from + half * (1. + x)).1))
            .sum::<f64>()
    }
}

struct Span {
    curve: usize,
    from: f64,
    to: f64,
    start: f64,
    end: f64,
}

fn subdivide(
    curve: &Curve,
    i: usize,
    [lo, hi]: [f64; 2],
    tol: f64,
    depth: usize,
    spans: &mut Vec<Span>,
    length: &mut f64,
) -> Result<(), PluginError> {
    let m = (lo + hi) / 2.;
    let n = [curve.unit(lo)?, curve.unit(m)?, curve.unit(hi)?];
    let whole = curve.length(lo, hi);
    let sum = curve.length(lo, m) + curve.length(m, hi);
    if (whole - sum).abs() <= tol
        && [dot(n[0], n[1]), dot(n[1], n[2])]
            .iter()
            .all(|v| *v >= 0.995)
    {
        spans.push(Span {
            curve: i,
            from: lo,
            to: hi,
            start: *length,
            end: *length + sum,
        });
        *length += sum;
        return Ok(());
    }
    if depth >= 18 || spans.len() >= 65_536 {
        return Err(spine_error(format!(
            "Cannot resolve the length or tangent of {}. Smooth the spine.",
            curve.id
        )));
    }
    subdivide(curve, i, [lo, m], tol / 2., depth + 1, spans, length)?;
    subdivide(curve, i, [m, hi], tol / 2., depth + 1, spans, length)
}

fn orient(curves: &mut [Curve]) -> Result<(), PluginError> {
    if curves.len() < 2 {
        return Ok(());
    }
    let nearest = |p, c: &Curve| norm(sub(p, c.at(0.).0)).min(norm(sub(p, c.at(1.).0)));
    curves[0].reverse =
        nearest(curves[0].at(0.).0, &curves[1]) < nearest(curves[0].at(1.).0, &curves[1]);
    for i in 1..curves.len() {
        let end = curves[i - 1].at(1.).0;
        let from_start = norm(sub(end, curves[i].at(0.).0));
        let from_end = norm(sub(end, curves[i].at(1.).0));
        let gap = from_start.min(from_end);
        let a = &curves[i - 1].id;
        let b = &curves[i].id;
        if gap > LINEAR_MM {
            return Err(spine_error(format!(
                "Spine gap of {gap:.3} mm between {a} and {b}. Reconnect the curves in pick order."
            )));
        }
        curves[i].reverse = from_end < from_start;
        if dot(curves[i - 1].unit(1.)?, curves[i].unit(0.)?) < ANGLE_TOL.cos() {
            return Err(spine_error(format!(
                "Spine tangent discontinuity at join {}. Make both curves tangent and point in the same direction.",
                i
            )));
        }
    }
    Ok(())
}

fn transport(up: Point, a: Point, b: Point) -> Result<Point, PluginError> {
    let cos = dot(a, b);
    if cos < -1. + 1e-9 {
        return Err(spine_error(
            "Spine tangent reversal has no unique frame. Smooth the spine.",
        ));
    }
    let k = cross(a, b);
    let rotated = add(
        up,
        add(cross(k, up), mul(cross(k, cross(k, up)), 1. / (1. + cos))),
    );
    Ok(normalize_unchecked(sub(rotated, mul(b, dot(rotated, b)))))
}

pub(super) fn stations(
    params: &Value,
    config: &Config,
    scale: Point,
    pivot: Point,
) -> Result<(Vec<Station>, Option<interlock::Family>), PluginError> {
    let picks = params["curved_spine"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 64)
        .ok_or_else(|| spine_error("Pick 1 to 64 editable sketch curves in start-to-end order."))?;
    let mut sketches = std::collections::BTreeMap::new();
    let mut chosen = std::collections::BTreeSet::new();
    let mut curves = Vec::new();
    for pick in picks {
        let (Some(sketch), Some(id)) = (pick["sketch"].as_u64(), pick["id"].as_str()) else {
            return Err(spine_error("Pick a curve from an editable sketch."));
        };
        if !matches!(
            pick["type"].as_str(),
            Some("external_sketch_curve" | "sketch_curve")
        ) || !chosen.insert((sketch, id))
        {
            return Err(spine_error("Pick each editable sketch curve once."));
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = sketches.entry(sketch) {
            let detail = run_json("sketch.inspect", json!({"sketch":sketch}))?;
            entry.insert(detail);
        }
        curves.push(Curve::from_host(&sketches[&sketch], id, scale, pivot)?);
    }
    orient(&mut curves)?;
    let support = if config.support_count > 0 {
        let origin = curves[0].at(0.).0;
        let normal = curves[0].plane_normal;
        if !curves.iter().all(|curve| curve.in_plane(origin, normal)) {
            return Err(invalid(
                "curved_support",
                "Support plates need a planar spline. Select curves in one plane or clear Interlock with support plates.",
            ));
        }
        Some(interlock::Family {
            normal,
            axes: plane_axes(normal, 0.),
        })
    } else {
        None
    };
    let mut spans = Vec::new();
    let mut length = 0.;
    for (i, c) in curves.iter().enumerate() {
        subdivide(
            c,
            i,
            [0., 1.],
            1e-5 / curves.len() as f64,
            0,
            &mut spans,
            &mut length,
        )?;
    }
    if !precise_mm(length) || length < LINEAR_MM {
        return Err(spine_error("The spine is too short to place stations."));
    }

    let mut tangent = curves[0].unit(0.)?;
    let projected = sub(
        config.reference,
        mul(tangent, dot(config.reference, tangent)),
    );
    if norm(projected) <= ANGLE_TOL.sin() {
        return Err(invalid(
            "curved_reference",
            "Choose a top direction that does not point along the spline at its start.",
        ));
    }
    let mut up = normalize_unchecked(projected);
    let mut cursor = 0;
    let (sin, cos) = config.roll.sin_cos();
    let stations = (0..config.count)
        .map(|i| {
            let distance = if config.count == 1 {
                length / 2.
            } else {
                length * i as f64 / (config.count - 1) as f64
            };
            while cursor + 1 < spans.len() && spans[cursor].end < distance {
                let span = &spans[cursor];
                let next = curves[span.curve].unit(span.to)?;
                up = transport(up, tangent, next)?;
                tangent = next;
                cursor += 1;
            }
            let span = &spans[cursor];
            let curve = &curves[span.curve];
            let t = if distance <= span.start {
                span.from
            } else if distance >= span.end {
                span.to
            } else {
                let mut range = [span.from, span.to];
                for _ in 0..40 {
                    let mid = (range[0] + range[1]) / 2.;
                    if curve.length(span.from, mid) < distance - span.start {
                        range[0] = mid;
                    } else {
                        range[1] = mid;
                    }
                }
                (range[0] + range[1]) / 2.
            };
            let next = curve.unit(t)?;
            up = transport(up, tangent, next)?;
            tangent = next;
            let right = cross(up, tangent);
            let axes = (
                add(mul(right, cos), mul(up, sin)),
                sub(mul(up, cos), mul(right, sin)),
            );
            let support_approach = if let Some(support) = support {
                if dot(tangent, support.normal).abs() > ANGLE_TOL.sin() {
                    return Err(invalid(
                        "curved_support",
                        "A slice tilts out of the support plane. Use a planar spline.",
                    ));
                }
                let outward = normalize_unchecked(cross(tangent, support.normal));
                let bend = sub(
                    curve.unit((t + 0.0001).min(1.))?,
                    curve.unit((t - 0.0001).max(0.))?,
                );
                // Feed each slice from the outside of its bend.
                Some(if dot(bend, outward) > 1e-9 {
                    outward
                } else {
                    mul(outward, -1.)
                })
            } else {
                None
            };
            Ok(Station {
                family: interlock::Family {
                    normal: tangent,
                    axes,
                },
                origin: curve.at(t).0,
                distance,
                support_approach,
            })
        })
        .collect::<Result<Vec<_>, PluginError>>()?;
    Ok((stations, support))
}

pub(super) fn create_sections(
    stations: &[Station],
    source: &str,
    mesh: &MeshGeometry,
    mesh_source: bool,
    thickness: f64,
    repair_limit: f64,
    sketches: &mut Vec<String>,
    features: &mut Vec<String>,
) -> Result<Vec<SliceBody>, PluginError> {
    stations
        .iter()
        .enumerate()
        .map(|(i, station)| {
            checkpoint(false)?;
            let number = i + 1;
            let id = format!("S-{number}");
            let name = regeneration::label(format!("Spline {id}"));
            let frame = station.family;
            let offset = station.offset();
            let section_error = || {
                invalid(
                    "curved_spine",
                    format!(
                        "{id} at {:.3} mm has no closed section. Move the spine inside the source.",
                        station.distance
                    ),
                )
            };
            let loops = if mesh_source {
                let safe = avoid_mesh_vertex_plane(mesh, frame.normal, offset);
                Some(
                    mesh_section_loops(mesh, frame.normal, frame.axes, safe)
                        .ok_or_else(section_error)?,
                )
            } else {
                None
            };
            let (profile, islands, body_names) = create_slice(
                source,
                frame.normal,
                frame.axes,
                offset,
                thickness,
                &name,
                true,
                true,
                number,
                repair_limit,
                sketches,
                features,
                loops.as_deref(),
            )
            .map_err(|error| {
                invalid(
                    "curved_spine",
                    format!("{id}: {}", plugin_error_message(&error)),
                )
            })?
            .ok_or_else(section_error)?;
            let mut slice = SliceBody {
                slice_number: number,
                offset_mm: station.distance,
                plane_offset_mm: offset,
                profile,
                islands,
                body_names,
            };
            if slice.islands.len() > 1 || slice.body_names.len() > 1 {
                interlock::capture_cut_profiles(&mut slice, frame, mul(frame.normal, offset), 'S')?;
                order_stack_islands(&mut slice.islands);
            }
            if slice.islands.is_empty()
                || slice
                    .islands
                    .iter()
                    .any(|island| cut_profile_issue(&island.profile).is_some())
            {
                return Err(section_error());
            }
            Ok(slice)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curved_native_arc_coordinates_map_into_world_space() {
        let sketch = json!({"world_plane":{"origin":[10,20,30],"x_dir":[0,1,0],"y_dir":[0,0,1]},
            "curves":[{"id":"a","type":"arc","center_at":[0,0],"start_at":[100,0],"end_at":[0,100]}]});
        let curve = Curve::from_host(&sketch, "a", [1.; 3], [0.; 3]).unwrap();
        assert!(norm(sub(curve.at(0.).0, [10., 120., 30.])) < 1e-8);
        assert!(norm(sub(curve.at(1.).0, [10., 20., 130.])) < 1e-8);
        assert!(norm(sub(curve.unit(0.).unwrap(), [0., 0., 1.])) < 1e-8);
        assert!((curve.length(0., 1.) - 50. * std::f64::consts::PI).abs() < 1e-8);
    }
}
