use super::*;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PANELS: usize = 128;
const MAX_WORK: usize = 200_000;
const WELD: f64 = 0.000001;
thread_local! { static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
fn spend() -> Result<(), PluginError> {
    let used = WORK.get().saturating_add(1);
    WORK.set(used);
    if used > MAX_WORK {
        return Err(bad(
            "Folded geometry exceeded its work limit. Add seams or simplify the source.",
        ));
    }
    Ok(())
}
type P2 = [f64; 2];
type P3 = [f64; 3];

pub(super) const SETTINGS: &[&str] = &[
    "folded_tab_width_mm",
    "folded_tab_depth_mm",
    "folded_tab_taper_mm",
];
pub(super) const FIELDS: &[&str] = &[
    "folded_advanced",
    "folded_cut_edges",
    "folded_edge",
    "folded_edge_kind",
    "folded_tab_side",
    "folded_tab_width_mm",
    "folded_tab_depth_mm",
    "folded_tab_taper_mm",
    "folded_apply_edge",
    "folded_cad_edges",
    "folded_state",
];

pub(super) fn active(p: &Value) -> bool {
    p["slice_mode"] == "Folded panels"
}
fn bad(reason: impl std::fmt::Display) -> PluginError {
    invalid("folded_cut_edges", reason)
}
fn sub3(a: P3, b: P3) -> P3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul3(a: P3, s: f64) -> P3 {
    a.map(|v| v * s)
}
fn unit(a: P3) -> Result<P3, PluginError> {
    let n = dot(a, a).sqrt();
    if n <= WELD || !n.is_finite() {
        return Err(bad("Degenerate panel or edge."));
    }
    Ok(mul3(a, 1. / n))
}
fn dist(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn area(p: &[P2]) -> f64 {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .take(p.len())
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        / 2.
}
fn normal(vertices: &[P3], ids: &[usize]) -> Result<P3, PluginError> {
    let mut n = [0.; 3];
    for (a, b) in ids.iter().zip(ids.iter().cycle().skip(1)).take(ids.len()) {
        let c = cross(vertices[*a], vertices[*b]);
        for i in 0..3 {
            n[i] += c[i];
        }
    }
    unit(n)
}
fn edges_of(ids: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    ids.iter()
        .zip(ids.iter().cycle().skip(1))
        .take(ids.len())
        .map(|(&a, &b)| (a, b))
}
fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}
fn edge_id(i: usize) -> String {
    format!("E{:02}", i + 1)
}
fn face_id(i: usize) -> String {
    format!("F-{}", i + 1)
}

#[derive(Clone, Debug)]
struct Panel {
    ids: Vec<usize>,
    normal: P3,
}
#[derive(Clone, Debug)]
struct Edge {
    ends: (usize, usize),
    faces: Vec<usize>,
}
#[derive(Clone, Debug)]
struct Topology {
    vertices: Vec<P3>,
    panels: Vec<Panel>,
    edges: Vec<Edge>,
    pick_scale: Option<(P3, P3)>,
}

impl Topology {
    fn new(vertices: Vec<P3>, polygons: Vec<Vec<usize>>, merge: bool) -> Result<Self, PluginError> {
        WORK.set(0);
        if vertices.len() > 8192 || polygons.len() > 16384 || polygons.is_empty() {
            return Err(bad(
                "Empty or excessive geometry: host bounds are 8192 vertices and 16384 triangles.",
            ));
        }
        let mut keys = BTreeMap::new();
        let mut original = Vec::new();
        for p in &vertices {
            if p.iter().any(|v| !v.is_finite() || v.abs() > 1e9) {
                return Err(bad("Invalid panel coordinates."));
            }
            let k = p.map(|x| (x / WELD).round() as i64);
            keys.insert(k, 0usize);
            original.push(k);
        }
        let vertices: Vec<P3> = keys.keys().map(|k| k.map(|v| v as f64 * WELD)).collect();
        for (i, v) in keys.values_mut().enumerate() {
            *v = i;
        }
        let remap: Vec<usize> = original.iter().map(|k| keys[k]).collect();
        let mut panels = Vec::new();
        for polygon in polygons {
            if polygon.len() < 3
                || polygon.len() > 1024
                || polygon.iter().any(|i| *i >= remap.len())
            {
                return Err(bad(
                    "Invalid panel vertex indices or excessive panel boundary.",
                ));
            }
            let ids: Vec<_> = polygon.iter().map(|i| remap[*i]).collect();
            if ids.iter().copied().collect::<BTreeSet<_>>().len() != ids.len() {
                return Err(bad("Degenerate or repeated panel vertices."));
            }
            let n = normal(&vertices, &ids)?;
            if ids
                .iter()
                .any(|&i| dot(sub3(vertices[i], vertices[ids[0]]), n).abs() > LINEAR_MM)
            {
                return Err(bad(
                    "A panel is not planar. Use an explicitly faceted mesh.",
                ));
            }
            panels.push(Panel { ids, normal: n });
        }
        let incidences = Self::incidences(&panels)?;
        if merge {
            let mut parents: Vec<usize> = (0..panels.len()).collect();
            let mut members: Vec<Vec<usize>> = (0..panels.len()).map(|i| vec![i]).collect();
            fn root(p: &[usize], mut i: usize) -> usize {
                while p[i] != i {
                    i = p[i];
                }
                i
            }
            for entries in incidences.values().filter(|e| e.len() == 2) {
                let (a, b) = (entries[0].0, entries[1].0);
                if dot(panels[a].normal, panels[b].normal) >= (0.01f64.to_radians()).cos()
                    && dot(
                        sub3(vertices[panels[b].ids[0]], vertices[panels[a].ids[0]]),
                        panels[a].normal,
                    )
                    .abs()
                        <= LINEAR_MM
                {
                    let mut ra = root(&parents, a);
                    let mut rb = root(&parents, b);
                    if ra == rb {
                        continue;
                    }
                    if members[ra].len() < members[rb].len() {
                        std::mem::swap(&mut ra, &mut rb);
                    }
                    let origin = vertices[panels[ra].ids[0]];
                    let n = panels[ra].normal;
                    if members[rb].iter().any(|&i| {
                        dot(n, panels[i].normal) < (0.01f64.to_radians()).cos()
                            || panels[i]
                                .ids
                                .iter()
                                .any(|&v| dot(sub3(vertices[v], origin), n).abs() > LINEAR_MM)
                    }) {
                        continue;
                    }
                    parents[rb] = ra;
                    let moved = std::mem::take(&mut members[rb]);
                    members[ra].extend(moved);
                }
            }
            let mut groups: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
            for (i, p) in panels.iter().enumerate() {
                let r = root(&parents, i);
                for (a, b) in edges_of(&p.ids) {
                    if !incidences[&key(a, b)]
                        .iter()
                        .any(|(j, _)| *j != i && root(&parents, *j) == r)
                    {
                        groups.entry(r).or_default().push((a, b));
                    }
                }
            }
            panels = groups.into_iter().map(|(i,mut boundary)| {
                let first = boundary.pop().ok_or_else(||bad("Empty coplanar panel."))?;
                let mut ids = vec![first.0]; let mut end = first.1;
                while end != ids[0] {
                    if ids.len() > 1024 { return Err(bad("Panel boundary exceeds 1024 edges.")); }
                    ids.push(end);
                    let at = boundary.iter().position(|(a,_)| *a == end).ok_or_else(||bad("Broken panel boundary."))?;
                    end = boundary.swap_remove(at).1;
                }
                if !boundary.is_empty() { return Err(bad("Panels with holes or multiple boundary loops are not supported. Separate them into simple panels.")); }
                Ok(Panel { ids, normal:panels[i].normal })
            }).collect::<Result<Vec<_>,PluginError>>()?;
        }
        if panels.len() > MAX_PANELS {
            return Err(bad(
                "Folded panels supports at most 128 planar panels. Simplify the source first.",
            ));
        }
        panels.sort_by_key(|p| {
            let mut v = p.ids.clone();
            v.sort();
            v
        });
        let edges = Self::incidences(&panels)?
            .into_iter()
            .map(|(ends, entries)| Edge {
                ends,
                faces: entries.into_iter().map(|e| e.0).collect(),
            })
            .collect();
        let topology = Self {
            vertices,
            panels,
            edges,
            pick_scale: None,
        };
        for i in 0..topology.panels.len() {
            triangulate(&topology.root(i))?;
        }
        Ok(topology)
    }
    fn incidences(
        panels: &[Panel],
    ) -> Result<BTreeMap<(usize, usize), Vec<(usize, bool)>>, PluginError> {
        let mut edges: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (i, p) in panels.iter().enumerate() {
            for (a, b) in edges_of(&p.ids) {
                edges.entry(key(a, b)).or_default().push((i, a < b));
            }
        }
        for e in edges.values() {
            if e.len() > 2 {
                return Err(bad(
                    "Non-manifold edge: more than two panels meet. Repair the source.",
                ));
            }
            if e.len() == 2 && e[0].1 == e[1].1 {
                return Err(bad(
                    "Inconsistent panel winding or duplicate faces. Orient the source consistently.",
                ));
            }
        }
        Ok(edges)
    }
    fn root(&self, face: usize) -> Vec<P2> {
        let p = &self.panels[face];
        let origin = self.vertices[p.ids[0]];
        let x = unit(sub3(self.vertices[p.ids[1]], origin)).unwrap_or([1., 0., 0.]);
        let y = cross(p.normal, x);
        p.ids
            .iter()
            .map(|&i| {
                let v = sub3(self.vertices[i], origin);
                [dot(v, x), dot(v, y)]
            })
            .collect()
    }
    fn midpoint(&self, i: usize) -> P3 {
        let e = &self.edges[i];
        std::array::from_fn(|j| (self.vertices[e.ends.0][j] + self.vertices[e.ends.1][j]) / 2.)
    }
    fn signature(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        json!([
            self.vertices,
            self.panels.iter().map(|p| &p.ids).collect::<Vec<_>>()
        ])
        .to_string()
        .hash(&mut h);
        format!("{:016x}", h.finish())
    }
    fn point(&self, face: usize, coords: &[P2], vertex: usize) -> Result<P2, PluginError> {
        self.panels[face]
            .ids
            .iter()
            .position(|&i| i == vertex)
            .map(|i| coords[i])
            .ok_or_else(|| bad("Missing shared edge vertex."))
    }
    fn across(
        &self,
        parent: usize,
        coords: &[P2],
        child: usize,
        edge: usize,
    ) -> Result<Vec<P2>, PluginError> {
        let (a, b) = self.edges[edge].ends;
        let p = self.point(parent, coords, a)?;
        let q = self.point(parent, coords, b)?;
        let len = dist(p, q);
        let x2 = [(q[0] - p[0]) / len, (q[1] - p[1]) / len];
        let x = unit(sub3(self.vertices[b], self.vertices[a]))?;
        let y = cross(self.panels[child].normal, x);
        let side = if edges_of(&self.panels[parent].ids).any(|e| e == (a, b)) {
            area(coords).signum()
        } else {
            -area(coords).signum()
        };
        let child_side = if edges_of(&self.panels[child].ids).any(|e| e == (a, b)) {
            1.
        } else {
            -1.
        };
        let sign = if side * child_side > 0. { -1. } else { 1. };
        Ok(self.panels[child]
            .ids
            .iter()
            .map(|&i| {
                let v = sub3(self.vertices[i], self.vertices[a]);
                let u = dot(v, x);
                let w = dot(v, y) * sign;
                [p[0] + x2[0] * u - x2[1] * w, p[1] + x2[1] * u + x2[0] * w]
            })
            .collect())
    }
    fn angle(&self, edge: usize) -> f64 {
        let e = &self.edges[edge];
        if e.faces.len() != 2 {
            return 0.;
        }
        let (a, b) = (e.faces[0], e.faces[1]);
        let forward = edges_of(&self.panels[a].ids).any(|p| p == e.ends);
        let axis =
            unit(sub3(self.vertices[e.ends.1], self.vertices[e.ends.0])).unwrap_or([1., 0., 0.]);
        let n = self.panels[a].normal;
        let m = self.panels[b].normal;
        (dot(axis, cross(n, m)) * if forward { 1. } else { -1. })
            .atan2(dot(n, m))
            .to_degrees()
    }
}

fn triangulate(poly: &[P2]) -> Result<Vec<[P2; 3]>, PluginError> {
    let mut ids: Vec<_> = (0..poly.len()).collect();
    if area(poly) < 0. {
        ids.reverse();
    }
    let mut out = Vec::new();
    let mut work = 0;
    while ids.len() > 3 {
        let mut found = false;
        for i in 0..ids.len() {
            work += 1;
            if work > MAX_WORK {
                return Err(bad("Panel triangulation exceeded the work limit."));
            }
            let a = ids[(i + ids.len() - 1) % ids.len()];
            let b = ids[i];
            let c = ids[(i + 1) % ids.len()];
            if orientation(poly[a], poly[b], poly[c]) <= 1e-10 {
                continue;
            }
            if ids.iter().any(|&j| {
                j != a
                    && j != b
                    && j != c
                    && orientation(poly[a], poly[b], poly[j]) >= -1e-10
                    && orientation(poly[b], poly[c], poly[j]) >= -1e-10
                    && orientation(poly[c], poly[a], poly[j]) >= -1e-10
            }) {
                continue;
            }
            out.push([poly[a], poly[b], poly[c]]);
            ids.remove(i);
            found = true;
            break;
        }
        if !found {
            return Err(bad("Self-crossing or degenerate panel boundary."));
        }
    }
    if ids.len() != 3 || orientation(poly[ids[0]], poly[ids[1]], poly[ids[2]]) <= 1e-10 {
        return Err(bad("Zero-area panel."));
    }
    out.push([poly[ids[0]], poly[ids[1]], poly[ids[2]]]);
    Ok(out)
}
fn triangle_overlap(a: &[P2; 3], b: &[P2; 3]) -> bool {
    let mut p = a.to_vec();
    for i in 0..3 {
        let (u, v) = (b[i], b[(i + 1) % 3]);
        let mut q = Vec::new();
        for (a, c) in p.iter().zip(p.iter().cycle().skip(1)).take(p.len()) {
            let da = orientation(u, v, *a);
            let dc = orientation(u, v, *c);
            if da >= 0. {
                q.push(*a);
            }
            if (da >= 0.) != (dc >= 0.) {
                let t = da / (da - dc);
                q.push([a[0] + t * (c[0] - a[0]), a[1] + t * (c[1] - a[1])]);
            }
        }
        p = q;
        if p.len() < 3 {
            return false;
        }
    }
    area(&p).abs() > LINEAR_MM * LINEAR_MM
}
fn overlaps(a: &[P2], b: &[P2]) -> Result<bool, PluginError> {
    let aa = triangulate(a)?;
    let bb = triangulate(b)?;
    for a in &aa {
        for b in &bb {
            spend()?;
            if triangle_overlap(a, b) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn source_interference(t: &Topology) -> Result<(), PluginError> {
    let mut triangles = Vec::new();
    for (i, p) in t.panels.iter().enumerate() {
        let flat = t.root(i);
        triangles.push(
            triangulate(&flat)?
                .into_iter()
                .map(|tri| {
                    tri.map(|q| {
                        let j = flat.iter().position(|v| dist(*v, q) < WELD).unwrap_or(0);
                        t.vertices[p.ids[j]]
                    })
                })
                .collect::<Vec<_>>(),
        );
    }
    fn hit(a: P3, b: P3, tri: &[P3; 3]) -> bool {
        let n = cross(sub3(tri[1], tri[0]), sub3(tri[2], tri[0]));
        let da = dot(sub3(a, tri[0]), n);
        let db = dot(sub3(b, tri[0]), n);
        if (da - db).abs() < 1e-12 {
            return false;
        }
        let u = da / (da - db);
        let length = dot(sub3(a, b), sub3(a, b)).sqrt();
        if u <= LINEAR_MM / length || u >= 1. - LINEAR_MM / length {
            return false;
        }
        let q = std::array::from_fn(|i| a[i] + u * (b[i] - a[i]));
        for i in 0..3 {
            if dot(cross(sub3(tri[(i + 1) % 3], tri[i]), sub3(q, tri[i])), n) < -1e-7 {
                return false;
            }
        }
        true
    }
    let mut work = 0;
    for i in 0..t.panels.len() {
        for j in i + 1..t.panels.len() {
            let a = &t.panels[i];
            let b = &t.panels[j];
            if dot(a.normal, b.normal).abs() > (0.01f64.to_radians()).cos()
                && dot(sub3(t.vertices[b.ids[0]], t.vertices[a.ids[0]]), a.normal).abs()
                    <= LINEAR_MM
            {
                let origin = t.vertices[a.ids[0]];
                let x = unit(sub3(t.vertices[a.ids[1]], origin))?;
                let y = cross(a.normal, x);
                let bp: Vec<_> = b
                    .ids
                    .iter()
                    .map(|&v| {
                        let q = sub3(t.vertices[v], origin);
                        [dot(q, x), dot(q, y)]
                    })
                    .collect();
                if overlaps(&t.root(i), &bp)? {
                    return Err(bad(format!(
                        "Source panels {} and {} overlap.",
                        face_id(i),
                        face_id(j)
                    )));
                }
            } else {
                for ta in &triangles[i] {
                    for tb in &triangles[j] {
                        work += 1;
                        spend()?;
                        if work > MAX_WORK {
                            return Err(bad(
                                "Source interference check exceeded its work limit. Simplify the source.",
                            ));
                        }
                        if (0..3).any(|k| {
                            hit(ta[k], ta[(k + 1) % 3], tb) || hit(tb[k], tb[(k + 1) % 3], ta)
                        }) {
                            return Err(bad(format!(
                                "Source panels {} and {} intersect. Repair the source before unfolding.",
                                face_id(i),
                                face_id(j)
                            )));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Net {
    panels: BTreeMap<usize, Vec<P2>>,
}
#[derive(Clone, Debug)]
struct Unfolded {
    nets: Vec<Net>,
    folds: BTreeSet<usize>,
}

fn requested_cuts(t: &Topology, text: &str) -> Result<Option<BTreeSet<usize>>, PluginError> {
    if text.trim().is_empty() || text.trim() == "Automatic" {
        return Ok(None);
    }
    let mut out = BTreeSet::new();
    for s in text.split(',').map(str::trim) {
        let i = s
            .strip_prefix('E')
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|i| *i > 0 && *i <= t.edges.len())
            .ok_or_else(|| bad(format!("Unknown edge {s}. Use the numbered edge list.")))?
            - 1;
        if t.edges[i].faces.len() != 2 {
            return Err(bad(format!(
                "{} is already an open border, so it needs no cut seam. This source has {} panels. Use Automatic or choose a shared connection in Inspect or edit seam; IDs differ between sources.",
                edge_id(i),
                t.panels.len()
            )));
        }
        out.insert(i);
    }
    Ok(Some(out))
}
fn unfold(
    t: &Topology,
    cuts: Option<&BTreeSet<usize>>,
    overrides: &BTreeMap<usize, bool>,
) -> Result<Unfolded, PluginError> {
    let mut placed = BTreeSet::new();
    let mut folds = BTreeSet::new();
    let mut nets = Vec::new();
    let mut work = 0;
    for root in 0..t.panels.len() {
        if placed.contains(&root) {
            continue;
        }
        let mut net = Net {
            panels: BTreeMap::from([(root, t.root(root))]),
        };
        placed.insert(root);
        let mut stack = vec![root];
        while let Some(parent) = stack.pop() {
            for (ei, e) in t.edges.iter().enumerate() {
                work += 1;
                if work > MAX_WORK {
                    return Err(bad(
                        "Unfolding exceeded the work limit. Add cut seams or simplify the source.",
                    ));
                }
                if e.faces.len() != 2 || !e.faces.contains(&parent) {
                    continue;
                }
                let child = if e.faces[0] == parent {
                    e.faces[1]
                } else {
                    e.faces[0]
                };
                let explicit = cuts.is_some() || overrides.get(&ei) == Some(&false);
                let cut = overrides
                    .get(&ei)
                    .copied()
                    .unwrap_or_else(|| cuts.is_some_and(|c| c.contains(&ei)));
                if cut || folds.contains(&ei) {
                    continue;
                }
                if placed.contains(&child) {
                    if explicit {
                        return Err(bad(format!(
                            "{} closes a fold cycle. Cut another edge.",
                            edge_id(ei)
                        )));
                    }
                    continue;
                }
                let points = t.across(parent, &net.panels[&parent], child, ei)?;
                let mut clash = false;
                for poly in net.panels.values() {
                    if overlaps(poly, &points)? {
                        clash = true;
                        break;
                    }
                }
                if clash {
                    if explicit {
                        return Err(bad(format!(
                            "Unfolded panels overlap at {}. Cut this edge or choose another net.",
                            edge_id(ei)
                        )));
                    }
                    continue;
                }
                net.panels.insert(child, points);
                folds.insert(ei);
                placed.insert(child);
                stack.push(child);
            }
        }
        nets.push(net);
    }
    for (&ei, &cut) in overrides {
        if !cut && !folds.contains(&ei) {
            return Err(bad(format!(
                "Cannot fold {} with these seams. Rejoin a connecting edge or clear the override.",
                edge_id(ei)
            )));
        }
    }
    if placed.len() != t.panels.len() {
        return Err(bad("Incomplete net: not every panel was placed."));
    }
    Ok(Unfolded { nets, folds })
}

#[derive(Clone, Copy, Debug)]
struct Tab {
    width: f64,
    depth: f64,
    taper: f64,
}
impl Tab {
    fn new(p: &Value) -> Result<Self, PluginError> {
        let tab = Self {
            width: positive(p, "folded_tab_width_mm", 20.)?,
            depth: positive(p, "folded_tab_depth_mm", 6.)?,
            taper: nonnegative(p, "folded_tab_taper_mm", 2.)?,
        };
        if tab.width > 1000. || tab.depth > 1000. || tab.taper * 2. + LINEAR_MM >= tab.width {
            return Err(invalid(
                "folded_tab_taper_mm",
                "Tab taper must leave a positive tip width; dimensions must not exceed 1000 mm.",
            ));
        }
        Ok(tab)
    }
    fn polygon(self, a: P2, b: P2) -> Result<Vec<P2>, PluginError> {
        let len = dist(a, b);
        if self.width + 2. * LINEAR_MM >= len {
            return Err(invalid(
                "folded_tab_width_mm",
                format!(
                    "Tab width {:.3} mm does not fit the {:.3} mm edge.",
                    self.width, len
                ),
            ));
        }
        let x = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let at = |s: f64, d: f64| [a[0] + x[0] * s + x[1] * d, a[1] + x[1] * s - x[0] * d];
        let left = (len - self.width) / 2.;
        let right = (len + self.width) / 2.;
        Ok(vec![
            at(left, 0.),
            at(left + self.taper, self.depth),
            at(right - self.taper, self.depth),
            at(right, 0.),
        ])
    }
}

fn load(p: &Value, body: &Value) -> Result<Topology, PluginError> {
    let name = body["name"]
        .as_str()
        .ok_or_else(|| bad("Missing source name."))?;
    let mut t = if is_mesh_body(body) {
        let (min, max) = bbox(body)?;
        let raw = run_json("model.mesh", json!({"body":name}))?;
        let tree = run_json("component.list", json!({"bodies":true,"compact":false}))?;
        let mesh = mesh_geometry(&raw, &tree, min, max)?;
        Topology::new(
            mesh.positions,
            mesh.triangles.into_iter().map(|t| t.to_vec()).collect(),
            true,
        )?
    } else {
        let raw_faces = run_json("model.faces", json!({"body":name}))?;
        let raw_edges = run_json("model.edges", json!({"body":name}))?;
        let faces = raw_faces["faces"]
            .as_array()
            .ok_or_else(|| bad("Host returned no faces."))?;
        if faces.is_empty() || faces.len() > MAX_PANELS {
            return Err(bad("Choose a body with 1 to 128 planar panels."));
        }
        let edges = raw_edges["edges"]
            .as_array()
            .ok_or_else(|| bad("Host returned no edges."))?;
        let mut vertices = Vec::new();
        let mut polygons = Vec::new();
        for face in faces {
            if face["exact"] != true || face["surface_type"] != "plane" {
                return Err(bad(
                    "Curved CAD faces are unsupported. Explicitly create a faceted mesh in SolidCraft first.",
                ));
            }
            let face_name = face["name"]
                .as_str()
                .ok_or_else(|| bad("Missing exact face identity."))?;
            let n = vec3(&face["plane_normal"])?;
            let mut segments = Vec::new();
            for edge in edges.iter().filter(|e| {
                e["name"]
                    .as_str()
                    .is_some_and(|s| s.split('|').any(|s| s == face_name))
            }) {
                let a = vec3(&edge["start"])?;
                let b = vec3(&edge["end"])?;
                let len = dot(sub3(a, b), sub3(a, b)).sqrt();
                if edge["length"]
                    .as_f64()
                    .is_none_or(|v| (v - len).abs() > LINEAR_MM)
                {
                    return Err(bad(
                        "Curved CAD edges are unsupported. Use simple planar polygon panels.",
                    ));
                }
                segments.push((a, b));
            }
            let first = segments.pop().ok_or_else(|| bad("Empty face boundary."))?;
            let mut points = vec![first.0];
            let mut end = first.1;
            while dot(sub3(end, points[0]), sub3(end, points[0])).sqrt() > LINEAR_MM {
                if points.len() > 1024 {
                    return Err(bad("Panel boundary exceeds 1024 edges."));
                }
                points.push(end);
                let at = segments
                    .iter()
                    .position(|(a, b)| {
                        dot(sub3(*a, end), sub3(*a, end)).sqrt() <= LINEAR_MM
                            || dot(sub3(*b, end), sub3(*b, end)).sqrt() <= LINEAR_MM
                    })
                    .ok_or_else(|| bad("Open or ambiguous CAD face boundary."))?;
                let (a, b) = segments.swap_remove(at);
                end = if dot(sub3(a, end), sub3(a, end)).sqrt() <= LINEAR_MM {
                    b
                } else {
                    a
                };
            }
            if !segments.is_empty() {
                return Err(bad(
                    "Panels with holes or multiple boundary loops must be separated into simple panels.",
                ));
            }
            let start = vertices.len();
            let mut ids: Vec<_> = (start..start + points.len()).collect();
            vertices.extend(points);
            if dot(normal(&vertices, &ids)?, n) < 0. {
                ids.reverse();
            }
            polygons.push(ids);
        }
        Topology::new(vertices, polygons, false)?
    };
    if let Some(factors) = size_factors(p, body)? {
        let (min, max) = bbox(body)?;
        let center = bbox_center(min, max);
        t.pick_scale = Some((center, factors));
        for v in &mut t.vertices {
            for i in 0..3 {
                v[i] = center[i] + (v[i] - center[i]) * factors[i];
            }
        }
        for panel in &mut t.panels {
            panel.normal = normal(&t.vertices, &panel.ids)?;
        }
    }
    Ok(t)
}

fn stored_state(p: &Value, t: &Topology, body: &str) -> Result<Value, PluginError> {
    let text = p["folded_state"].as_str().unwrap_or("");
    if text.len() > 60_000 {
        return Err(bad(
            "Edge settings exceed the size limit. Reset active settings.",
        ));
    }
    let mut s = if text.is_empty() {
        json!({})
    } else {
        serde_json::from_str::<Value>(text)
            .map_err(|_| bad("Invalid saved edge settings. Reset active settings."))?
    };
    if !s.is_object() {
        return Err(bad("Invalid saved edge settings."));
    }
    let signature = t.signature();
    if s.get("scope")
        .is_some_and(|v| v.as_str() != Some(signature.as_str()))
        || s.get("body").is_some_and(|v| v != body)
    {
        return Err(bad(
            "Source geometry changed. Reset active slice settings and review the numbered seams again.",
        ));
    }
    s["scope"] = json!(t.signature());
    s["body"] = json!(body);
    s["cuts"] = json!(p["folded_cut_edges"].as_str().unwrap_or("Automatic"));
    if !s["edges"].is_object() {
        s["edges"] = json!({});
    }
    if s["defaults"].is_null() || p["folded_edge"].as_str().unwrap_or("").is_empty() {
        let defaults = if s["defaults"].is_null()
            && p["folded_edge"].as_str().is_some_and(|id| !id.is_empty())
        {
            Tab::new(&json!({}))?
        } else {
            Tab::new(p)?
        };
        s["defaults"] =
            json!({"width":defaults.width,"depth":defaults.depth,"taper":defaults.taper});
    }
    if s["edges"].as_object().is_none_or(|o| {
        o.len() > t.edges.len()
            || o.keys()
                .any(|id| !t.edges.iter().enumerate().any(|(i, _)| edge_id(i) == *id))
    }) {
        return Err(bad(
            "Saved edge settings contain unknown edges. Reset active settings.",
        ));
    }
    for row in s["edges"].as_object().into_iter().flat_map(|o| o.values()) {
        let object = row
            .as_object()
            .ok_or_else(|| bad("Invalid saved edge record."))?;
        if object
            .keys()
            .any(|k| !["kind", "side", "width", "depth", "taper"].contains(&k.as_str()))
        {
            return Err(bad("Unexpected saved edge setting."));
        }
        for field in ["width", "depth", "taper"] {
            if let Some(value) = row.get(field) {
                if value
                    .as_f64()
                    .is_none_or(|v| !v.is_finite() || v < 0. || v > 1000.)
                {
                    return Err(bad("Invalid saved tab dimension."));
                }
            }
        }
    }
    if p["folded_apply_edge"] == true && p["folded_edge"].as_str().is_some_and(|id| !id.is_empty())
    {
        let id = p["folded_edge"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| bad("Choose an edge before applying edge settings."))?;
        let i = (0..t.edges.len())
            .find(|i| edge_id(*i) == id)
            .ok_or_else(|| bad("Unknown selected edge."))?;
        if t.edges[i].faces.len() != 2 {
            return Err(bad(
                "A free boundary has no mate. It cannot be folded or given a joining tab.",
            ));
        }
        let kind = p["folded_edge_kind"].as_str().unwrap_or("Automatic");
        let side = p["folded_tab_side"].as_str().unwrap_or("Automatic");
        if !["Automatic", "Cut", "Fold"].contains(&kind)
            || !["Automatic", "Face A", "Face B", "Off"].contains(&side)
        {
            return Err(bad("Invalid seam or tab side."));
        }
        let tab = Tab::new(p)?;
        s["edges"][id] =
            json!({"kind":kind,"side":side,"width":tab.width,"depth":tab.depth,"taper":tab.taper});
    }
    if let Some(picks) = p["folded_cad_edges"].as_array().filter(|a| !a.is_empty()) {
        for pick in picks {
            if pick["type"] != "edge" || pick["body"] != body {
                return Err(bad("Pick seam edges on the selected CAD body."));
            }
            let mut point = vec3(&pick["point"])?;
            if let Some((center, factors)) = t.pick_scale {
                for i in 0..3 {
                    point[i] = center[i] + (point[i] - center[i]) * factors[i];
                }
            }
            let found = t
                .edges
                .iter()
                .enumerate()
                .find(|(_, e)| {
                    let a = t.vertices[e.ends.0];
                    let d = sub3(t.vertices[e.ends.1], a);
                    let q = sub3(point, a);
                    let u = dot(q, d) / dot(d, d);
                    (-0.00001..=1.00001).contains(&u)
                        && dot(sub3(q, mul3(d, u)), sub3(q, mul3(d, u))).sqrt() <= LINEAR_MM
                })
                .map(|(i, _)| i)
                .ok_or_else(|| {
                    bad("Picked edge no longer matches the source. Clear picks and review seams.")
                })?;
            if t.edges[found].faces.len() != 2 {
                return Err(bad("Picked edge is a free boundary."));
            }
            let id = edge_id(found);
            if s["edges"].get(&id).is_none() {
                s["edges"][&id] = json!({"side":"Automatic"});
            }
            s["edges"][id]["kind"] = json!("Cut");
        }
    }
    let defaults = s["defaults"]
        .as_object()
        .ok_or_else(|| bad("Invalid saved tab defaults."))?;
    if defaults.len() != 3
        || ["width", "depth", "taper"].iter().any(|key| {
            defaults
                .get(*key)
                .and_then(Value::as_f64)
                .is_none_or(|v| !v.is_finite())
        })
    {
        return Err(bad(
            "Saved tab defaults must contain finite numeric width, depth and taper.",
        ));
    }
    Tab::new(
        &json!({"folded_tab_width_mm":s["defaults"]["width"],"folded_tab_depth_mm":s["defaults"]["depth"],"folded_tab_taper_mm":s["defaults"]["taper"]}),
    )?;
    for i in 0..t.edges.len() {
        if !s["edges"][edge_id(i)].is_null() {
            tab_for(&s, i)?;
        }
    }
    Ok(s)
}
fn overrides(t: &Topology, state: &Value) -> Result<BTreeMap<usize, bool>, PluginError> {
    let mut out = BTreeMap::new();
    for (i, e) in t.edges.iter().enumerate() {
        let row = &state["edges"][edge_id(i)];
        match row["kind"].as_str().unwrap_or("Automatic") {
            "Automatic" => {}
            "Cut" | "Fold" if e.faces.len() == 2 => {
                out.insert(i, row["kind"] == "Cut");
            }
            _ => return Err(bad("Invalid or boundary-edge seam override.")),
        }
    }
    Ok(out)
}
fn tab_for(state: &Value, i: usize) -> Result<(Tab, String), PluginError> {
    let row = &state["edges"][edge_id(i)];
    let defaults = &state["defaults"];
    let p = json!({"folded_tab_width_mm":row.get("width").unwrap_or(&defaults["width"]),"folded_tab_depth_mm":row.get("depth").unwrap_or(&defaults["depth"]),"folded_tab_taper_mm":row.get("taper").unwrap_or(&defaults["taper"])});
    let side = row["side"].as_str().unwrap_or("Automatic");
    if !["Automatic", "Face A", "Face B", "Off"].contains(&side) {
        return Err(bad("Invalid stored tab side."));
    }
    Ok((Tab::new(&p)?, side.into()))
}

#[derive(Clone)]
struct NetTab {
    edge: usize,
    face: usize,
    polygon: Vec<P2>,
}
#[derive(Clone)]
struct Fabrication {
    plan: Unfolded,
    tabs: Vec<NetTab>,
}
fn fabricate(
    t: &Topology,
    cuts: Option<&BTreeSet<usize>>,
    state: &Value,
) -> Result<Fabrication, PluginError> {
    let plan = unfold(t, cuts, &overrides(t, state)?)?;
    let mut tabs: Vec<NetTab> = Vec::new();
    for (i, e) in t.edges.iter().enumerate() {
        if e.faces.len() != 2 || plan.folds.contains(&i) {
            continue;
        }
        let (tab, side) = tab_for(state, i)?;
        if side == "Off" {
            continue;
        }
        let candidates: Vec<_> = match side.as_str() {
            "Face A" => vec![e.faces[0]],
            "Face B" => vec![e.faces[1]],
            _ => e.faces.clone(),
        };
        let mut selected = None;
        for face in candidates {
            let net = plan
                .nets
                .iter()
                .find(|n| n.panels.contains_key(&face))
                .ok_or_else(|| bad("Missing tab panel."))?;
            let points = &net.panels[&face];
            let panel = &t.panels[face];
            let (a, b) = edges_of(&panel.ids)
                .find(|(a, b)| key(*a, *b) == e.ends)
                .ok_or_else(|| bad("Missing tab edge."))?;
            let poly = tab.polygon(t.point(face, points, a)?, t.point(face, points, b)?)?;
            let mut clash = false;
            for p in net.panels.values() {
                if overlaps(&poly, p)? {
                    clash = true;
                    break;
                }
            }
            if !clash {
                for other in tabs.iter().filter(|tab| net.panels.contains_key(&tab.face)) {
                    if overlaps(&poly, &other.polygon)? {
                        clash = true;
                        break;
                    }
                }
            }
            if !clash {
                selected = Some(NetTab {
                    edge: i,
                    face,
                    polygon: poly,
                });
                break;
            }
        }
        tabs.push(selected.ok_or_else(||invalid("folded_tab_depth_mm",format!("Tab {} overlaps a panel or another tab. Choose the other side, reduce its width/depth, disable it or change the seam.",edge_id(i))))?);
    }
    Ok(Fabrication { plan, tabs })
}

fn line(layer: &str, a: P2, b: P2) -> DxfEntity {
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
fn note(text: &str, at: P2, height: f64) -> DxfEntity {
    let mut e = text_entity(text, at, height);
    e.layer = "FOLD_IDS".into();
    e
}
fn mean(p: &[P2]) -> P2 {
    [
        p.iter().map(|v| v[0]).sum::<f64>() / p.len() as f64,
        p.iter().map(|v| v[1]).sum::<f64>() / p.len() as f64,
    ]
}

fn label_clearance(poly: &[P2], at: P2) -> f64 {
    let mut inside = false;
    let mut clearance = f64::INFINITY;
    for (a, b) in poly
        .iter()
        .zip(poly.iter().cycle().skip(1))
        .take(poly.len())
    {
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        let d = [b[0] - a[0], b[1] - a[1]];
        let length2 = d[0] * d[0] + d[1] * d[1];
        let u = (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / length2).clamp(0., 1.);
        clearance = clearance.min(dist(at, [a[0] + u * d[0], a[1] + u * d[1]]));
    }
    if inside { clearance } else { 0. }
}

type LabelBox = (P2, P2);
fn fitted_label(
    text: &str,
    poly: &[P2],
    preferred: P2,
    desired: f64,
    occupied: &mut Vec<LabelBox>,
) -> Result<(P2, DxfEntity), PluginError> {
    let half_width = text.chars().count() as f64 * 0.65 / 2. + 0.15;
    let half_height: f64 = 0.65;
    let mut candidates = vec![preferred, mean(poly)];
    candidates.extend(triangulate(poly)?.iter().map(|t| mean(t)));
    let min = [
        poly.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
        poly.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
    ];
    let max = [
        poly.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
        poly.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
    ];
    for y in 1..8 {
        for x in 1..8 {
            candidates.push([
                min[0] + (max[0] - min[0]) * x as f64 / 8.,
                min[1] + (max[1] - min[1]) * y as f64 / 8.,
            ]);
        }
    }
    let mut best = None;
    for at in candidates {
        spend()?;
        let mut height = desired.min(label_clearance(poly, at) / half_width.hypot(half_height));
        for &(lo, hi) in occupied.iter() {
            let dx = (lo[0] - at[0]).max(at[0] - hi[0]).max(0.);
            let dy = (lo[1] - at[1]).max(at[1] - hi[1]).max(0.);
            height = height.min((dx / half_width).max(dy / half_height));
        }
        if height > 0.
            && best.as_ref().is_none_or(|(point, h): &(P2, f64)| {
                height > *h + LINEAR_MM
                    || ((height - *h).abs() <= LINEAR_MM
                        && dist(at, preferred) < dist(*point, preferred))
            })
        {
            best = Some((at, height));
        }
    }
    let (at, height) = best.ok_or_else(|| {
        bad(format!(
            "Cannot place label {text} inside its panel. Simplify the panel or change seams."
        ))
    })?;
    occupied.push((
        [at[0] - half_width * height, at[1] - half_height * height],
        [at[0] + half_width * height, at[1] + half_height * height],
    ));
    Ok((at, note(text, at, height)))
}

fn parts(t: &Topology, f: &Fabrication, kerf: f64) -> Result<Vec<DxfPart>, PluginError> {
    let mut parts = Vec::new();
    for (ni, net) in f.plan.nets.iter().enumerate() {
        let mut entities = Vec::new();
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let label = format!("N-{}", ni + 1);
        for (&face, coords) in &net.panels {
            let mut labels = Vec::new();
            let label_height = (area(coords).abs().sqrt() * 0.14).max(2.5);
            let (center, face_label) = fitted_label(
                &face_id(face),
                coords,
                mean(coords),
                label_height,
                &mut labels,
            )?;
            entities.push(face_label);
            if Some(&face) == net.panels.keys().next() {
                let at = [
                    center[0] * 0.7 + coords[0][0] * 0.3,
                    center[1] * 0.7 + coords[0][1] * 0.3,
                ];
                let (_, mut net_label) =
                    fitted_label(&label, coords, at, label_height * 1.15, &mut labels)?;
                net_label.layer = "PART_IDS".into();
                entities.push(net_label);
            }
            for (a, b) in edges_of(&t.panels[face].ids) {
                let ei = t
                    .edges
                    .iter()
                    .position(|e| e.ends == key(a, b))
                    .ok_or_else(|| bad("Missing boundary edge."))?;
                let pa = t.point(face, coords, a)?;
                let pb = t.point(face, coords, b)?;
                if f.plan.folds.contains(&ei) {
                    if t.edges[ei].faces[0] == face {
                        let layer = if t.angle(ei) >= 0. {
                            "FOLD_MOUNTAIN"
                        } else {
                            "FOLD_VALLEY"
                        };
                        entities.push(line(layer, pa, pb));
                    }
                    continue;
                }
                if let Some(tab) = f.tabs.iter().find(|tab| tab.face == face && tab.edge == ei) {
                    let mut path = vec![pa];
                    path.extend_from_slice(&tab.polygon);
                    path.push(pb);
                    for pair in path.windows(2) {
                        entities.push(line("OUTLINE", pair[0], pair[1]));
                    }
                    entities.push(line("TAB_FOLD", tab.polygon[0], tab.polygon[3]));
                } else {
                    entities.push(line("OUTLINE", pa, pb));
                }
                if t.edges[ei].faces.len() == 2 {
                    let mid = [(pa[0] + pb[0]) / 2., (pa[1] + pb[1]) / 2.];
                    let (_, seam_label) = fitted_label(
                        &edge_id(ei),
                        coords,
                        [
                            mid[0] * 0.5 + center[0] * 0.5,
                            mid[1] * 0.5 + center[1] * 0.5,
                        ],
                        (label_height * 0.75).max(1.8),
                        &mut labels,
                    )?;
                    entities.push(seam_label);
                }
            }
        }
        // Bounds include only through-cut geometry; guides remain within their parent net.
        for e in entities.iter().filter(|e| e.layer == "OUTLINE") {
            for (x, y) in [(10, 20), (11, 21)] {
                let value = |code| {
                    e.pairs
                        .iter()
                        .find(|p| p.0 == code)
                        .and_then(|p| p.1.parse::<f64>().ok())
                        .ok_or_else(|| bad("Invalid net coordinate."))
                };
                let p = [value(x)?, value(y)?];
                for i in 0..2 {
                    bounds[i] = bounds[i].min(p[i]);
                    bounds[i + 2] = bounds[i + 2].max(p[i]);
                }
            }
        }
        let mut part = DxfPart {
            slice: ni + 1,
            label,
            entities,
            min_x: bounds[0],
            min_y: bounds[1],
            max_x: bounds[2],
            max_y: bounds[3],
        };
        let rings = sheet_export::cut_rings(boundary_segments(
            part.entities.iter().filter(|e| e.layer == "OUTLINE"),
        )?)
        .map_err(|why| bad(format!("Net boundary: {why}")))?;
        let actual: f64 = rings.iter().map(|p| area(p)).sum::<f64>().abs();
        let expected = net.panels.values().map(|p| area(p).abs()).sum::<f64>()
            + f.tabs
                .iter()
                .filter(|tab| net.panels.contains_key(&tab.face))
                .map(|tab| area(&tab.polygon).abs())
                .sum::<f64>();
        if (actual - expected).abs() > LINEAR_MM.max(expected * 1e-8) {
            return Err(bad(
                "Net cut boundaries do not match panel/tab area. Choose different seams.",
            ));
        }
        offset_paths(&mut part, kerf)?;
        parts.push(part);
    }
    Ok(parts)
}

const NOMINAL_NOTICE: &str = "Nominal surface unfolding: stock thickness, glue fit and folding motion are not compensated or physically verified. Dry-fold and glue a scrap example before fabrication. Shared panel corners are intentional nominal contacts.";
fn files_requested(p: &Value) -> bool {
    [
        "export_individual",
        "export_combined",
        "export_zip",
        "export_preview_svg",
        "export_pdf",
        "export_eps",
        "export_assembly",
    ]
    .iter()
    .any(|k| p[*k] == true)
}
pub(super) fn validate_settings(p: &Value) -> Result<(), PluginError> {
    Tab::new(p).map(|_| ())
}

fn seam_choices(t: &Topology, plan: Option<&Unfolded>) -> Vec<Value> {
    let mut choices = vec![json!({"const":"","title":"Automatic layout / tab defaults"})];
    for (i, e) in t
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.faces.len() == 2)
    {
        let m = t.midpoint(i);
        let role = plan
            .map(|p| {
                if p.folds.contains(&i) {
                    "fold"
                } else {
                    "joining cut"
                }
            })
            .unwrap_or("connection");
        choices.push(json!({"const":edge_id(i),"title":format!("{} · {role} · {} / {} · ({:.3}, {:.3}, {:.3})",edge_id(i),face_id(e.faces[0]),face_id(e.faces[1]),m[0],m[1],m[2])}));
    }
    choices
}
fn effective(p: &Value, state: &Value) -> Value {
    let mut p = p.clone();
    p["folded_state"] = json!(state.to_string());
    p["folded_apply_edge"] = json!(false);
    p["folded_cad_edges"] = json!([]);
    for (field, key) in SETTINGS.iter().zip(["width", "depth", "taper"]) {
        p[*field] = state["defaults"][key].clone();
    }
    p["folded_edge"] = json!("");
    p["folded_edge_kind"] = json!("Automatic");
    p["folded_tab_side"] = json!("Automatic");
    p
}
fn review_revision(
    design: &Value,
    body: &str,
    t: &Topology,
    state: &Value,
    p: &Value,
) -> Result<String, PluginError> {
    use std::hash::{Hash, Hasher};
    if design["units"] != "mm" {
        return Err(invalid(
            "body",
            "Confirm model scale and set document units to mm before unfolding.",
        ));
    }
    let revision = design["revision"]
        .as_u64()
        .ok_or_else(|| bad("Missing document revision."))?;
    let mut hash = std::hash::DefaultHasher::new();
    let formats = [
        "export_individual",
        "export_combined",
        "export_zip",
        "export_preview_svg",
        "export_pdf",
        "export_eps",
        "export_assembly",
    ]
    .map(|key| p[key] == true);
    let stock = stock_sheet_size(p)?;
    json!({"revision":revision,"document":design["name"],"source":body,"geometry":t.signature(),"state":state,
        "cuts":requested_cuts(t,p["folded_cut_edges"].as_str().unwrap_or("Automatic"))?,
        "thickness":material_thickness(p)?,"path_kerf":path_kerf(p)?,"stock":[stock.0,stock.1],
        "sizing":p["sheet_sizing"].as_str().unwrap_or("Automatic"),"margin":nonnegative(p,"sheet_margin_mm",5.)?,
        "spacing":nonnegative(p,"part_spacing_mm",1.)?.max(nonnegative(p,"minimum_clearance_mm",0.)?),
        "rotation":p["stock_rotation"]!=false&&p["material_rotation"]!=false,"nesting":p["nesting_method"].as_str().unwrap_or("rectangles"),
        "formats":formats,"editable":p["create_editable_layout"]!=false,"prefix":safe_prefix(p["file_prefix"].as_str().unwrap_or("slice")),
        "action":p["output_action"].as_str().unwrap_or("Generate as new")}).to_string().hash(&mut hash);
    Ok(format!("{revision}-{:016x}", hash.finish()))
}
pub(super) fn dialog(
    p: &mut Value,
    patches: &mut serde_json::Map<String, Value>,
) -> Result<(), PluginError> {
    let explicit = p["folded_cut_edges"]
        .as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.trim() != "Automatic");
    patches.entry("folded_cut_edges").or_insert(json!({}))["visible"] =
        json!(explicit || p["folded_advanced"] == true);
    patches.entry("folded_advanced").or_insert(json!({}))["hint"] = json!(if explicit {
        "A complete manual seam list is active below. Set it to Automatic to return to automatic layout."
    } else {
        "Automatic chooses a flat net. A cut separates panels; a fold keeps them connected. Manual seam edits are optional."
    });
    for key in [
        "hollow_model",
        "open_faces",
        "shell_thickness_mm",
        "fit_tolerance_mm",
        "connect_slices",
        "set2_enabled",
        "validate_insertion",
        "find_assembly_order",
        "inspect_joint",
        "assembly_interlock_status",
        "cnc_bit_diameter_mm",
        "cnc_dogbones",
        "grain_direction",
        "minimum_wall_mm",
        "minimum_feature_mm",
        "minimum_piece_mm",
        "repair_limit_mm",
    ] {
        patches.entry(key).or_insert(json!({}))["visible"] = json!(false);
    }
    for key in [
        "split_parts",
        "split_joint",
        "split_direction",
        "split_max_pieces",
        "split_advanced",
        "split_seam",
        "split_override",
        "split_details",
        "split_finger_width_mm",
        "split_finger_depth_mm",
        "split_puzzle_head_mm",
        "split_puzzle_neck_mm",
        "split_puzzle_reach_mm",
        "split_alignment_arrows",
    ] {
        patches.entry(key).or_insert(json!({}))["visible"] = json!(false);
    }
    patches.insert("folded_state".into(), json!({"visible":false}));
    let selected = p["folded_edge"].as_str().is_some_and(|s| !s.is_empty());
    for key in ["folded_edge_kind", "folded_tab_side", "folded_apply_edge"] {
        patches.entry(key).or_insert(json!({}))["visible"] = json!(selected);
    }
    patches.insert("assembly_step".into(),json!({"hint":"0 shows all panels and the flat nets. Numbered steps follow the printed fold/join guide; folding motion remains unverified."}));
    let old = regeneration::previous()?;
    let design = regeneration::dialog_design(p, &old)?;
    let body = match regeneration::source(&design, p, &old) {
        Ok(body) => body,
        Err(error) => {
            patches.insert(
                "folded_cut_edges".into(),
                json!({"hint":plugin_error_message(&error)}),
            );
            return Ok(());
        }
    };
    regeneration::dialog(p, patches, &old, &design, body);
    let t = match load(p, body) {
        Ok(t) => t,
        Err(error) => {
            patches.insert(
                "folded_cut_edges".into(),
                json!({"hint":plugin_error_message(&error)}),
            );
            return Ok(());
        }
    };
    let name = body["name"].as_str().unwrap_or("");
    if p["reset_slice_mode"] != true
        && p["folded_state"].as_str().unwrap_or("").is_empty()
        && old["folded"]["scope"] == t.signature()
        && old["folded"]["body"] == name
    {
        p["folded_state"] = json!(old["folded"].to_string());
        if p["folded_cut_edges"].as_str().unwrap_or("Automatic") == "Automatic" {
            p["folded_cut_edges"] = old["folded"]["cuts"]
                .as_str()
                .map(|s| json!(s))
                .unwrap_or(json!("Automatic"));
            patches.entry("folded_cut_edges").or_insert(json!({}))["value"] =
                p["folded_cut_edges"].clone();
        }
    }
    patches.insert(
        "folded_edge".into(),
        json!({"choices":seam_choices(&t, None)}),
    );
    patches.entry("folded_cad_edges").or_insert(json!({}))["visible"] = json!(!is_mesh_body(body));
    let state = match stored_state(p, &t, name) {
        Ok(s) => s,
        Err(error) => {
            patches.entry("folded_cut_edges").or_insert(json!({}))["hint"] =
                json!(plugin_error_message(&error));
            return Ok(());
        }
    };
    patches.insert(
        "folded_state".into(),
        json!({"visible":false,"value":state.to_string()}),
    );
    let boundaries = t.edges.iter().filter(|e| e.faces.len() == 1).count();
    let cuts = requested_cuts(&t, p["folded_cut_edges"].as_str().unwrap_or("Automatic"));
    let plan = cuts
        .and_then(|cuts| unfold(&t, cuts.as_ref(), &overrides(&t, &state)?))
        .ok();
    patches.entry("folded_edge").or_insert(json!({}))["choices"] =
        json!(seam_choices(&t, plan.as_ref()));
    let selected_id = p["folded_edge"].as_str().unwrap_or("");
    let row = &state["edges"][selected_id];
    let selected_note = if selected_id.is_empty() {
        String::new()
    } else if row.is_null() {
        format!(" {selected_id}: uses tab defaults.")
    } else {
        format!(
            " {selected_id}: {} connection, tab {}. Saved width/depth/taper: {}/{}/{} mm. Editor values apply only when ticked.",
            row["kind"].as_str().unwrap_or("Automatic"),
            row["side"].as_str().unwrap_or("Automatic"),
            row.get("width").unwrap_or(&state["defaults"]["width"]),
            row.get("depth").unwrap_or(&state["defaults"]["depth"]),
            row.get("taper").unwrap_or(&state["defaults"]["taper"])
        )
    };
    patches.entry("folded_cut_edges").or_insert(json!({}))["hint"] = json!(format!(
        "{} panels · {} edges · {boundaries} free boundaries. Intentional separate pieces are allowed.{selected_note}",
        t.panels.len(),
        t.edges.len()
    ));
    patches.entry("folded_edge").or_insert(json!({}))["hint"] = json!(format!(
        "{} panels · {boundaries} open borders (already cut). {} At assembly step 0, the selected seam is magenta on the model and flat net; Face A is teal and Face B is blue. Selecting only inspects; enable Apply after choosing connection/tab settings. Clear Apply before inspecting another seam.{selected_note}",
        t.panels.len(),
        plan.as_ref()
            .map(|plan| format!("{} nets · {} folds.", plan.nets.len(), plan.folds.len()))
            .unwrap_or_else(|| "Layout needs review.".into())
    ));
    let resolved = effective(p, &state);
    let revision = review_revision(&design, name, &t, &state, &resolved)?;
    review_controls(patches, p, &revision, files_requested(p), Some(""));
    let guidance = patches["acknowledge_warnings"]["hint"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    patches.entry("acknowledge_warnings").or_insert(json!({}))["hint"] =
        json!(format!("WARNING: {NOMINAL_NOTICE} {guidance}"));
    Ok(())
}

fn metadata(t: &Topology, f: &Fabrication) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let net_for = |face| {
        f.plan
            .nets
            .iter()
            .position(|n| n.panels.contains_key(&face))
            .unwrap_or(0)
    };
    let panels=t.panels.iter().enumerate().map(|(i,p)|json!({"id":face_id(i),"net":format!("N-{}",net_for(i)+1),"vertices":p.ids.iter().map(|&v|t.vertices[v]).collect::<Vec<_>>(),"area_mm2":area(&t.root(i)).abs()})).collect();
    let mut folds = Vec::new();
    let mut joins = Vec::new();
    for (i, e) in t
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.faces.len() == 2)
    {
        let faces = e.faces.iter().map(|i| face_id(*i)).collect::<Vec<_>>();
        if f.plan.folds.contains(&i) {
            folds.push(json!({"id":edge_id(i),"faces":faces,"kind":if t.angle(i)>=0.{"mountain"}else{"valley"},"angle_deg":t.angle(i).abs(),"net":format!("N-{}",net_for(e.faces[0])+1)}));
        } else {
            let tab = f.tabs.iter().find(|tab| tab.edge == i);
            joins.push(json!({"id":edge_id(i),"faces":faces,"nets":e.faces.iter().map(|face|format!("N-{}",net_for(*face)+1)).collect::<Vec<_>>(),"tab_face":tab.map(|tab|face_id(tab.face)),"tab_polygon_mm":tab.map(|tab|&tab.polygon)}));
        }
    }
    (panels, folds, joins)
}
fn draw_polygon(
    name: &str,
    plane: Value,
    rings: &[Vec<P2>],
    thickness: f64,
) -> Result<(Vec<String>, String), PluginError> {
    let sketch = format!("{name} profile");
    let created_sketch = run_json(
        "sketch.create",
        json!({"name":sketch,"plane":plane,"frame":"world"}),
    )?;
    let sketch = created_sketch["name"]
        .as_str()
        .ok_or_else(|| bad("Host did not name the profile sketch."))?
        .to_owned();
    for ring in rings {
        let created = run_json("sketch.line", json!({"points":ring,"closed":true}))?;
        let curves = created["created"]["curves"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| bad("Host did not identify profile curves."))?;
        run_json(
            "sketch.constraint.fix",
            json!({"entities":curves,"fixed":true}),
        )?;
    }
    let solve = run_json("sketch.solve", json!({}))?;
    if solve["dof"] != 0 || solve["status"] != "solved" {
        return Err(bad("Generated panel profile did not solve completely."));
    }
    run_json("sketch.finish", json!({}))?;
    let reply = run_json(
        "solid.extrude",
        json!({"sketch":sketch,"distance":thickness,"name":name,"body_name":name,"operation":"new"}),
    )?;
    let body = reply["created_bodies"][0]
        .as_str()
        .ok_or_else(|| bad("Host did not create the panel body."))?
        .to_owned();
    let feature = reply["name"]
        .as_str()
        .ok_or_else(|| bad("Host did not name the panel feature."))?
        .to_owned();
    Ok((vec![sketch, feature], body))
}
fn seam_segments(
    t: &Topology,
    plan: &Unfolded,
    edge: usize,
) -> Result<Vec<(usize, P2, P2)>, PluginError> {
    let e = &t.edges[edge];
    let mut segments = Vec::new();
    for (ni, net) in plan.nets.iter().enumerate() {
        for &face in &e.faces {
            if plan.folds.contains(&edge) && face != e.faces[0] {
                continue;
            }
            if let Some(coords) = net.panels.get(&face) {
                segments.push((
                    ni,
                    t.point(face, coords, e.ends.0)?,
                    t.point(face, coords, e.ends.1)?,
                ));
            }
        }
    }
    Ok(segments)
}

fn draw_seam_marker(name: &str, plane: Value, a: P2, b: P2) -> Result<Vec<String>, PluginError> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = d[0].hypot(d[1]);
    let half_width = (length * 0.01).min(0.6);
    let n = [-d[1] / length * half_width, d[0] / length * half_width];
    let ring = vec![
        [a[0] + n[0], a[1] + n[1]],
        [b[0] + n[0], b[1] + n[1]],
        [b[0] - n[0], b[1] - n[1]],
        [a[0] - n[0], a[1] - n[1]],
    ];
    let (features, body) = draw_polygon(name, plane, &[ring], 0.15)?;
    run_json(
        "appearance.assign",
        json!({"bodies":[body],"color":"#ff20cf"}),
    )?;
    Ok(features)
}

fn render(
    t: &Topology,
    f: &Fabrication,
    parts: &[DxfPart],
    p: &Value,
    steps: &[Value],
    preview: bool,
    thickness: f64,
    source_max: P3,
) -> Result<(Vec<String>, Vec<String>), PluginError> {
    let step = integer(p, "assembly_step", 0)?;
    let visible = if preview && step > 0 {
        steps
            .get(step.min(steps.len()).saturating_sub(1))
            .and_then(|s| s["visible_panels"].as_array())
    } else {
        None
    };
    let mut features = Vec::new();
    let mut bodies = Vec::new();
    let selected_id = if preview && step > 0 {
        steps
            .get(step.min(steps.len()) - 1)
            .and_then(|s| s["edge"].as_str())
    } else {
        p["folded_edge"].as_str()
    };
    let selected = selected_id.and_then(|id| (0..t.edges.len()).find(|&i| edge_id(i) == id));
    for (i, panel) in t.panels.iter().enumerate() {
        checkpoint(false)?;
        let origin = t.vertices[panel.ids[0]];
        let x = unit(sub3(t.vertices[panel.ids[1]], origin))?;
        let y = cross(panel.normal, x);
        let name = regeneration::label(format!("Folded {}", face_id(i)));
        let (created, body) = draw_polygon(
            &name,
            json!({"origin":origin,"x_dir":x,"y_dir":y}),
            &[t.root(i)],
            -thickness,
        )?;
        features.extend(created);
        bodies.push(body.clone());
        if visible.is_some_and(|v| !v.contains(&json!(face_id(i)))) {
            run_json(
                "browser.visibility",
                json!({"items":[body],"visible":false}),
            )?;
        } else if selected.is_some_and(|e| t.edges[e].faces.contains(&i)) {
            run_json(
                "appearance.assign",
                json!({"bodies":[body],"color":if selected.is_some_and(|e| t.edges[e].faces[0] == i) { "#20b8aa" } else { "#4f83e0" }}),
            )?;
        }
    }
    if preview {
        if let Some(edge) = selected {
            let e = &t.edges[edge];
            let n = t.panels[e.faces[0]].normal;
            let a = t.vertices[e.ends.0];
            let d = sub3(t.vertices[e.ends.1], a);
            let x = unit(d)?;
            features.extend(draw_seam_marker(
                &format!("Folded selected {}", edge_id(edge)),
                json!({"origin":sub3(a,mul3(n,-0.2)),"x_dir":x,"y_dir":cross(n,x)}),
                [0., 0.],
                [dot(d, d).sqrt(), 0.],
            )?);
        }
        let segments = selected
            .map(|edge| seam_segments(t, &f.plan, edge))
            .transpose()?
            .unwrap_or_default();
        let mut offset = source_max[0] + 20.;
        for (ni, part) in parts.iter().enumerate() {
            let rings = sheet_export::cut_rings(boundary_segments(
                part.entities.iter().filter(|e| e.layer == "OUTLINE"),
            )?)
            .map_err(bad)?;
            let name = regeneration::label(format!("Folded net {}", part.label));
            let (created, _) = draw_polygon(
                &name,
                json!({"origin":[offset-part.min_x,-part.min_y,0.],"x_dir":[1,0,0],"y_dir":[0,1,0]}),
                &rings,
                thickness,
            )?;
            features.extend(created);
            for (mi, (_, a, b)) in segments.iter().filter(|(net, _, _)| *net == ni).enumerate() {
                features.extend(draw_seam_marker(
                    &format!("Folded flat seam {}-{}", ni+1, mi+1),
                    json!({"origin":[offset-part.min_x,-part.min_y,thickness+0.2],"x_dir":[1,0,0],"y_dir":[0,1,0]}),
                    *a, *b
                )?);
            }
            offset += part_width(part) + 20.;
        }
    }
    Ok((features, bodies))
}

pub(super) fn execute(input: &Value) -> Result<String, PluginError> {
    validate_inputs(input)?;
    if input["output_action"] == "Cancel" {
        return Ok(json!({"cancelled":true,"files":[]}).to_string());
    }
    if input["regeneration"] == "Automatic" {
        return Err(invalid("regeneration", "Use Manual regeneration."));
    }
    let preview = preview_mode(&run_json("plugin.preview", json!({}))?)?;
    preview_progress(0.05, "Unfolding panels… Reading the source")?;
    let design = regeneration::inspect()?;
    let old = regeneration::previous()?;
    let body = regeneration::source(&design, input, &old)?;
    let name = body["name"]
        .as_str()
        .ok_or_else(|| bad("Missing source name."))?;
    let t = load(input, body)?;
    source_interference(&t)?;
    let state = stored_state(input, &t, name)?;
    let p = effective(input, &state);
    let cuts = requested_cuts(&t, p["folded_cut_edges"].as_str().unwrap_or("Automatic"))?;
    let f = fabricate(&t, cuts.as_ref(), &state)?;
    let parts = parts(&t, &f, path_kerf(&p)?)?;
    let expected = parts.iter().map(|p| json!(p.label)).collect::<Vec<_>>();
    let (requested_w, requested_h) = stock_sheet_size(&p)?;
    let margin = nonnegative(&p, "sheet_margin_mm", 5.)?;
    let spacing =
        nonnegative(&p, "part_spacing_mm", 1.)?.max(nonnegative(&p, "minimum_clearance_mm", 0.)?);
    let rotation = p["stock_rotation"] != false && p["material_rotation"] != false;
    let (width, height) = fit_stock(&p, &parts, (requested_w, requested_h), margin, rotation)?;
    let mut sheets = pack_parts(
        parts.clone(),
        width - 2. * margin,
        height - 2. * margin,
        margin,
        spacing,
        rotation,
    )?;
    let nesting_fallback = if p["nesting_method"] == "contours" {
        compact_sheets(
            &mut sheets,
            width - 2. * margin,
            height - 2. * margin,
            margin,
            spacing,
            rotation,
        )
    } else {
        None
    };
    let layout = sheet_export::Layout::new(&sheets, width, height)?;
    layout.check_inventory(&expected)?;
    let usage: Vec<_> = sheets
        .iter()
        .map(|s| {
            s.placements
                .iter()
                .map(|p| part_material_area(&p.part))
                .sum::<Option<f64>>()
        })
        .collect();
    let (panels, folds, joins) = metadata(&t, &f);
    let steps = assembly::folded_steps(&panels, &folds, &joins, &sheets)?;
    let revision = review_revision(&design, name, &t, &state, &p)?;
    let findings = vec![
        json!({"revision":revision,"severity":"warning","code":"nominal_folded_panels","affected":expected,"remedy":NOMINAL_NOTICE}),
    ];
    let review = review_export(&revision, &findings, &p);
    let job = regeneration::Job::begin(&p, &old, &design, body, preview)?;
    job.require_valid_replacement(review)?;
    let thickness = material_thickness(&p)?;
    let (min, max) = bbox(body)?;
    preview_progress(0.35, "Unfolding panels… Building the panel preview")?;
    let (features, bodies) = render(&t, &f, &parts, input, &steps, preview, thickness, max)?;
    let mut contacts = Vec::new();
    for i in 0..t.panels.len() {
        for j in i + 1..t.panels.len() {
            if t.panels[i].ids.iter().any(|v| t.panels[j].ids.contains(v)) {
                contacts.push(json!([bodies[i],bodies[j],"Nominal shared panel edge or vertex; thickness allowances and fold motion remain unverified"]));
            }
        }
    }
    let interference = if !preview {
        let result = run_json(
            "inspect.interference",
            json!({"bodies":bodies,"exclude_pairs":contacts}),
        )?;
        let count = result["count"]
            .as_u64()
            .ok_or_else(|| bad("Host did not return a complete interference count."))?;
        if count > 0
            || result["budget_exceeded"] == true
            || result["truncated"] == true
            || result["unchecked"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        {
            return Err(bad(format!(
                "Panel interference is unresolved or incompletely checked: {result}"
            )));
        }
        Some(result)
    } else {
        None
    };
    hide_source(name)?;
    let current = integer(input, "assembly_step", 0)?;
    let mut result = json!({"mode":"Folded panels","preview":preview,"panels":panels,"panel_count":t.panels.len(),"edge_count":t.edges.len(),"boundary_edges":t.edges.iter().filter(|e|e.faces.len()==1).count(),"net_count":f.plan.nets.len(),"fold_count":folds.len(),"joining_pairs":joins.len(),"tabs":f.tabs.len(),"folds":folds,"joins":joins,"part_labels":expected,"sections_written":parts.len(),"sheets":sheets.len(),"sheet_size_mm":[width,height],"sheet_margin_mm":margin,"material_thickness_mm":thickness,"material_utilization":{"part_area_mm2":usage.iter().copied().sum::<Option<f64>>(),"stock_area_mm2":width*height*sheets.len() as f64},"assembly_map":steps,"assembly_steps":steps.iter().map(|s|&s["part"]).collect::<Vec<_>>(),"assembly":{"total_steps":steps.len(),"current_step":if current>0 {steps.get(current.min(steps.len())-1)}else{None}},"findings":findings,"job_revision":revision,"export_review":{"status":review},"warning":NOMINAL_NOTICE,"interference":interference,"nesting_fallback":nesting_fallback,"regeneration":job.status(),"files":[]});
    craft::plugin::log::log(
        craft::plugin::log::Level::Info,
        &format!(
            "Folded panels: {} panels, {} nets, {} folds, {} joining pairs, {} tabs.",
            t.panels.len(),
            f.plan.nets.len(),
            folds.len(),
            joins.len(),
            f.tabs.len()
        ),
    );
    craft::plugin::log::log(craft::plugin::log::Level::Warn, NOMINAL_NOTICE);
    if !preview && files_requested(&p) && review != "approved" && review != "clear" {
        craft::plugin::log::log(
            craft::plugin::log::Level::Warn,
            "No files exported. Review the nominal-folding warning, then tick I acknowledge these warnings for the current settings and Run again.",
        );
    }
    if preview
        && current > 0
        && let Some(step) = steps.get(current.min(steps.len()) - 1)
    {
        craft::plugin::log::log(
            craft::plugin::log::Level::Info,
            &format!(
                "Step {} of {}: {} Fold motion remains unverified.",
                step["step"],
                steps.len(),
                step["description"].as_str().unwrap_or("")
            ),
        );
    }
    if preview {
        run_json("view.fit", json!({}))?;
        return Ok(result.to_string());
    }
    let prefix = safe_prefix(p["file_prefix"].as_str().unwrap_or("slice"));
    let mut outputs = Vec::new();
    let approved = review == "approved" || review == "clear";
    if approved {
        let individual: Vec<_> = sheets
            .iter()
            .enumerate()
            .map(|(i, _)| {
                (
                    format!("{prefix}-sheet-{:03}.dxf", i + 1),
                    layout
                        .sheet_dxf(
                            i,
                            utilization_percent(usage[i], width * height),
                            SheetDxfContent::All,
                        )
                        .into_bytes(),
                )
            })
            .collect();
        if p["export_individual"] == true {
            outputs.extend(individual.clone());
        }
        if p["export_combined"] == true {
            outputs.push((
                format!("{prefix}-all-sheets.dxf"),
                layout.combined_dxf([0., 0., 1.], None, &usage),
            ));
        }
        if p["export_zip"] == true {
            outputs.push((format!("{prefix}.zip"), zip_store(&individual)));
        }
        if p["export_preview_svg"] == true {
            outputs.push((format!("{prefix}-layout.svg"), layout.svg(margin, &usage)));
        }
        if p["export_pdf"] == true {
            outputs.push((format!("{prefix}-all-sheets.pdf"), layout.pdf()?));
        }
        if p["export_eps"] == true {
            outputs.extend(
                layout
                    .eps()
                    .enumerate()
                    .map(|(i, bytes)| (format!("{prefix}-sheet-{:03}.eps", i + 1), bytes)),
            );
        }
        if p["export_assembly"] == true {
            outputs.push((
                format!("{prefix}-assembly.html"),
                assembly::folded_guide(&steps, &layout.svg(margin, &usage), NOMINAL_NOTICE)
                    .into_bytes(),
            ));
        }
    } else if files_requested(&p) {
        result["export_blocked"] = json!(
            "Review the nominal material/fold limitations and acknowledge warnings for the current settings. No files written."
        );
    }
    let output = finish_slices(features, Vec::new(), &job.output)?;
    let nested = if p["create_editable_layout"] != false {
        Some(create_nested_sheet_layout(
            &layout,
            &usage,
            width * height,
            width,
            min,
            max,
        )?)
    } else {
        None
    };
    job.commit(output, nested.as_ref())?;
    let mut record = regeneration::previous()?;
    record["folded"] = state;
    run_json("storage.set", json!({"document":record}))?;
    transfer_outputs(&outputs, &sheets, |name, bytes| {
        checkpoint(true)?;
        files::write_file("exports", name, bytes)
    })?;
    result["component"] = json!(job.output);
    result["nested_layout"] = json!(nested);
    result["files"] = json!(outputs.iter().map(|o| &o.0).collect::<Vec<_>>());
    preview_progress(1., "Folded panels complete; physical checks remain pending")?;
    Ok(result.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_labels_scale_with_panels_without_changing_cuts() {
        let mut previous: Option<(f64, Vec<f64>)> = None;
        for size in [50., 200., 800.] {
            let mut t = octa(false);
            for v in &mut t.vertices {
                *v = mul3(*v, size / 200.);
            }
            let f = Fabrication {
                plan: unfold(&t, None, &BTreeMap::new()).unwrap(),
                tabs: Vec::new(),
            };
            let output = parts(&t, &f, 0.).unwrap();
            let labels: Vec<_> = output
                .iter()
                .flat_map(|p| &p.entities)
                .filter(|e| e.kind == "TEXT")
                .collect();
            let height = |e: &DxfEntity| {
                e.pairs
                    .iter()
                    .find(|p| p.0 == 40)
                    .unwrap()
                    .1
                    .parse::<f64>()
                    .unwrap()
            };
            let face_heights: Vec<_> = labels
                .iter()
                .filter(|e| e.pairs.iter().any(|p| p.0 == 1 && p.1.starts_with("F-")))
                .map(|e| height(e))
                .collect();
            assert_eq!(face_heights.len(), 8);
            if size == 200. {
                assert!(face_heights.iter().all(|h| *h >= 10.));
            }
            if let Some((old_size, old_heights)) = previous {
                for (a, b) in face_heights.iter().zip(old_heights) {
                    assert!((*a / b - size / old_size).abs() < 0.01);
                }
            }
            previous = Some((size, face_heights));
            let cut_area: f64 = output.iter().map(|p| part_material_area(p).unwrap()).sum();
            assert!((cut_area - 69282.03230275509 * (size / 200.).powi(2)).abs() < 0.01);
        }
    }

    #[test]
    fn fitted_labels_stay_inside_concave_panels_and_clear_each_other() {
        for scale in [0.1, 1., 10.] {
            let poly: Vec<P2> = [
                [0., 0.],
                [100., 0.],
                [100., 20.],
                [20., 20.],
                [20., 100.],
                [0., 100.],
            ]
            .iter()
            .map(|p| [p[0] * scale, p[1] * scale])
            .collect();
            let mut boxes = Vec::new();
            for text in ["F-128", "N-128", "E128", "E129"] {
                fitted_label(text, &poly, mean(&poly), 10. * scale, &mut boxes).unwrap();
            }
            for (i, &(lo, hi)) in boxes.iter().enumerate() {
                for p in [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]] {
                    assert!(label_clearance(&poly, p) > 0.);
                }
                for &(a, b) in &boxes[..i] {
                    assert!(
                        hi[0] <= a[0] + 1e-8
                            || lo[0] >= b[0] - 1e-8
                            || hi[1] <= a[1] + 1e-8
                            || lo[1] >= b[1] - 1e-8
                    );
                }
            }
        }
    }

    #[test]
    fn seam_choices_exclude_open_borders_and_describe_layout() {
        for open in [false, true] {
            let t = octa(open);
            let plan = unfold(&t, None, &BTreeMap::new()).unwrap();
            let choices = seam_choices(&t, Some(&plan));
            assert_eq!(
                choices.len(),
                1 + t.edges.iter().filter(|e| e.faces.len() == 2).count()
            );
            assert_eq!(choices[0]["const"], "");
            for (i, edge) in t.edges.iter().enumerate() {
                assert_eq!(
                    choices.iter().any(|c| c["const"] == edge_id(i)),
                    edge.faces.len() == 2
                );
            }
            assert!(choices.iter().skip(1).all(|c| {
                let label = c["title"].as_str().unwrap();
                label.contains("fold") || label.contains("joining cut")
            }));
        }
    }

    #[test]
    fn selected_seam_marks_one_fold_or_both_cut_copies_at_full_length() {
        let t = octa(false);
        let plan = unfold(&t, None, &BTreeMap::new()).unwrap();
        for (i, edge) in t.edges.iter().enumerate() {
            let segments = seam_segments(&t, &plan, i).unwrap();
            assert_eq!(segments.len(), if plan.folds.contains(&i) { 1 } else { 2 });
            let d = sub3(t.vertices[edge.ends.0], t.vertices[edge.ends.1]);
            for (_, a, b) in segments {
                assert!((dist(a, b) - dot(d, d).sqrt()).abs() < LINEAR_MM);
            }
        }
    }

    #[test]
    fn desktop_selection_fields_omit_defaults() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        for entry in manifest["runtime"]["entries"].as_array().unwrap() {
            for (name, field) in entry["input_schema"]["properties"].as_object().unwrap() {
                if field.get("x-solidcraft-selection").is_some() {
                    // SolidCraft 0.79.0 selection_field rejects default, even [].
                    assert!(
                        field.get("default").is_none(),
                        "{name}: selection defaults disable the desktop form"
                    );
                }
            }
        }
    }

    fn octa(open: bool) -> Topology {
        let v = vec![
            [100., 0., 0.],
            [-100., 0., 0.],
            [0., 100., 0.],
            [0., -100., 0.],
            [0., 0., 100.],
            [0., 0., -100.],
        ];
        let mut f = Vec::new();
        for x in 0..2 {
            for y in 2..4 {
                for z in 4..6 {
                    let mut ids = vec![x, y, z];
                    if dot(cross(sub3(v[y], v[x]), sub3(v[z], v[x])), v[x]) < 0. {
                        ids.reverse();
                    }
                    f.push(ids);
                }
            }
        }
        if open {
            f.remove(0);
        }
        Topology::new(v, f, true).unwrap()
    }
    fn cuts(t: &Topology, extra: bool) -> BTreeSet<usize> {
        let points = [
            [-50., 0., 50.],
            [0., -50., -50.],
            [0., 50., -50.],
            [0., 50., 50.],
            [50., 0., 50.],
        ];
        t.edges
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                points.contains(&t.midpoint(*i)) || (extra && t.midpoint(*i) == [50., 50., 0.])
            })
            .map(|(i, _)| i)
            .collect()
    }
    #[test]
    fn folded_octahedron_closed_and_open_topology() {
        for (open, count, boundaries) in [(false, 8, 0), (true, 7, 3)] {
            let t = octa(open);
            assert_eq!(t.vertices.len(), 6);
            assert_eq!(t.panels.len(), count);
            assert_eq!(t.edges.len(), 12);
            assert_eq!(
                t.edges.iter().filter(|e| e.faces.len() == 1).count(),
                boundaries
            );
            for e in &t.edges {
                assert!(
                    (dot(
                        sub3(t.vertices[e.ends.0], t.vertices[e.ends.1]),
                        sub3(t.vertices[e.ends.0], t.vertices[e.ends.1])
                    )
                    .sqrt()
                        - 141.421356237)
                        .abs()
                        < LINEAR_MM
                );
            }
            let sum: f64 = (0..t.panels.len()).map(|i| area(&t.root(i))).sum();
            assert!((sum - count as f64 * 8660.254037844).abs() < LINEAR_MM);
        }
    }
    #[test]
    fn folded_explicit_nets_account_for_every_panel() {
        let t = octa(false);
        for (extra, nets, folds) in [(false, 1, 7), (true, 2, 6)] {
            let p = unfold(&t, Some(&cuts(&t, extra)), &BTreeMap::new()).unwrap();
            assert_eq!(p.nets.len(), nets);
            assert_eq!(p.folds.len(), folds);
            assert_eq!(p.nets.iter().map(|n| n.panels.len()).sum::<usize>(), 8);
            assert_eq!(t.edges.len() - p.folds.len(), if extra { 6 } else { 5 });
        }
    }
    #[test]
    fn folded_automatic_and_open_nets_are_nonoverlapping() {
        for open in [false, true] {
            let t = octa(open);
            let p = unfold(&t, None, &BTreeMap::new()).unwrap();
            assert_eq!(
                p.nets.iter().map(|n| n.panels.len()).sum::<usize>(),
                t.panels.len()
            );
            for net in p.nets {
                let panels: Vec<_> = net.panels.values().collect();
                for i in 0..panels.len() {
                    for j in i + 1..panels.len() {
                        assert!(!overlaps(panels[i], panels[j]).unwrap());
                    }
                }
            }
        }
    }
    #[test]
    fn folded_cycles_and_invalid_edge_ids_are_rejected() {
        let t = octa(false);
        assert!(unfold(&t, Some(&BTreeSet::new()), &BTreeMap::new()).is_err());
        assert!(requested_cuts(&t, "E99").is_err());
        let open = octa(true);
        let boundary = open.edges.iter().position(|e| e.faces.len() == 1).unwrap();
        assert!(requested_cuts(&open, &edge_id(boundary)).is_err());
    }
    #[test]
    fn folded_overlap_checks_allow_contacts_but_reject_coincident_interiors() {
        let a = vec![[0., 0.], [10., 0.], [0., 10.]];
        assert!(overlaps(&a, &a).unwrap());
        assert!(!overlaps(&a, &[[0., 0.], [0., -10.], [10., 0.]]).unwrap());
        assert!(overlaps(&a, &[[1., 1.], [2., 1.], [1., 2.]]).unwrap());
        let concave = vec![
            [0., 0.],
            [10., 0.],
            [10., 3.],
            [3., 3.],
            [3., 10.],
            [0., 10.],
        ];
        assert!(!overlaps(&concave, &[[5., 5.], [6., 5.], [5., 6.]]).unwrap());
    }
    #[test]
    fn folded_tabs_validate_dimensions_and_preserve_nominal_root() {
        let t = Tab {
            width: 20.,
            depth: 6.,
            taper: 2.,
        };
        let p = t.polygon([0., 0.], [141.421356237, 0.]).unwrap();
        assert!((area(&p) - 108.).abs() < 1e-8);
        assert_eq!(p[1][1], -6.);
        assert!(
            Tab { width: 180., ..t }
                .polygon([0., 0.], [141.421356237, 0.])
                .is_err()
        );
        assert!(Tab::new(&json!({"folded_tab_taper_mm":10})).is_err());
    }
    #[test]
    fn folded_rejects_nonmanifold_and_inconsistent_winding() {
        let v = vec![
            [0., 0., 0.],
            [10., 0., 0.],
            [0., 10., 0.],
            [0., 0., 10.],
            [0., -10., 0.],
        ];
        assert!(
            Topology::new(
                v.clone(),
                vec![vec![0, 1, 2], vec![1, 0, 3], vec![0, 1, 4]],
                true
            )
            .is_err()
        );
        assert!(Topology::new(v, vec![vec![0, 1, 2], vec![0, 1, 3]], true).is_err());
    }
    #[test]
    fn folded_signed_dihedrals_distinguish_mountain_and_valley() {
        let t = octa(false);
        for i in 0..t.edges.len() {
            assert!((t.angle(i) - 70.5287793655).abs() < 0.01);
        }
        let v = vec![[0., 0., 0.], [10., 0., 0.], [0., 10., 0.], [0., 0., 10.]];
        let t = Topology::new(v, vec![vec![0, 1, 2], vec![1, 0, 3]], false).unwrap();
        assert!(
            t.edges
                .iter()
                .enumerate()
                .filter(|(_, e)| e.faces.len() == 2)
                .any(|(i, _)| t.angle(i) < 0.)
        );
    }
    #[test]
    fn folded_tabs_and_cut_inventory_cover_both_net_counts() {
        let t = octa(false);
        let state = stored_state(&json!({}), &t, "octa").unwrap();
        for extra in [false, true] {
            let f = fabricate(&t, Some(&cuts(&t, extra)), &state).unwrap();
            assert_eq!(f.tabs.len(), if extra { 6 } else { 5 });
            let parts = parts(&t, &f, 0.).unwrap();
            assert_eq!(parts.len(), if extra { 2 } else { 1 });
            let a: f64 = parts.iter().map(|p| part_material_area(p).unwrap()).sum();
            assert!((a - 69282.032302755 - f.tabs.len() as f64 * 108.).abs() < LINEAR_MM);
        }
    }
    #[test]
    fn folded_edge_overrides_are_scoped_and_individually_disable_tabs() {
        let t = octa(false);
        let mut state = stored_state(&json!({}), &t, "octa").unwrap();
        let edge = *cuts(&t, false).iter().next().unwrap();
        state["edges"][edge_id(edge)] = json!({"kind":"Cut","side":"Off"});
        let f = fabricate(&t, Some(&cuts(&t, false)), &state).unwrap();
        assert_eq!(f.tabs.len(), 4);
        assert!(stored_state(&json!({"folded_state":state.to_string()}), &t, "other").is_err());
        let p = json!({"folded_edge":edge_id(edge),"folded_apply_edge":true,"folded_edge_kind":"Cut","folded_tab_side":"Automatic","folded_tab_width_mm":16,"folded_tab_depth_mm":4,"folded_tab_taper_mm":3});
        let state = stored_state(&p, &t, "octa").unwrap();
        assert_eq!(state["defaults"]["depth"], 6.);
        assert_eq!(tab_for(&state, edge).unwrap().0.depth, 4.);
        let other = *cuts(&t, false).iter().find(|i| **i != edge).unwrap();
        assert_eq!(tab_for(&state, other).unwrap().0.depth, 6.);
    }
    #[test]
    fn folded_apply_toggle_does_not_block_returning_to_tab_defaults() {
        let t = octa(false);
        let state=stored_state(&json!({"folded_apply_edge":true,"folded_edge":"","folded_tab_width_mm":16,"folded_tab_depth_mm":4,"folded_tab_taper_mm":3}),&t,"octa").unwrap();
        assert_eq!(state["defaults"]["width"], 16.);
        assert_eq!(state["defaults"]["depth"], 4.);
        assert!(state["edges"].as_object().unwrap().is_empty());
    }
    #[test]
    fn folded_malformed_saved_dimensions_fail_instead_of_falling_back() {
        let t = octa(false);
        let mut state = stored_state(&json!({}), &t, "octa").unwrap();
        state["defaults"]["width"] = json!("bad");
        assert!(
            stored_state(
                &json!({"folded_edge":"E03","folded_state":state.to_string()}),
                &t,
                "octa"
            )
            .is_err()
        );
        state["defaults"]["width"] = json!(20);
        state["edges"]["E03"] =
            json!({"kind":"Fold","side":"Automatic","width":0,"depth":6,"taper":2});
        assert!(
            stored_state(
                &json!({"folded_edge":"E03","folded_state":state.to_string()}),
                &t,
                "octa"
            )
            .is_err()
        );
    }
    #[test]
    fn folded_source_interference_rejects_crossing_panels_and_allows_contacts() {
        source_interference(&octa(false)).unwrap();
        source_interference(&octa(true)).unwrap();
        let t = Topology::new(
            vec![
                [-10., -10., 0.],
                [10., -10., 0.],
                [0., 10., 0.],
                [0., -5., -10.],
                [0., -5., 10.],
                [0., 5., 0.],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5]],
            false,
        )
        .unwrap();
        assert!(source_interference(&t).is_err());
    }
    #[test]
    fn folded_panel_limit_refuses_before_partial_output() {
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for i in 0..129 {
            let x = i as f64 * 20.;
            let at = vertices.len();
            vertices.extend([[x, 0., 0.], [x + 10., 0., 0.], [x, 10., 0.]]);
            faces.push(vec![at, at + 1, at + 2]);
        }
        assert!(Topology::new(vertices, faces, false).is_err());
    }
    #[test]
    fn folded_coplanar_merge_does_not_flatten_accumulated_curvature() {
        let mut v = Vec::new();
        for i in 0..4 {
            for y in [0., 10.] {
                v.push([i as f64 * 10., y, (i * i) as f64 * 0.0005]);
            }
        }
        let mut f = Vec::new();
        for i in 0..3 {
            let a = i * 2;
            f.push(vec![a, a + 2, a + 3]);
            f.push(vec![a, a + 3, a + 1]);
        }
        let t = Topology::new(v, f, true).unwrap();
        assert!(t.panels.len() > 1);
        for p in &t.panels {
            for &i in &p.ids {
                assert!(
                    dot(sub3(t.vertices[i], t.vertices[p.ids[0]]), p.normal).abs() <= LINEAR_MM
                );
            }
        }
    }
    #[test]
    fn folded_concave_panel_unfolds_into_the_notch() {
        let t = Topology::new(
            vec![
                [0., 0., 0.],
                [3., 0., 0.],
                [3., 1., 0.],
                [1., 1., 0.],
                [1., 3., 0.],
                [0., 3., 0.],
                [3., 1., 1.],
                [1., 1., 1.],
            ],
            vec![vec![0, 1, 2, 3, 4, 5], vec![3, 2, 6, 7]],
            false,
        )
        .unwrap();
        source_interference(&t).unwrap();
        let p = unfold(&t, Some(&BTreeSet::new()), &BTreeMap::new()).unwrap();
        assert_eq!(p.nets.len(), 1);
        assert_eq!(p.folds.len(), 1);
        let polys: Vec<_> = p.nets[0].panels.values().collect();
        assert!(!overlaps(polys[0], polys[1]).unwrap());
        assert!((polys.iter().map(|p| area(p).abs()).sum::<f64>() - 7.).abs() < LINEAR_MM);
    }
    #[test]
    fn folded_export_review_binds_geometry_and_fabrication_not_editor_selection() {
        let t = octa(false);
        let mut p = json!({"slice_mode":"Folded panels"});
        let state = stored_state(&p, &t, "octa").unwrap();
        let d = json!({"units":"mm","revision":1,"name":"fixture"});
        let rev = review_revision(&d, "octa", &t, &state, &p).unwrap();
        p["folded_edge"] = json!("E03");
        assert_eq!(rev, review_revision(&d, "octa", &t, &state, &p).unwrap());
        for (key, value) in [
            ("sheet_width_mm", json!(600)),
            ("export_pdf", json!(true)),
            ("material_thickness_mm", json!(0.3)),
            ("folded_cut_edges", json!("E03,E05,E08,E10,E11")),
        ] {
            let mut changed = p.clone();
            changed[key] = value;
            assert_ne!(
                rev,
                review_revision(&d, "octa", &t, &state, &changed).unwrap()
            );
        }
        let mut next = d.clone();
        next["revision"] = json!(2);
        let new = review_revision(&next, "octa", &t, &state, &p).unwrap();
        assert_ne!(rev, new);
        let findings = vec![json!({"revision":new,"severity":"warning"})];
        p["acknowledge_warnings"] = json!(true);
        p["review_revision"] = json!(rev);
        assert_eq!(review_export(&new, &findings, &p), "review");
        p["review_revision"] = json!(new);
        assert_eq!(review_export(&new, &findings, &p), "approved");
    }
}
