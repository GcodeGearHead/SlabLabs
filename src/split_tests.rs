use super::*;
use subdivision::*;

fn panel(w: f64, h: f64) -> DxfPart {
    polygon("A-3.1", 1, &[[0., 0.], [w, 0.], [w, h], [0., h]], vec![]).unwrap()
}
fn job(j: &str) -> Value {
    json!({"sheet_sizing":"Fixed","split_parts":true,"split_joint":j})
}
fn run(part: &DxfPart, p: &Value, fuel: usize) -> Result<Plan, String> {
    Config::new(p, 3., [70., 70.], false)
        .unwrap()
        .plan(part, fuel)
}

#[test]
fn test_b_hint_tracks_the_selected_pair() {
    let parent = polygon(
        "A-1",
        1,
        &[[0., 0.], [100., 0.], [100., 60.], [0., 60.]],
        vec![],
    )
    .unwrap();
    let mut params = job("Butt");
    params["sheet_width_mm"] = json!(50);
    params["sheet_height_mm"] = json!(80);
    params["stock_rotation"] = json!(false);
    for (number, expected) in [
        (1, Some("Active pair: A-1-S1 and A-1-S2 (A-1-J1)")),
        (2, Some("Active pair: A-1-S2 and A-1-S3 (A-1-J2)")),
        (3, None),
    ] {
        params["split_seam"] = json!(number);
        assert_eq!(seam_pair_hint(&params, 3., &parent).as_deref(), expected);
    }
}

#[test]
fn sc03_fixed_stock_comparisons() {
    let square = &[[0., 0.], [50., 0.], [50., 50.], [0., 50.]][..];
    let lower = &[[0., 0.], [100., 0.], [0., 100.]][..];
    let upper = &[[100., 100.], [0., 100.], [100., 0.]][..];
    let notch = &[
        [0., 0.],
        [100., 0.],
        [100., 30.],
        [30., 30.],
        [30., 100.],
        [0., 100.],
    ][..];
    for (name, outlines, rectangular, contour_max, area) in [
        ("Rect-8", vec![square; 8], 2, 2, 2500.),
        ("Triangle-4", vec![lower, upper, lower, upper], 4, 3, 5000.),
        ("Concave-4", vec![notch; 4], 4, 4, 5100.),
    ] {
        let ids: Vec<_> = (1..=outlines.len())
            .map(|i| format!("{name}-{i}"))
            .collect();
        let parts = outlines
            .iter()
            .enumerate()
            .map(|(i, v)| polygon(&ids[i], i + 1, v, vec![]).unwrap())
            .collect();
        let mut sheets = pack_parts(parts, 110., 110., 5., 2., false).unwrap();
        for contour in [false, true] {
            if contour {
                compact_sheets(&mut sheets, 110., 110., 5., 2., false);
                assert!(sheets.len() <= contour_max);
            }
            if !contour || name != "Triangle-4" {
                assert_eq!(sheets.len(), rectangular);
            }
            let mut seen = Vec::new();
            let mut gap = f64::INFINITY;
            let mut margin = f64::INFINITY;
            let mut used = 0.;
            for sheet in &sheets {
                if name == "Rect-8" {
                    assert_eq!(sheet.placements.len(), 4);
                }
                let mut previous: Vec<BoundarySegment> = Vec::new();
                for p in &sheet.placements {
                    assert!(!p.rotate);
                    seen.push(p.part.label.clone());
                    let measured = part_material_area(&p.part).unwrap();
                    assert!((measured - area).abs() < 1e-6);
                    used += measured;
                    let edges =
                        placed_shape(p, &boundary_segments(p.part.entities.iter()).unwrap()).edges;
                    for e in &edges {
                        for x in e.a {
                            margin = margin.min(x).min(120. - x);
                        }
                        for other in &previous {
                            assert!(!segments_intersect(e.a, e.b, other.a, other.b));
                            gap = gap
                                .min(point_segment_distance2(e.a, other).sqrt())
                                .min(point_segment_distance2(other.a, e).sqrt());
                        }
                    }
                    previous.extend(edges);
                }
            }
            seen.sort();
            assert_eq!(seen, ids);
            assert!(gap >= 2. - 1e-6 && margin >= 5. - 1e-6);
            let utilization =
                utilization_percent(Some(used), sheets.len() as f64 * 14400.).unwrap();
            println!(
                "{name} contour={contour} sheets={} margin={margin} gap={gap} utilization={utilization:.3}%",
                sheets.len()
            );
        }
    }
}

#[test]
fn cap_and_preorder() {
    let p = job("Butt");
    let a = run(&panel(700., 60.), &p, 500).unwrap();
    assert_eq!(a.pieces.len(), 10);
    assert_eq!(a.pieces[9].label, "A-3.1-S10");
    assert_eq!(a.seams[0].id, "A-3.1-J1");
    assert_eq!(a.seams[8].id, "A-3.1-J9");
    assert!(
        run(&panel(701., 60.), &p, 500)
            .err()
            .unwrap()
            .contains("limit 10")
    );
    assert!(
        run(&panel(100., 60.), &p, 0)
            .err()
            .unwrap()
            .contains("interrupted")
    );
    for n in [json!(1), json!(11), json!(2.5)] {
        let mut bad = p.clone();
        bad["split_max_pieces"] = n;
        assert!(Config::new(&bad, 3., [70.; 2], false).is_err());
    }
}

#[test]
fn protects_hole_and_rejects_bad_override() {
    let mut a = panel(100., 60.);
    a.entities.push(circle_entity([50., 30.], 8.));
    let mut p = job("Finger");
    p["minimum_clearance_mm"] = json!(3.);
    let plan = run(&a, &p, 500).unwrap();
    assert!((plan.seams[0].at - 40.).abs() < 1e-6);
    assert_eq!(
        plan.pieces
            .iter()
            .flat_map(|x| &x.entities)
            .filter(|e| e.kind == "CIRCLE")
            .count(),
        1
    );
    p["split_finger_depth_mm"] = json!(100.);
    assert!(run(&a, &p, 500).is_err());
    p["split_joint"] = json!("Butt");
    assert!(run(&a, &p, 500).is_ok());
}

#[test]
fn calibration_matches_both_finger_mates() {
    let dxf = include_str!("../assets/calibration/SlabLabs-joints-3mm.dxf").replace("\r", "");
    let mut loops = dxf.split("LWPOLYLINE\n").skip(1);
    for f in [-0.1, 0., 0.1] {
        let mut p = job("Finger");
        p["fit_tolerance_mm"] = json!(f);
        let plan = run(&panel(100., 60.), &p, 500).unwrap();
        for part in plan.pieces {
            let l = loops.next().unwrap().split("\n0\n").next().unwrap();
            let vals: Vec<_> = l.lines().collect();
            let mut heights: Vec<f64> = vals
                .chunks_exact(2)
                .filter(|v| v[0] == "20")
                .map(|v| v[1].parse().unwrap())
                .collect();
            heights.sort_by(f64::total_cmp);
            heights.dedup();
            assert_eq!(heights.len(), 11);
            let actual = boundary_segments(part.entities.iter()).unwrap();
            for i in 0..10 {
                let target = heights[i + 1] - heights[i];
                assert!(
                    actual.iter().any(|e| (e.a[0] - e.b[0]).abs() < 1e-6
                        && (e.a[1].min(e.b[1]) - (heights[i] - heights[0])).abs() < 1e-6
                        && ((e.a[1] - e.b[1]).abs() - target).abs() < 1e-6),
                    "{i} {target}"
                );
            }
        }
    }
}

#[test]
fn full_coupon_paths_and_compensation() {
    let dxf = include_str!("../assets/calibration/SlabLabs-joints-3mm.dxf").replace('\r', "");
    let reference: Vec<_> = dxf
        .split("LWPOLYLINE\n")
        .skip(1)
        .map(|s| {
            let data: Vec<_> = s.split("\n0\n").next().unwrap().lines().collect();
            let coords: Vec<f64> = data
                .chunks_exact(2)
                .filter(|v| matches!(v[0], "10" | "20"))
                .map(|v| v[1].parse().unwrap())
                .collect();
            let points: Vec<_> = coords.chunks_exact(2).map(|v| [v[0], v[1]]).collect();
            polygon("reference", 1, &points, vec![]).unwrap()
        })
        .collect();
    assert_eq!(reference.len(), 14);
    for (joint, start) in [("Butt", 6), ("Finger", 0), ("Puzzle", 8)] {
        for (i, fit) in [-0.1, 0., 0.1].into_iter().enumerate() {
            let mut p = job(joint);
            p["fit_tolerance_mm"] = json!(fit);
            p["kerf_mm"] = json!(0.2);
            let plan = |mode: &str| {
                let mut opts = p.clone();
                opts["compensation_mode"] = json!(mode);
                Config::new(&opts, 3., [48., 70.], false)
                    .unwrap()
                    .plan(&panel(60., 60.), 500)
                    .unwrap()
            };
            let external = plan("External");
            let compensated = plan("SlabLabs");
            assert_eq!(external.pieces.len(), 2);
            assert_eq!(compensated.pieces.len(), 2);
            for (side, nominal) in external.pieces.iter().enumerate() {
                let coupon = &reference[start + if joint == "Butt" { 0 } else { 2 * i } + side];
                let edges = |part: &DxfPart| boundary_segments(part.entities.iter()).unwrap();
                let expected = edges(coupon);
                let actual = edges(nominal);
                let cut = edges(&compensated.pieces[side]);
                assert_eq!(expected.len(), actual.len());
                assert_eq!(cut.len(), actual.len());
                let local = |v: [f64; 2]| {
                    [
                        v[0] - coupon.min_x + nominal.min_x,
                        v[1] - coupon.min_y + nominal.min_y,
                    ]
                };
                for e in expected {
                    let close = |a, b| distance2(a, local(b)) <= 1e-6;
                    assert!(
                        actual.iter().any(|q| (close(q.a, e.a) && close(q.b, e.b))
                            || (close(q.a, e.b) && close(q.b, e.a))),
                        "{joint} {fit} {side} {:?}",
                        e.a
                    );
                }
                let winding = actual
                    .iter()
                    .map(|e| e.a[0] * e.b[1] - e.a[1] * e.b[0])
                    .sum::<f64>()
                    .signum();
                for e in &actual {
                    let dx = e.b[0] - e.a[0];
                    let dy = e.b[1] - e.a[1];
                    let offset = |v: [f64; 2]| {
                        winding * (dy * (v[0] - e.a[0]) - dx * (v[1] - e.a[1])) / dx.hypot(dy)
                    };
                    assert!(
                        cut.iter().any(|c| (offset(c.a) - 0.1).abs() < 0.001
                            && (offset(c.b) - 0.1).abs() < 0.001
                            && distance2(c.a, e.a).min(distance2(c.b, e.a)) < 0.04),
                        "{joint} {fit} {side} {:?}",
                        e.a
                    );
                }
            }
        }
    }
    let mut p = job("Finger");
    p["fit_tolerance_mm"] = json!(1.);
    let retry = run(&panel(100., 60.), &p, 500).unwrap();
    assert_eq!(
        boundary_segments(retry.pieces[0].entities.iter())
            .unwrap()
            .len(),
        18
    );
}

#[test]
fn signed_end_limits_and_ranking() {
    let mut p = job("Automatic");
    p["material_type"] = json!("Plywood");
    let a = panel(100., 60.);
    let plan = run(&a, &p, 500).unwrap();
    assert_eq!(plan.seams[0].joint, "Finger");
    assert!(plan.review);
    p["preferred_joint"] = json!("Puzzle");
    assert_eq!(run(&a, &p, 500).unwrap().seams[0].joint, "Finger");
    p["split_joint"] = json!("Finger");
    p["fit_tolerance_mm"] = json!(0.1);
    assert!(run(&panel(100., 9.), &p, 500).is_err());
    p["minimum_feature_mm"] = json!(5.9);
    let b = run(&a, &p, 500).unwrap();
    assert!(
        boundary_segments(b.pieces[0].entities.iter())
            .unwrap()
            .len()
            < 22
    );
}

#[test]
fn puzzle_matches_reference_and_survives_offset() {
    let dxf = include_str!("../assets/calibration/SlabLabs-joints-3mm.dxf").replace("\r", "");
    let mut loops = dxf.split("LWPOLYLINE\n").skip(9);
    for (x, f) in [(40., -0.1), (137., 0.), (234., 0.1)] {
        let mut p = job("Puzzle");
        p["fit_tolerance_mm"] = json!(f);
        let plan = run(&panel(100., 60.), &p, 500).unwrap();
        for (i, piece) in plan.pieces.iter().enumerate() {
            let l = loops.next().unwrap().split("\n0\n").next().unwrap();
            let vals: Vec<_> = l.lines().collect();
            let actual = boundary_segments(piece.entities.iter()).unwrap();
            assert_eq!(actual.len(), 282);
            for v in vals
                .chunks_exact(2)
                .enumerate()
                .filter(|(_, pair)| pair[0] == "10")
                .map(|(k, _)| &vals[2 * k..])
            {
                let dx = v[1].parse::<f64>().unwrap() - x - i as f64 * 26.;
                if dx.abs() > 13. {
                    continue;
                }
                let point = [50. + dx, v[3].parse::<f64>().unwrap() - 9.];
                assert!(
                    actual.iter().any(|e| distance2(e.a, point) < 1e-10),
                    "{point:?}"
                );
            }
        }
        p["kerf_mm"] = json!(0.2);
        let plan = run(&panel(100., 60.), &p, 500).unwrap();
        assert_eq!(plan.pieces.len(), 2);
    }
}

#[test]
fn horizontal_grain_and_external() {
    let mut p = job("Finger");
    p["material_type"] = json!("Solid timber");
    p["grain_direction"] = json!("X");
    let a = panel(60., 100.);
    assert!(run(&a, &p, 500).is_err());
    p["grain_direction"] = json!("Y");
    p["kerf_mm"] = json!(0.2);
    p["compensation_mode"] = json!("External");
    let plan = run(&a, &p, 500).unwrap();
    assert_eq!(placement_size(&plan.pieces[0], false), (60., 53.));
    p["split_direction"] = json!("Vertical");
    assert!(run(&a, &p, 500).is_err());
}

#[test]
fn stock_limits_allow_unequal_strips_and_slots_are_protected() {
    let mut p = job("Finger");
    let plan = run(&panel(198., 60.), &p, 2048).unwrap();
    assert_eq!(plan.pieces.len(), 3);
    let slot = polygon(
        "B-1",
        1,
        &[
            [0., 0.],
            [100., 0.],
            [100., 60.],
            [52., 60.],
            [52., 20.],
            [48., 20.],
            [48., 60.],
            [0., 60.],
        ],
        vec![],
    )
    .unwrap();
    p["minimum_wall_mm"] = json!(2.);
    let plan = run(&slot, &p, 500).unwrap();
    assert!((plan.seams[0].at - 43.).abs() < 1e-5);
    p["minimum_piece_mm"] = json!(61.);
    assert!(run(&slot, &p, 500).is_err());
}

#[test]
fn automatic_search_scales_to_ten_finger_pieces() {
    let mut p = job("Automatic");
    p["material_type"] = json!("Plywood");
    let plan = run(&panel(640., 60.), &p, 2048).unwrap();
    assert_eq!(plan.pieces.len(), 10);
    assert!(plan.seams.iter().all(|s| s.joint == "Finger"));
}
#[test]
fn invalid_compensation_cannot_be_approved() {
    let mut p = job("Finger");
    p["kerf_mm"] = json!(0.2);
    p["acknowledge_warnings"] = json!(true);
    let mut part = panel(100., 60.);
    part.entities.push(circle_entity([10., 30.], 0.15));
    assert!(run(&part, &p, 2048).is_err());
    p["compensation_mode"] = json!("External");
    assert!(run(&part, &p, 2048).is_ok());
}

#[test]
fn guide_pairs_are_optional_rotate_and_stay_out_of_cut() {
    for (width, expected) in [(100., 6), (14., 0)] {
        let mut p = job("Butt");
        p["split_alignment_arrows"] = json!(true);
        p["split_direction"] = json!("Vertical");
        let mut plan = run(&panel(width, 60.), &p, 500).unwrap();
        let info = plan
            .prepare(&p, &mut std::collections::BTreeMap::new())
            .unwrap();
        assert_eq!(info[0]["arrows"], expected == 6);
        let mut sheet = PackSheet::default();
        for part in plan.pieces {
            sheet.placements.push(Placement {
                part,
                x: 10.,
                y: 10.,
                rotate: true,
            });
        }
        let dxf = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::Guides);
        assert_eq!(dxf.matches("LINE\n8\nENGRAVE_GUIDES").count(), expected);
        if expected > 0 {
            assert!(dxf.contains("A-3.1-J1"))
        }
        let cut = single_sheet_dxf(&sheet, 1, 1, None, SheetDxfContent::Cut);
        assert!(!cut.contains("LINE\n8\nENGRAVE_GUIDES"));
    }
}
#[test]
fn seam_override_replans_only_named_joint() {
    let mut c = Config::new(&job("Butt"), 3., [70.; 2], false).unwrap();
    c.override_joint(2, "Puzzle").unwrap();
    let plan = c.plan(&panel(150., 60.), 2048).unwrap();
    assert_eq!(
        plan.seams.iter().map(|s| s.joint).collect::<Vec<_>>(),
        ["Butt", "Puzzle"]
    );
}

#[test]
fn override_revision_follows_source_and_seam() {
    let mut p = job("Finger");
    let d = json!({"name":"Example","revision":4,"units":"mm"});
    let b = json!({"name":"Box"});
    let id = seam_scope(&d, &b, &p).unwrap();
    p["split_override"] = json!("Puzzle");
    p["split_details"] = json!(true);
    assert_eq!(seam_scope(&d, &b, &p).unwrap(), id);
    let approval = job_revision(&d, &b, &p).unwrap();
    p["fit_tolerance_mm"] = json!(-0.1);
    assert_eq!(seam_scope(&d, &b, &p).unwrap(), id);
    assert_ne!(job_revision(&d, &b, &p).unwrap(), approval);
    let hint = split_fit_hint(&p).unwrap();
    assert!(hint.starts_with("WARNING") && hint.contains("interference"));
    let mut automatic = job("Automatic");
    assert_eq!(split_fit_hint(&automatic), None);
    automatic["fit_tolerance_mm"] = json!(-0.1);
    assert!(split_fit_hint(&automatic).unwrap().starts_with("WARNING"));
    let mut straight = job("Butt");
    straight["fit_tolerance_mm"] = json!(-0.1);
    assert!(split_fit_hint(&straight).unwrap().contains("no effect"));
    p["split_seam"] = json!(2);
    assert_ne!(seam_scope(&d, &b, &p).unwrap(), id);
    p["material_type"] = json!("Foam board");
    let mut cfg = Config::new(&p, 3., [70.; 2], false).unwrap();
    cfg.override_joint(1, "Puzzle").unwrap();
    assert!(cfg.plan(&panel(100., 60.), 2048).is_err());
}

#[test]
fn split_island_matches_guide_and_reassembles_before_insertion() {
    let parent = panel(100., 60.);
    let neighbor = polygon(
        "A-3.2",
        1,
        &[[110., 0.], [120., 0.], [120., 10.], [110., 10.]],
        vec![],
    )
    .unwrap();
    let bodies = [SliceBody {
        slice_number: 3,
        offset_mm: 0.,
        plane_offset_mm: 0.,
        profile: None,
        body_names: vec![],
        islands: [parent.clone(), neighbor.clone()]
            .into_iter()
            .map(|profile| SliceIsland {
                names: vec![profile.label.clone()],
                profile,
            })
            .collect(),
    }];
    let families = [[0., 0., 1.], [0., 1., 0.]].map(|normal| interlock::Family {
        normal,
        axes: plane_axes(normal, 0.),
    });
    let mut parts = assembly::plan([&bodies, &[]], &[], false);
    assert_eq!(
        assembly::validate(&mut parts, families, false, 3.)["clear"],
        true
    );
    for fit in [0., -0.1] {
        let mut p = job("Puzzle");
        p["fit_tolerance_mm"] = json!(fit);
        let mut split = run(&parent, &p, 500).unwrap();
        if fit == 0. {
            let [a, b] = &split.fitted[..] else {
                panic!("expected two mates")
            };
            let area = |q| part_material_area(q).unwrap();
            assert!((area(a) + area(b) - area(&parent)).abs() < 1e-6);
            let edges = |q: &DxfPart| boundary_segments(q.entities.iter()).unwrap();
            let right = edges(b);
            let mut matched = 0;
            for e in edges(a) {
                if e.a[0] == 0. || e.b[0] == 0. {
                    continue;
                }
                assert!(
                    right
                        .iter()
                        .any(|r| distance2(r.a, e.b) < 1e-12 && distance2(r.b, e.a) < 1e-12)
                );
                matched += 1;
            }
            assert_eq!(matched, right.len() - 3);
        }
        let joins = split
            .prepare(&p, &mut std::collections::BTreeMap::new())
            .unwrap();
        split.pieces.push(neighbor.clone());
        let sheets = pack_parts(split.pieces, 70., 70., 5., 1., true).unwrap();
        let steps = assembly::expand_steps(&parts, &sheets, families, &joins, fit);
        let guide = assembly::guide_steps(
            &parts,
            &sheets,
            families,
            false,
            3.,
            None,
            "",
            fit < 0.,
            &std::collections::BTreeMap::new(),
            &steps,
        );
        let articles: Vec<_> = guide.split("<article ").skip(1).collect();
        assert_eq!(articles.len(), 4);
        for (i, id) in ["A-3.1-S1", "A-3.1-S2", "A-3.1", "A-3.2"]
            .iter()
            .enumerate()
        {
            assert_eq!(steps[i]["part"], *id);
            assert!(articles[i].contains(&format!("Step {} &nbsp; {id}</label>", i + 1)));
            if i == 2 {
                assert!(articles[i].contains("Insert the assembled parent"));
                continue;
            }
            let n = sheets
                .iter()
                .position(|s| s.placements.iter().any(|q| q.part.label == *id))
                .unwrap()
                + 1;
            assert_eq!(steps[i]["sheet"], n);
            assert!(articles[i].contains(&format!("Sheet {n:03}")));
        }
        assert_eq!(steps[1]["join"], "A-3.1-J1");
        assert!(articles[..2].iter().all(|s| s.contains("A-3.1-J1")));
        assert_eq!(split_stage(&steps, 2), (0, vec!["A-3.1-S1", "A-3.1-S2"]));
        assert_eq!(split_stage(&steps, 3), (1, vec![]));
        assert_eq!(
            steps[1]["status"],
            if fit < 0. { "review" } else { "clear" }
        );
        assert_eq!(
            articles[1].contains("Interference at the fitted seam"),
            fit < 0.
        );
    }
}

#[test]
fn split_preview_shows_only_started_children() {
    let steps = json!([{"part":"A-1"},{"part":"A-2.1-S1","parent":"A-2.1"},{"part":"A-2.1-S2","parent":"A-2.1"},{"part":"A-2.1","children":["A-2.1-S1","A-2.1-S2"]}]);
    let steps = steps.as_array().unwrap();
    assert_eq!(split_stage(steps, 1), (1, vec![]));
    assert_eq!(split_stage(steps, 2), (1, vec!["A-2.1-S1"]));
    assert_eq!(split_stage(steps, 3), (1, vec!["A-2.1-S1", "A-2.1-S2"]));
    assert_eq!(split_stage(steps, 4), (2, vec![]));
    assert_eq!(split_stage(steps, 50), (2, vec![]));
}

#[test]
fn guide_arrows_stay_out_of_unmarked_dxf() {
    let mut p = job("Butt");
    p["export_assembly"] = json!(true);
    let mut plan = run(&panel(100., 60.), &p, 500).unwrap();
    let mut only = std::collections::BTreeMap::new();
    let info = plan.prepare(&p, &mut only).unwrap();
    assert_eq!(info[0]["arrows"], false);
    assert_eq!(info[0]["guide_arrows"], true);
    assert!(
        plan.pieces
            .iter()
            .all(|part| part.entities.iter().all(|e| e.layer != "ENGRAVE_GUIDES"))
    );
    let mut svg = String::new();
    assembly::draw_arrows(&mut svg, only.values());
    assert_eq!(svg.matches("class='alignment'").count(), 2);
}

#[test]
fn split_guide_draws_real_engraving_strokes() {
    let mut p = job("Butt");
    p["split_alignment_arrows"] = json!(true);
    let mut plan = run(&panel(100., 60.), &p, 500).unwrap();
    plan.prepare(&p, &mut std::collections::BTreeMap::new())
        .unwrap();
    let mut svg = String::new();
    assembly::draw_arrows(&mut svg, plan.pieces.iter());
    assert_eq!(svg.matches("class='alignment'").count(), 2);
    assert!(svg.contains("M48.000 ") && svg.contains("L44.000 "));
    assert!(svg.contains("M52.000 ") && svg.contains("L56.000 "));
    let blank = panel(100., 60.);
    let mut other = String::new();
    assembly::draw_arrows(&mut other, [&blank]);
    assert!(other.is_empty());
}

#[test]
fn stock_hint_accounts_for_enabled_splitting() {
    let p = json!({"sheet_sizing":"Fixed","sheet_width_mm":80,"sheet_height_mm":80,"sheet_margin_mm":5,"split_parts":true,"rotation_x_deg":90,"rotation_z_deg":0});
    let hint = stock_hint(&p, [0.; 3], [100., 80., 60.]).unwrap();
    assert!(!hint.contains("Enable splitting"));
    assert!(hint.contains("Splitting enabled"));
}
