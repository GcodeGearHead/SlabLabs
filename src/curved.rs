use super::*;

type Point = [f64; 3];
const ANGLE_TOL: f64 = 0.01 * std::f64::consts::PI / 180.;
const VERTICAL: Point = [0., 0., 1.];
const HORIZONTAL_Y: Point = [0., 1., 0.];
const HORIZONTAL_X: Point = [1., 0., 0.];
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
    reference: Option<Point>,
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
        let reference = match params["curved_reference"].as_str().unwrap_or("Automatic") {
            "Automatic" => None,
            "World X" => Some(HORIZONTAL_X),
            "World Y" => Some(HORIZONTAL_Y),
            "World Z" => Some(VERTICAL),
            _ => {
                return Err(invalid(
                    "curved_reference",
                    "Choose Automatic or a direction under Top of first slice.",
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

    fn first_slice_up(&self, tangent: Point) -> Result<Point, PluginError> {
        let reference = self.reference.unwrap_or_else(|| {
            if tangent[2].abs() < 0.99 {
                VERTICAL
            } else if tangent[1].abs() <= tangent[0].abs() {
                HORIZONTAL_Y
            } else {
                HORIZONTAL_X
            }
        });
        let up = sub(reference, mul(tangent, dot(reference, tangent)));
        if norm(up) <= ANGLE_TOL.sin() {
            return Err(invalid(
                "curved_reference",
                "The start of the path points in the chosen direction. Set Top of first slice to Automatic or pick a different direction.",
            ));
        }
        Ok(normalize_unchecked(up))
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

pub(super) struct Spline {
    degree: usize,
    pub(super) points: Vec<[f64; 4]>,
    knots: Vec<f64>,
}

impl Spline {
    pub(super) fn at(&self, t: f64, left: bool) -> [f64; 4] {
        let d = self.degree;
        let span = self
            .knots
            .partition_point(|k| *k < t || (!left && *k == t))
            .saturating_sub(1)
            .clamp(d, self.points.len() - 1);
        let mut active = [[0.; 4]; 10];
        active[..=d].copy_from_slice(&self.points[span - d..=span]);
        for level in 1..=d {
            for j in (level..=d).rev() {
                let i = span - d + j;
                let f = (t - self.knots[i]) / (self.knots[i + d + 1 - level] - self.knots[i]);
                active[j] = std::array::from_fn(|axis| {
                    active[j - 1][axis] * (1. - f) + active[j][axis] * f
                });
            }
        }
        active[d]
    }

    pub(super) fn from_curve(curve: &Value, world: impl Fn([f64; 2]) -> Point) -> Option<Self> {
        if curve["periodic"] != false {
            return None;
        }
        let degree = curve["degree"].as_u64()? as usize;
        let points = curve["points_at"]
            .as_array()?
            .iter()
            .map(sketch_point)
            .collect::<Option<Vec<_>>>()?;
        let n = points.len();
        if !(2..=1024).contains(&n) {
            return None;
        }
        if curve["control"] == false
            && degree == 3
            && curve["knots"].is_null()
            && curve["weights"].is_null()
        {
            let (points, knots) = fit_controls(&points, curve["tangent_handles"].as_array()?)?;
            return Self::from_controls(
                3,
                points
                    .into_iter()
                    .map(|p| {
                        let [x, y, z] = world([p[0], p[1]]);
                        [x, y, z, 1.]
                    })
                    .collect(),
                knots,
            );
        }
        if curve["control"] != true || !(1..=9).contains(&degree) || n <= degree {
            return None;
        }
        let knots = if curve["knots"].is_null() {
            (0..n + degree + 1)
                .map(|i| (i.clamp(degree, n) - degree) as f64 / (n - degree) as f64)
                .collect()
        } else {
            let mut knots = curve["knots"]
                .as_array()?
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<_>>>()?;
            if knots.len() != n + degree + 1
                || knots.iter().any(|k| !k.is_finite())
                || knots[..=degree].iter().any(|&k| k != knots[degree])
                || knots[n..].iter().any(|&k| k != knots[n])
                || knots.windows(2).any(|k| k[0] > k[1])
            {
                return None;
            }
            let start = knots[degree];
            let domain = knots[n] - start;
            if !domain.is_finite() || domain <= 0. {
                return None;
            }
            for knot in &mut knots {
                *knot = (*knot - start) / domain;
            }
            if knots[degree + 1] == 0. || knots[n - 1] == 1. {
                return None;
            }
            knots
        };
        let weights = if curve["weights"].is_null() {
            vec![1.; n]
        } else {
            let weights = curve["weights"]
                .as_array()?
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<_>>>()?;
            if weights.len() != n || weights.iter().any(|w| !w.is_finite() || *w <= 0.) {
                return None;
            }
            weights
        };
        let points = points
            .into_iter()
            .zip(weights)
            .map(|(p, w)| {
                let [x, y, z] = world(p);
                [x * w, y * w, z * w, w]
            })
            .collect();
        Self::from_controls(degree, points, knots)
    }

    fn from_controls(degree: usize, points: Vec<[f64; 4]>, knots: Vec<f64>) -> Option<Self> {
        if points.iter().flatten().any(|v| !v.is_finite())
            || knots[degree + 1..points.len()]
                .windows(degree + 1)
                .any(|k| k[0] == k[degree])
        {
            return None;
        }
        Some(Self {
            degree,
            points,
            knots,
        })
    }

    fn derivative(&self) -> Option<Self> {
        let degree = self.degree;
        let knots = &self.knots;
        let derivative = self
            .points
            .windows(2)
            .enumerate()
            .map(|(i, p)| {
                let width = knots[i + degree + 1] - knots[i + 1];
                (width > 0.).then(|| {
                    std::array::from_fn(|axis| (p[1][axis] - p[0][axis]) * (degree as f64 / width))
                })
            })
            .collect::<Option<Vec<_>>>()?;
        if derivative.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        Some(Self {
            degree: degree - 1,
            points: derivative,
            knots: knots[1..knots.len() - 1].to_vec(),
        })
    }

    pub(super) fn bezier_spans(mut self) -> impl Iterator<Item = (f64, f64, Vec<[f64; 4]>)> {
        // Repeating each interior knot up to the degree yields one Bézier control polygon per span.
        let degree = self.degree;
        let mut breaks = self.knots[degree + 1..self.points.len()].to_vec();
        breaks.dedup();
        for knot in breaks {
            let first = self.knots.partition_point(|k| *k < knot);
            let mut last = self.knots.partition_point(|k| *k <= knot) - 1;
            for multiplicity in last - first + 1..degree {
                let end = last - multiplicity;
                self.points.insert(end + 1, self.points[end]);
                for i in (last - degree + 1..=end).rev() {
                    let fraction =
                        (knot - self.knots[i]) / (self.knots[i + degree] - self.knots[i]);
                    self.points[i] = std::array::from_fn(|axis| {
                        self.points[i - 1][axis] * (1. - fraction) + self.points[i][axis] * fraction
                    });
                }
                self.knots.insert(last + 1, knot);
                last += 1;
            }
        }
        (degree..self.points.len()).filter_map(move |i| {
            let (lo, hi) = (self.knots[i], self.knots[i + 1]);
            (lo < hi).then(|| (lo, hi, self.points[i - degree..=i].to_vec()))
        })
    }
}

pub(super) fn cartesian([x, y, z, w]: [f64; 4]) -> Point {
    [x / w, y / w, z / w]
}

fn spline_at(spline: &Spline, derivative: &Spline, t: f64, left: bool) -> (Point, Point) {
    let value = spline.at(t, left);
    let slope = derivative.at(t, left);
    let point = cartesian(value);
    let tangent = std::array::from_fn(|i| (slope[i] - point[i] * slope[3]) / value[3]);
    (point, tangent)
}

// SolidCraft's open fit splines use chord-length spans and natural ends.
// When handles exist they give the actual Hermite tangents in the sketch plane.
fn fit_controls(points: &[[f64; 2]], handles: &[Value]) -> Option<(Vec<Point>, Vec<f64>)> {
    let points: Vec<_> = points.iter().map(|&[x, y]| [x, y, 0.]).collect();
    let widths: Vec<_> = points.windows(2).map(|p| norm(sub(p[1], p[0]))).collect();
    if widths.iter().any(|h| *h <= 0. || !h.is_finite()) {
        return None;
    }
    let n = points.len();
    let tangents = if handles.is_empty() {
        let secants: Vec<_> = points
            .windows(2)
            .zip(&widths)
            .map(|(p, h)| mul(sub(p[1], p[0]), 1. / h))
            .collect();
        // Solve the tridiagonal system for first derivatives with zero end curvature.
        let mut upper = vec![0.5; n];
        let mut tangents = vec![[0.; 3]; n];
        tangents[0] = mul(secants[0], 1.5);
        for i in 1..n - 1 {
            let right = widths[i] / (widths[i - 1] + widths[i]);
            let left = 1. - right;
            let pivot = 2. - right * upper[i - 1];
            upper[i] = left / pivot;
            let rhs = mul(add(mul(secants[i - 1], right), mul(secants[i], left)), 3.);
            tangents[i] = mul(sub(rhs, mul(tangents[i - 1], right)), 1. / pivot);
        }
        tangents[n - 1] = mul(
            sub(mul(secants[n - 2], 3.), tangents[n - 2]),
            1. / (2. - upper[n - 2]),
        );
        for i in (0..n - 1).rev() {
            tangents[i] = sub(tangents[i], mul(tangents[i + 1], upper[i]));
        }
        tangents
    } else {
        if handles.len() != n {
            return None;
        }
        handles
            .iter()
            .enumerate()
            .map(|(i, handle)| {
                let [x, y] = sketch_point(&handle["at"])?;
                let scale = if i == 0 {
                    3. / widths[0]
                } else if i == n - 1 {
                    -3. / widths[n - 2]
                } else {
                    6. / (widths[i - 1] + widths[i])
                };
                Some(mul(sub([x, y, 0.], points[i]), scale))
            })
            .collect::<Option<Vec<_>>>()?
    };
    let total: f64 = widths.iter().sum();
    let mut breaks = vec![0.];
    let mut controls = vec![points[0]];
    let mut distance = 0.;
    for (i, &width) in widths.iter().enumerate() {
        let next = i + 1;
        controls.extend([
            add(points[i], mul(tangents[i], width / 3.)),
            sub(points[next], mul(tangents[next], width / 3.)),
            points[next],
        ]);
        if next < n - 1 {
            distance += width;
            breaks.extend([distance / total; 3]);
        }
    }
    let knots = [vec![0.; 3], breaks, vec![1.; 4]].concat();
    Some((controls, knots))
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
        let world = |p| add(model_origin, world_vector(p));
        let shape = (|| Some(match curve["type"].as_str()? {
            "line" => Shape::Line(world(sketch_point(&curve["start_at"])?), world(sketch_point(&curve["end_at"])?)),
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
            "spline" => {
                let spline = Spline::from_curve(curve, world)?;
                if cartesian(*spline.points.first()?) == cartesian(*spline.points.last()?) {
                    return None;
                }
                let derivative = spline.derivative()?;
                Shape::Spline(spline, derivative)
            }
            _ => return None,
        }))().ok_or_else(|| spine_error(format!("Curve {id} needs a line, circular arc, or open spline with valid fit or control points.")))?;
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
            Shape::Spline(s, _) => s.points.iter().all(|&point| on_plane(cartesian(point))),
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
            Shape::Spline(s, d) => spline_at(s, d, t, false),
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

    fn span_bounds(&self) -> Result<Vec<f64>, PluginError> {
        let Shape::Spline(s, d) = &self.shape else {
            return Ok(vec![0., 1.]);
        };
        let mut knots = s.knots[s.degree..=s.points.len()].to_vec();
        knots.dedup();
        for &t in &knots[1..knots.len() - 1] {
            let left = spline_at(s, d, t, true).1;
            let right = spline_at(s, d, t, false).1;
            let a = norm(left);
            let b = norm(right);
            if a < 1e-9 || b < 1e-9 || dot(mul(left, 1. / a), mul(right, 1. / b)) < ANGLE_TOL.cos()
            {
                return Err(spine_error(format!(
                    "Curve {} has a tangent break within the spline. Smooth the curve.",
                    self.id
                )));
            }
        }
        if self.reverse {
            knots.reverse();
            knots.iter_mut().for_each(|t| *t = 1. - *t);
        }
        Ok(knots)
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
    support_end_clearance: f64,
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
        let bounds = c.span_bounds()?;
        for span in bounds.windows(2) {
            subdivide(
                c,
                i,
                [span[0], span[1]],
                1e-5 / (curves.len() * (bounds.len() - 1)) as f64,
                0,
                &mut spans,
                &mut length,
            )?;
        }
    }
    if !precise_mm(length) || length < LINEAR_MM {
        return Err(spine_error("The spine is too short to place stations."));
    }
    let setback = if support.is_some() && config.count > 1 {
        support_end_clearance
    } else {
        0.
    };
    if length - 2. * setback < LINEAR_MM {
        return Err(spine_error(
            "The path is too short to leave stock beside both end slots. Extend the path or use thinner material.",
        ));
    }

    let mut tangent = curves[0].unit(0.)?;
    let mut up = config.first_slice_up(tangent)?;
    let mut cursor = 0;
    let (sin, cos) = config.roll.sin_cos();
    let stations = (0..config.count)
        .map(|i| {
            let distance = if config.count == 1 {
                length / 2.
            } else {
                setback + (length - 2. * setback) * i as f64 / (config.count - 1) as f64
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
                false,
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
    fn curved_automatic_orientation_handles_vertical_starts_and_preserves_manual_choices() {
        let auto = Config::new(&json!({})).unwrap();
        assert_eq!(auto.first_slice_up(VERTICAL).unwrap(), HORIZONTAL_Y);
        assert_eq!(auto.first_slice_up(HORIZONTAL_Y).unwrap(), VERTICAL);
        let near_vertical = normalize_unchecked([0., 0.01, 1.]);
        assert_eq!(auto.first_slice_up(near_vertical).unwrap(), HORIZONTAL_X);
        let manual = Config::new(&json!({"curved_reference":"World Z"})).unwrap();
        let error = manual.first_slice_up(VERTICAL).unwrap_err();
        assert!(plugin_error_message(&error).contains("Set Top of first slice to Automatic"));
        let manual = Config::new(&json!({"curved_reference":"World Y"})).unwrap();
        assert_eq!(manual.first_slice_up(VERTICAL).unwrap(), HORIZONTAL_Y);
    }

    #[test]
    fn curved_splines_match_native_step_points_and_tangents() {
        let fit_points = json!([[0, 0], [12, 3], [30, 16], [50, 6]]);
        let handles = json!([
            {"at":[4.144568440041343, 0.5188004770731964]},
            {"at":[17.186033139537336, 10.742506569474333]},
            {"at":[36.09657730870737, 17.30778600040918]},
            {"at":[43.059033007664894, 11.656197787650456]}
        ]);
        // Positions and derivatives at 42% of the knot domain in SolidCraft's exact STEP curves.
        let cases = [
            (
                json!({"control":true,"degree":4,"points_at":[[0,0],[4,2],[9,9],[17,0],[28,10],[40,9],[50,3]]}),
                [14.87295418, 5.03436796, 0.],
                [35.815716, -3.630048, 0.],
            ),
            (
                json!({"control":false,"degree":3,"points_at":fit_points,"tangent_handles":[]}),
                [21.565999877554685, 10.646296814255548, 0.],
                [44.65606368675279, 40.346494253378296, 0.],
            ),
            (
                json!({"control":false,"degree":3,"points_at":fit_points,"tangent_handles":handles}),
                [21.565999877554685, 12.955326512629284, 0.],
                [44.656063686752795, 27.072982906958625, 0.],
            ),
        ];
        for (mut curve, expected_point, expected_tangent) in cases {
            curve["periodic"] = json!(false);
            let Some(s) = Spline::from_curve(&curve, |[x, y]| [x, y, 0.]) else {
                panic!("could not read native spline: {curve}");
            };
            let d = s.derivative().unwrap();
            let (point, tangent) = spline_at(&s, &d, 0.42, false);
            assert!(norm(sub(point, expected_point)) < 1e-8, "{point:?}");
            assert!(norm(sub(tangent, expected_tangent)) < 1e-8, "{tangent:?}");
        }
    }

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
