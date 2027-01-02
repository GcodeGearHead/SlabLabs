use super::*;
use std::collections::BTreeMap;

pub(super) const LAYER: &str = "POSITIONING";
pub(super) const BOTTOM: &str = "POSITIONING_BOTTOM";
const EPS: f64 = 1e-8;
const MAX_WORK: usize = 2_000_000;
const MAX_MARKS: usize = 20_000;

pub(super) fn available(p: &Value) -> bool {
    !radial::active(p) && !curved::active(p) && !folded::active(p) && p["set2_enabled"] != true
}
pub(super) fn active(p: &Value) -> bool {
    available(p) && p["positioning_outlines"] == true
}
fn bad(reason: &str) -> PluginError {
    invalid("positioning_outlines", reason)
}
fn budget(work: &mut usize) -> Result<(), PluginError> {
    *work += 1;
    if *work > MAX_WORK {
        return Err(bad(
            "Positioning outlines exceed the work limit. Simplify the source or turn positioning outlines off.",
        ));
    }
    Ok(())
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn at(s: &BoundarySegment, t: f64) -> [f64; 2] {
    [
        s.a[0] + (s.b[0] - s.a[0]) * t,
        s.a[1] + (s.b[1] - s.a[1]) * t,
    ]
}
fn boundaries(p: &DxfPart) -> Result<Vec<BoundarySegment>, PluginError> {
    boundary_segments_with_chord(
        p.entities
            .iter()
            .filter(|e| matches!(e.layer.as_str(), "OUTLINE" | "HOLES")),
        Some(0.01),
    )
}
fn dashed(p: &DxfPart) -> Result<Vec<BoundarySegment>, PluginError> {
    let rings = sheet_export::cut_rings(boundaries(p)?).map_err(bad)?;
    let mut marks = Vec::new();
    for ring in rings {
        let mut phase: f64 = 0.;
        for (&a, &b) in ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .take(ring.len())
        {
            let segment = BoundarySegment { a, b };
            let length = distance2(a, b).sqrt();
            let mut cursor = 0.;
            while cursor + EPS < length {
                let mark = phase < 3. - EPS;
                let step = (if mark { 3. - phase } else { 5. - phase }).min(length - cursor);
                if mark && step > EPS {
                    marks.push(BoundarySegment {
                        a: at(&segment, cursor / length),
                        b: at(&segment, (cursor + step) / length),
                    });
                    if marks.len() > MAX_MARKS {
                        return Err(bad(
                            "Too many positioning marks. Reduce model size/detail or turn positioning outlines off.",
                        ));
                    }
                }
                cursor += step;
                phase += step;
                if phase >= 5. - EPS {
                    phase = 0.;
                } else if (phase - 3.).abs() < EPS {
                    phase = 3.;
                }
            }
        }
    }
    Ok(marks)
}
fn clipped(
    s: &BoundarySegment,
    material: &SliceProfile,
    work: &mut usize,
) -> Result<Vec<BoundarySegment>, PluginError> {
    let d = sub(s.b, s.a);
    let length2 = d[0] * d[0] + d[1] * d[1];
    if length2 < EPS * EPS {
        return Ok(Vec::new());
    }
    let mut stops = vec![0., 1.];
    for edge in &material.segments {
        budget(work)?;
        let v = sub(edge.b, edge.a);
        let q = sub(edge.a, s.a);
        let den = cross(d, v);
        if den.abs() > EPS * length2.sqrt() {
            let t = cross(q, v) / den;
            let u = cross(q, d) / den;
            if (-EPS..=1. + EPS).contains(&t) && (-EPS..=1. + EPS).contains(&u) {
                stops.push(t.clamp(0., 1.));
            }
        } else if cross(q, d).abs() <= EPS * length2.sqrt() {
            for point in [edge.a, edge.b] {
                let w = sub(point, s.a);
                stops.push(((w[0] * d[0] + w[1] * d[1]) / length2).clamp(0., 1.));
            }
        }
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|a, b| (*a - *b).abs() < EPS);
    Ok(stops
        .windows(2)
        .filter_map(|p| {
            (p[1] - p[0] > EPS && profile_contains(material, at(s, (p[0] + p[1]) / 2.), 1e-5)).then(
                || BoundarySegment {
                    a: at(s, p[0]),
                    b: at(s, p[1]),
                },
            )
        })
        .collect())
}
fn entity(s: BoundarySegment) -> DxfEntity {
    DxfEntity {
        kind: "LINE".into(),
        layer: LAYER.into(),
        pairs: vec![
            (10, s.a[0].to_string()),
            (20, s.a[1].to_string()),
            (11, s.b[0].to_string()),
            (21, s.b[1].to_string()),
        ],
    }
}

#[cfg(test)]
fn add(
    parts: &mut [DxfPart],
    slices: &[SliceBody],
    nominal: &BTreeMap<String, DxfPart>,
) -> Result<Value, PluginError> {
    add_faces(parts, slices, nominal, false)
}

pub(super) fn add_faces(
    parts: &mut [DxfPart],
    slices: &[SliceBody],
    nominal: &BTreeMap<String, DxfPart>,
    underside: bool,
) -> Result<Value, PluginError> {
    let mut marks_by_slice = BTreeMap::new();
    let mut cached_marks = 0;
    let mut pairs = Vec::new();
    for (index, slice) in slices.iter().enumerate() {
        if index == 0 && !underside {
            continue;
        }
        let mut upper_marks = Vec::new();
        for i in 0..slice.islands.len() {
            let label = slice_part_label('A', slice, i);
            let upper = nominal.get(&label).ok_or_else(|| {
                bad("Missing upper slice profile; no positioning output generated.")
            })?;
            upper_marks.extend(dashed(upper)?);
            if cached_marks + upper_marks.len() > MAX_MARKS {
                return Err(bad(
                    "Too many positioning marks. Reduce slice count/detail or turn positioning outlines off.",
                ));
            }
        }
        cached_marks += upper_marks.len();
        marks_by_slice.insert(slice.slice_number, upper_marks);
    }
    for pair in slices.windows(2) {
        pairs.push(json!({"lower":pair[0].slice_number,"upper":pair[1].slice_number}));
    }
    let mut work = 0;
    let mut segments = 0;
    let mut marked_parts = 0;
    let mut bottom_segments = 0;
    let mut bottom_parts = 0;
    for part in parts {
        let index = slices
            .iter()
            .position(|s| s.slice_number == part.slice)
            .ok_or_else(|| bad("Missing positioning slice."))?;
        let target = nominal.get(&part.label).ok_or_else(|| {
            bad("Missing nominal positioning target; no positioning output generated.")
        })?;
        let material = SliceProfile {
            segments: boundaries(target)?,
            min_x: target.min_x,
            min_y: target.min_y,
            max_x: target.max_x,
            max_y: target.max_y,
        };
        for (face, source) in [
            (LAYER, slices.get(index + 1)),
            (
                BOTTOM,
                if underside {
                    index.checked_sub(1).and_then(|i| slices.get(i))
                } else {
                    None
                },
            ),
        ] {
            let Some(source) = source else { continue };
            let marks = marks_by_slice
                .get(&source.slice_number)
                .ok_or_else(|| bad("Missing positioning source."))?;
            let before = part.entities.len();
            for mark in marks {
                for clipped in clipped(mark, &material, &mut work)? {
                    let mut e = entity(clipped);
                    e.layer = face.into();
                    part.entities.push(e);
                    if face == BOTTOM {
                        bottom_segments += 1;
                    } else {
                        segments += 1;
                    }
                    if segments + bottom_segments > MAX_MARKS {
                        return Err(bad(
                            "Too many positioning marks. Reduce slice count/detail or turn positioning outlines off.",
                        ));
                    }
                }
            }
            if face == BOTTOM {
                bottom_parts += usize::from(part.entities.len() > before);
            } else {
                marked_parts += usize::from(part.entities.len() > before);
            }
        }
    }
    let mut report = json!({"enabled":true,"marked_parts":marked_parts,"segments":segments,"pairs":pairs,"dash_mm":3,"gap_mm":2});
    if underside {
        report["underside"] = json!({"enabled":true,"marked_parts":bottom_parts,"segments":bottom_segments,"flip":"sheet-left-right","mirror":"x = sheet width - x","first_layer_unmarked":true});
    }
    Ok(report)
}

pub(super) fn dxf_layers(mut header: String, underside: bool) -> String {
    let count = if header.contains("2\nFOLD_MOUNTAIN\n") {
        10
    } else {
        6
    };
    header = header.replacen(
        &format!("70\n{count}\n"),
        &format!("70\n{}\n", count + 1 + usize::from(underside)),
        1,
    );
    let extra = if underside {
        "0\nLAYER\n2\nPOSITIONING_BOTTOM\n70\n0\n62\n6\n6\nCONTINUOUS\n"
    } else {
        ""
    };
    header.replacen(
        "0\nENDTAB\n",
        &format!("0\nLAYER\n2\nPOSITIONING\n70\n0\n62\n4\n6\nCONTINUOUS\n{extra}0\nENDTAB\n"),
        1,
    )
}

pub(super) fn mirrored_sheets(sheets: &[PackSheet], width: f64) -> Vec<PackSheet> {
    sheets
        .iter()
        .map(|sheet| {
            let mut mirrored = sheet.clone();
            for placed in &mut mirrored.placements {
                let mut entities = Vec::new();
                for e in placed.part.entities.iter().filter(|e| {
                    matches!(
                        e.layer.as_str(),
                        "OUTLINE" | "HOLES" | "PART_IDS" | "POSITIONING_BOTTOM"
                    )
                }) {
                    let mut e = DxfEntity {
                        kind: e.kind.clone(),
                        layer: e.layer.clone(),
                        pairs: transformed_pairs(e, placed),
                    };
                    let angle = |code| {
                        e.pairs
                            .iter()
                            .find(|p| p.0 == code)
                            .and_then(|p| p.1.parse::<f64>().ok())
                    };
                    let arc_angles = if e.kind == "ARC" {
                        angle(50).zip(angle(51))
                    } else {
                        None
                    };
                    for (code, v) in &mut e.pairs {
                        if matches!(*code, 10 | 11 | 12 | 13) {
                            if let Ok(x) = v.parse::<f64>() {
                                *v = (width - x).to_string();
                            }
                        }
                        if *code == 42 {
                            if let Ok(b) = v.parse::<f64>() {
                                *v = (-b).to_string();
                            }
                        }
                        if let Some((a, b)) = arc_angles {
                            if *code == 50 {
                                *v = (180. - b).rem_euclid(360.).to_string();
                            }
                            if *code == 51 {
                                *v = (180. - a).rem_euclid(360.).to_string();
                            }
                        }
                    }
                    entities.push(e);
                }
                placed.part.entities = entities;
                placed.part.min_x = 0.;
                placed.part.min_y = 0.;
                placed.x = 0.;
                placed.y = 0.;
                placed.rotate = false;
            }
            mirrored
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(slice: usize, label: &str, lo: [f64; 2], hi: [f64; 2]) -> DxfPart {
        let mut pairs = vec![(70, "1".into())];
        for p in [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]] {
            pairs.extend([(10, p[0].to_string()), (20, p[1].to_string())]);
        }
        DxfPart {
            slice,
            label: label.into(),
            entities: vec![DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: "OUTLINE".into(),
                pairs,
            }],
            min_x: lo[0],
            min_y: lo[1],
            max_x: hi[0],
            max_y: hi[1],
        }
    }
    fn slice(p: &DxfPart) -> SliceBody {
        SliceBody {
            slice_number: p.slice,
            offset_mm: p.slice as f64,
            plane_offset_mm: p.slice as f64,
            profile: Some(p.clone()),
            islands: vec![SliceIsland {
                names: vec![],
                profile: p.clone(),
            }],
            body_names: vec![],
        }
    }
    #[test]
    fn real_dashes_keep_three_mm_marks_and_two_mm_gaps_on_curves() {
        let mut circle = rect(1, "A-1", [-20., -20.], [20., 20.]);
        let mut e = circle_entity([0., 0.], 40.);
        e.layer = "OUTLINE".into();
        circle.entities = vec![e];
        let marks = dashed(&circle).unwrap();
        let length: f64 = marks.iter().map(|m| distance2(m.a, m.b).sqrt()).sum();
        assert!(length > 70. && length < 80.);
        assert!(marks.iter().all(|m| distance2(m.a, m.b).sqrt() <= 3. + EPS));
        let square = dashed(&rect(1, "A-1", [0., 0.], [10., 10.])).unwrap();
        assert_eq!(square.len(), 8);
        assert!((distance2(square[0].b, square[1].a).sqrt() - 2.).abs() < EPS);
    }
    #[test]
    fn clipping_excludes_holes_overhangs_and_coincident_cut_edges() {
        let mut lower = rect(1, "A-1", [0., 0.], [10., 10.]);
        let mut hole = rect(1, "", [3., 3.], [7., 7.]).entities.remove(0);
        hole.layer = "HOLES".into();
        lower.entities.push(hole);
        let profile = profile_segments(&lower).unwrap();
        let marks = clipped(
            &BoundarySegment {
                a: [-5., 5.],
                b: [15., 5.],
            },
            &profile,
            &mut 0,
        )
        .unwrap();
        assert_eq!(marks.len(), 2);
        for (m, expected) in marks
            .iter()
            .zip([([0., 5.], [3., 5.]), ([7., 5.], [10., 5.])])
        {
            assert!(distance2(m.a, expected.0) < EPS && distance2(m.b, expected.1) < EPS);
        }
        assert!(
            clipped(
                &BoundarySegment {
                    a: [0., 0.],
                    b: [10., 0.]
                },
                &profile,
                &mut 0
            )
            .unwrap()
            .is_empty()
        );
    }
    #[test]
    fn skipped_slices_use_next_retained_slice_and_top_has_no_marks() {
        let lower = rect(1, "A-1", [0., 0.], [100., 80.]);
        let upper = rect(3, "A-3", [20., 10.], [70., 60.]);
        let nominal = BTreeMap::from([
            (lower.label.clone(), lower.clone()),
            (upper.label.clone(), upper.clone()),
        ]);
        let mut output = vec![lower.clone(), upper.clone()];
        let report = add(&mut output, &[slice(&lower), slice(&upper)], &nominal).unwrap();
        assert_eq!(report["pairs"], json!([{"lower":1,"upper":3}]));
        assert_eq!(report["marked_parts"], 1);
        assert!(output[0].entities.iter().any(|e| e.layer == LAYER));
        assert!(!output[1].entities.iter().any(|e| e.layer == LAYER));
        assert_eq!(output[0].entities[0].pairs, lower.entities[0].pairs);
    }
    #[test]
    fn split_targets_get_only_marks_on_their_own_material() {
        let lower = rect(1, "A-1", [0., 0.], [100., 80.]);
        let upper = rect(2, "A-2", [10., 10.], [90., 70.]);
        let left = rect(1, "A-1-S1", [0., 0.], [50., 80.]);
        let right = rect(1, "A-1-S2", [50., 0.], [100., 80.]);
        let nominal = [&lower, &upper, &left, &right]
            .into_iter()
            .map(|p| (p.label.clone(), p.clone()))
            .collect();
        let mut output = vec![left.clone(), right.clone(), upper.clone()];
        add(&mut output, &[slice(&lower), slice(&upper)], &nominal).unwrap();
        for (part, shape) in output.iter().zip([&left, &right, &upper]) {
            let profile = profile_segments(shape).unwrap();
            for segment in
                boundary_segments(part.entities.iter().filter(|e| e.layer == LAYER)).unwrap()
            {
                assert!(profile_contains(&profile, at(&segment, 0.5), 0.));
            }
        }
        assert!(
            output[..2]
                .iter()
                .all(|p| p.entities.iter().any(|e| e.layer == LAYER))
        );
    }

    #[test]
    fn upper_islands_and_their_holes_all_reach_the_lower_piece() {
        let lower = rect(1, "A-1", [0., 0.], [100., 100.]);
        let mut a = rect(2, "", [10., 10.], [30., 30.]);
        a.entities.push(circle_entity([20., 20.], 4.));
        let b = rect(2, "", [60., 60.], [80., 80.]);
        let mut upper = slice(&a);
        upper.islands.push(SliceIsland {
            names: vec![],
            profile: b.clone(),
        });
        let mut nominal = BTreeMap::from([(lower.label.clone(), lower.clone())]);
        for (i, p) in [&a, &b].into_iter().enumerate() {
            nominal.insert(slice_part_label('A', &upper, i), p.clone());
        }
        let mut parts = vec![lower.clone()];
        add(&mut parts, &[slice(&lower), upper], &nominal).unwrap();
        let marks =
            boundary_segments(parts[0].entities.iter().filter(|e| e.layer == LAYER)).unwrap();
        assert!(marks.iter().any(|m| at(m, 0.5)[0] > 59.));
        assert!(
            marks
                .iter()
                .any(|m| (distance2(at(m, 0.5), [20., 20.]).sqrt() - 2.).abs() < 0.02)
        );
    }
    #[test]
    fn mode_and_work_limits_are_explicit() {
        assert!(active(&json!({"positioning_outlines":true})));
        for p in [
            json!({}),
            json!({"positioning_outlines":true,"set2_enabled":true}),
            json!({"positioning_outlines":true,"slice_mode":"Folded panels"}),
            json!({"positioning_outlines":true,"slice_mode":"Radial"}),
            json!({"positioning_outlines":true,"slice_mode":"Curved"}),
        ] {
            assert!(!active(&p));
        }
        let p = rect(1, "A-1", [0., 0.], [10., 10.]);
        assert!(
            clipped(
                &BoundarySegment {
                    a: [1., 1.],
                    b: [2., 2.]
                },
                &profile_segments(&p).unwrap(),
                &mut MAX_WORK.clone()
            )
            .is_err()
        );
    }
    #[test]
    fn growing_layers_mark_only_upper_undersides_and_mirror_after_packing() {
        let lower = rect(1, "A-1", [10., 20.], [30., 40.]);
        let upper = rect(2, "A-2", [0., 0.], [60., 60.]);
        let nominal = BTreeMap::from([
            (lower.label.clone(), lower.clone()),
            (upper.label.clone(), upper.clone()),
        ]);
        let mut parts = vec![lower.clone(), upper.clone()];
        let report =
            add_faces(&mut parts, &[slice(&lower), slice(&upper)], &nominal, true).unwrap();
        assert_eq!(report["segments"], 0);
        assert_eq!(report["underside"]["marked_parts"], 1);
        assert!(!parts[0].entities.iter().any(|e| e.layer == BOTTOM));
        parts[0].entities.push(text_entity("A-1", [20., 30.], 2.));
        parts[1].entities.push(text_entity("A-2", [30., 30.], 2.));
        let sheets = vec![PackSheet {
            placements: parts
                .into_iter()
                .map(|part| Placement {
                    part,
                    x: 15.,
                    y: 25.,
                    rotate: true,
                })
                .collect(),
            ..Default::default()
        }];
        let mirrored = mirrored_sheets(&sheets, 200.);
        for (original, reflected) in sheets[0].placements.iter().zip(&mirrored[0].placements) {
            for (a, b) in original.part.entities.iter().zip(&reflected.part.entities) {
                let expected = transformed_pairs(a, original);
                for ((code, a), (_, b)) in expected.iter().zip(&b.pairs) {
                    if *code == 10 || *code == 11 {
                        assert!(
                            (200. - a.parse::<f64>().unwrap() - b.parse::<f64>().unwrap()).abs()
                                < 1e-8
                        );
                    }
                }
            }
        }
        let top = single_sheet_dxf(&sheets[0], 1, 1, None, SheetDxfContent::All);
        let bottom = single_sheet_dxf(&mirrored[0], 1, 1, None, SheetDxfContent::Underside);
        assert!(!top.contains("8\nPOSITIONING_BOTTOM\n"));
        assert!(!bottom.contains("8\nOUTLINE\n") && !bottom.contains("8\nHOLES\n"));
        assert!(
            bottom.contains("8\nPOSITIONING_BOTTOM\n") && bottom.contains("REGISTERED LEFT/RIGHT")
        );
        let layout = sheet_export::Layout::for_face(&mirrored, 200., 200., true).unwrap();
        for bytes in [
            layout.svg(5., &[None]),
            layout.pdf().unwrap(),
            layout.eps().next().unwrap(),
        ] {
            assert!(String::from_utf8(bytes).unwrap().contains("UNDERSIDE"));
        }
    }
    #[test]
    fn partial_overlap_can_need_both_faces() {
        let a = rect(1, "A-1", [0., 0.], [20., 20.]);
        let b = rect(2, "A-2", [10., 10.], [30., 30.]);
        let nominal = BTreeMap::from([(a.label.clone(), a.clone()), (b.label.clone(), b.clone())]);
        let mut parts = vec![a.clone(), b.clone()];
        let result = add_faces(&mut parts, &[slice(&a), slice(&b)], &nominal, true).unwrap();
        assert!(
            result["segments"].as_u64().unwrap() > 0
                && result["underside"]["segments"].as_u64().unwrap() > 0
        );
        for part in &parts {
            for segment in boundary_segments(
                part.entities
                    .iter()
                    .filter(|e| e.layer == LAYER || e.layer == BOTTOM),
            )
            .unwrap()
            {
                let p = at(&segment, 0.5);
                assert!(p[0] >= 10. && p[0] <= 20. && p[1] >= 10. && p[1] <= 20.);
            }
        }
    }
    #[test]
    fn dxf_and_native_cut_sketch_keep_positioning_separate() {
        let mut p = rect(1, "A-1", [0., 0.], [10., 10.]);
        p.entities.push(entity(BoundarySegment {
            a: [2., 2.],
            b: [5., 2.],
        }));
        let sheet = PackSheet {
            placements: vec![Placement {
                part: p,
                x: 5.,
                y: 5.,
                rotate: true,
            }],
            ..Default::default()
        };
        let all = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::All);
        assert!(all.contains("2\nPOSITIONING\n"));
        assert!(all.contains("8\nPOSITIONING\n"));
        let cut = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::Cut);
        assert!(!cut.contains("8\nPOSITIONING\n"));
        let only = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::Layer(LAYER));
        assert!(only.contains("8\nPOSITIONING\n") && !only.contains("8\nOUTLINE\n"));
    }
}
