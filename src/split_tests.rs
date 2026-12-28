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
fn signed_end_limits_and_ranking() {
    let mut p = job("Automatic");
    p["material_type"] = json!("Plywood");
    let a = panel(100., 60.);
    let plan = run(&a, &p, 500).unwrap();
    assert_eq!(plan.seams[0].joint, "Finger");
    assert!(plan.review);
    p["preferred_joint"] = json!("Puzzle");
    assert_eq!(run(&a, &p, 500).unwrap().seams[0].joint, "Puzzle");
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
        let info = plan.prepare(&p).unwrap();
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
    p["split_seam"] = json!(2);
    assert_ne!(seam_scope(&d, &b, &p).unwrap(), id);
    p["material_type"] = json!("Foam board");
    let mut cfg = Config::new(&p, 3., [70.; 2], false).unwrap();
    cfg.override_joint(1, "Puzzle").unwrap();
    assert!(cfg.plan(&panel(100., 60.), 2048).is_err());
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
fn split_guide_draws_real_engraving_strokes() {
    let mut p = job("Butt");
    p["split_alignment_arrows"] = json!(true);
    let mut plan = run(&panel(100., 60.), &p, 500).unwrap();
    plan.prepare(&p).unwrap();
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
