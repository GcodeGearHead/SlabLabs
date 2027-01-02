use std::fmt::Write;

use super::{
    BoundarySegment, PackSheet, PluginError, boundary_segments, distance2, invalid,
    placement_point, utilization_percent,
};

const POINTS_PER_MM: f64 = 72.0 / 25.4;
const LABEL_RGB: &str = "0.141176 0.454902 0.286275";

enum Cut {
    Polygon(Vec<[f64; 2]>),
    Circle { center: [f64; 2], radius: f64 },
}

struct Label {
    text: String,
    center: [f64; 2],
    height: f64,
    rotated: bool,
}

impl Label {
    fn courier_text(&self) -> (String, f64, f64) {
        let mut encoded = String::new();
        // Assembly IDs are ASCII. Courier has fixed 0.6 em advance and 0.562 em cap height.
        for byte in self.text.bytes() {
            write!(encoded, "{byte:02X}").unwrap();
        }
        let x = -0.3 * self.height * self.text.len() as f64;
        let y = -0.281 * self.height;
        (encoded, x, y)
    }
}

#[derive(Default)]
struct Sheet {
    cuts: Vec<(bool, Cut)>,
    labels: Vec<Label>,
    fold_labels: Vec<Label>,
    folds: Vec<(String, [[f64; 2]; 2])>,
}

pub(super) fn cut_rings(
    mut edges: Vec<BoundarySegment>,
) -> Result<Vec<Vec<[f64; 2]>>, &'static str> {
    let mut rings = Vec::new();
    while let Some(edge) = edges.pop() {
        let mut vertices = vec![edge.a];
        let mut end = edge.b;
        while distance2(edge.a, end) > 1e-10 {
            vertices.push(end);
            let index = edges
                .iter()
                .position(|next| distance2(next.a, end) <= 1e-10 || distance2(next.b, end) <= 1e-10)
                .ok_or("unmatched endpoints")?;
            let next = edges.swap_remove(index);
            end = if distance2(next.a, end) <= 1e-10 {
                next.b
            } else {
                next.a
            };
        }
        let area: f64 = vertices[1..]
            .windows(2)
            .map(|p| {
                let [x, y] = edge.a;
                (p[0][0] - x) * (p[1][1] - y) - (p[0][1] - y) * (p[1][0] - x)
            })
            .sum();
        if vertices.len() < 3 || !area.is_finite() || area == 0.0 {
            return Err("degenerate loop");
        }
        rings.push(vertices);
    }
    Ok(rings)
}

pub(super) struct Layout<'a> {
    pub(super) packed: &'a [PackSheet],
    width: f64,
    height: f64,
    sheets: Vec<Sheet>,
    underside: bool,
}

impl<'a> Layout<'a> {
    pub(super) fn new(
        sheets: &'a [PackSheet],
        width: f64,
        height: f64,
    ) -> Result<Self, PluginError> {
        Self::for_face(sheets, width, height, false)
    }

    pub(super) fn for_face(
        sheets: &'a [PackSheet],
        width: f64,
        height: f64,
        underside: bool,
    ) -> Result<Self, PluginError> {
        let mut pages = Vec::new();
        for packed in sheets {
            let mut sheet = Sheet::default();
            for placement in &packed.placements {
                let part = &placement.part;
                let first_cut = sheet.cuts.len();
                let first_label = sheet.labels.len();
                let path_error = || {
                    invalid(
                        "section",
                        format!("Part {} has an open or invalid cut path", part.label),
                    )
                };
                for (layer, hole) in [("OUTLINE", false), ("HOLES", true)] {
                    let entities = || part.entities.iter().filter(|entity| entity.layer == layer);
                    for entity in entities().filter(|entity| entity.kind == "CIRCLE") {
                        let value = |code| {
                            entity
                                .pairs
                                .iter()
                                .find(|pair| pair.0 == code)?
                                .1
                                .parse::<f64>()
                                .ok()
                        };
                        let x = value(10).ok_or_else(path_error)?;
                        let y = value(20).ok_or_else(path_error)?;
                        let radius = value(40)
                            .filter(|r| r.is_finite() && *r > 0.0)
                            .ok_or_else(path_error)?;
                        sheet.cuts.push((
                            hole,
                            Cut::Circle {
                                center: placement_point(placement, [x, y]),
                                radius,
                            },
                        ));
                    }
                    let edges =
                        boundary_segments(entities().filter(|entity| entity.kind != "CIRCLE"))?;
                    for vertices in cut_rings(edges).map_err(|why| {
                        invalid(
                            "section",
                            format!("Part {} has an invalid {layer} cut path: {why}", part.label),
                        )
                    })? {
                        sheet.cuts.push((
                            hole,
                            Cut::Polygon(
                                vertices
                                    .into_iter()
                                    .map(|point| placement_point(placement, point))
                                    .collect(),
                            ),
                        ));
                    }
                }
                if !sheet.cuts[first_cut..].iter().any(|(hole, _)| !hole) {
                    return Err(path_error());
                }
                for entity in part.entities.iter().filter(|entity| {
                    entity.kind == "TEXT"
                        && entity.layer != "SEAM_IDS"
                        && entity.layer != "FOLD_IDS"
                }) {
                    let value = |code| {
                        entity
                            .pairs
                            .iter()
                            .find(|pair| pair.0 == code)
                            .map(|p| p.1.as_str())
                    };
                    let number = |code| value(code)?.parse::<f64>().ok();
                    if let (Some(text), Some(x), Some(y), Some(height)) =
                        (value(1), number(10), number(20), number(40))
                    {
                        if entity.layer != "PART_IDS"
                            || text != part.label
                            || !x.is_finite()
                            || !y.is_finite()
                            || !height.is_finite()
                            || height <= 0.0
                        {
                            return Err(invalid(
                                "export",
                                format!("Invalid part label for {}", part.label),
                            ));
                        }
                        sheet.labels.push(Label {
                            text: text.into(),
                            center: placement_point(placement, [x, y]),
                            height,
                            rotated: placement.rotate
                                || number(50).is_some_and(|angle| angle.rem_euclid(180.) == 90.),
                        });
                    }
                }
                if sheet.labels.len() != first_label + 1 {
                    return Err(invalid(
                        "export",
                        format!("Expected one guide for {}", part.label),
                    ));
                }
                for entity in part.entities.iter().filter(|e| {
                    e.layer == "FOLD_IDS"
                        || matches!(
                            e.layer.as_str(),
                            "FOLD_MOUNTAIN" | "FOLD_VALLEY" | "TAB_FOLD"
                        )
                        || e.layer
                            == if underside {
                                "POSITIONING_BOTTOM"
                            } else {
                                "POSITIONING"
                            }
                }) {
                    let value = |code| {
                        entity
                            .pairs
                            .iter()
                            .find(|p| p.0 == code)
                            .map(|p| p.1.as_str())
                    };
                    let number = |code| {
                        value(code)
                            .and_then(|v| v.parse::<f64>().ok())
                            .filter(|v| v.is_finite())
                    };
                    let a = [
                        number(10).ok_or_else(path_error)?,
                        number(20).ok_or_else(path_error)?,
                    ];
                    if entity.layer == "FOLD_IDS" && entity.kind == "TEXT" {
                        let text = value(1).ok_or_else(path_error)?;
                        if !text.is_ascii() || text.chars().any(char::is_control) {
                            return Err(path_error());
                        }
                        sheet.fold_labels.push(Label {
                            text: text.into(),
                            center: placement_point(placement, a),
                            height: number(40).filter(|v| *v > 0.).ok_or_else(path_error)?,
                            rotated: placement.rotate,
                        });
                    } else if entity.kind == "LINE" {
                        let b = [
                            number(11).ok_or_else(path_error)?,
                            number(21).ok_or_else(path_error)?,
                        ];
                        sheet.folds.push((
                            entity.layer.clone(),
                            [placement_point(placement, a), placement_point(placement, b)],
                        ));
                    } else {
                        return Err(path_error());
                    }
                }
            }
            pages.push(sheet);
        }
        Ok(Self {
            packed: sheets,
            width,
            height,
            sheets: pages,
            underside,
        })
    }

    pub(super) fn check_inventory(
        &self,
        expected: &[serde_json::Value],
    ) -> Result<(), PluginError> {
        let mut pending: std::collections::BTreeSet<_> =
            expected.iter().filter_map(|label| label.as_str()).collect();
        if pending.len() != expected.len() {
            return Err(invalid("export", "Expected unique part labels"));
        }
        for label in self.sheets.iter().flat_map(|sheet| &sheet.labels) {
            if !pending.remove(label.text.as_str()) {
                return Err(invalid(
                    "export",
                    format!("Unexpected or repeated part {}", label.text),
                ));
            }
        }
        if !pending.is_empty() {
            let missing = pending.into_iter().collect::<Vec<_>>().join(", ");
            return Err(invalid("export", format!("Missing sheet parts: {missing}")));
        }
        Ok(())
    }

    pub(super) fn sheet_dxf(
        &self,
        index: usize,
        percent: Option<f64>,
        content: super::SheetDxfContent,
    ) -> String {
        super::single_sheet_dxf(
            &self.packed[index],
            index + 1,
            self.packed.len(),
            percent,
            content,
        )
    }

    pub(super) fn combined_dxf(
        &self,
        direction1: [f64; 3],
        direction2: Option<[f64; 3]>,
        usage: &[Option<f64>],
    ) -> Vec<u8> {
        super::multi_layout_dxf_content(
            self.packed,
            self.width,
            self.height,
            direction1,
            direction2,
            direction2.is_some(),
            usage,
            if self.underside {
                super::SheetDxfContent::Underside
            } else {
                super::SheetDxfContent::All
            },
        )
    }

    pub(super) fn svg(&self, margin: f64, usage: &[Option<f64>]) -> Vec<u8> {
        let (w, h) = (self.width, self.height);
        let pad = (w.min(h) * 0.04).clamp(8.0, 24.0);
        let pitch = h + pad * 2.5;
        let width = w + pad * 2.0;
        let height = pitch * self.sheets.len() as f64 + pad;
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100%" viewBox="0 0 {width} {height}" role="img"><title>SlabLabs sheet layout</title><rect width="{width}" height="{height}" fill="#eef2f6"/>"##
        );
        if self.underside {
            svg = svg.replace("SlabLabs sheet layout", "UNDERSIDE - registered left/right sheet flip - engraving only; grey contours are references");
        }
        if self
            .sheets
            .iter()
            .any(|s| !s.folds.is_empty() || !s.fold_labels.is_empty())
        {
            svg = svg.replacen(
                "width=\"100%\"",
                &format!("width=\"{width}mm\" height=\"{height}mm\""),
                1,
            );
        }
        for (i, sheet) in self.sheets.iter().enumerate() {
            let top = i as f64 * pitch + pad * 1.5;
            let mut info = utilization_percent(usage[i], w * h)
                .map_or_else(String::new, |percent| format!(" | {percent:.1}% utilized"));
            if self.underside {
                info = " | UNDERSIDE - LEFT/RIGHT FLIP - ENGRAVE ONLY".into();
            }
            write!(svg, r##"<g transform="translate({pad} {top})"><text y="{}" font-family="sans-serif" font-size="{}" fill="#192b3a">Sheet {} of {} | {w} × {h} mm{info}</text><rect width="{w}" height="{h}" fill="white" stroke="#718496" stroke-width="0.35"/><rect x="{margin}" y="{margin}" width="{}" height="{}" fill="none" stroke="#a9b5c3" stroke-width="0.35" stroke-dasharray="2 2"/>"##, -pad * 0.45, pad * 0.53, i + 1, self.sheets.len(), w - 2.0 * margin, h - 2.0 * margin).unwrap();
            for (hole, cut) in &sheet.cuts {
                let color = if self.underside {
                    "#a0a0a0"
                } else if *hole {
                    "#185abd"
                } else {
                    "#bd2830"
                };
                match cut {
                    Cut::Circle {
                        center: [x, y],
                        radius,
                    } => {
                        write!(svg, r#"<circle cx="{x}" cy="{}" r="{radius}" fill="none" stroke="{color}" stroke-width="0.35"/>"#, h-y).unwrap();
                    }
                    Cut::Polygon(points) => {
                        write!(
                            svg,
                            r#"<polygon fill="none" stroke="{color}" stroke-width="0.35" points=""#
                        )
                        .unwrap();
                        for [x, y] in points {
                            write!(svg, "{x},{} ", h - y).unwrap();
                        }
                        svg.push('"');
                        svg.push_str("/>");
                    }
                }
            }
            for (layer, [a, b]) in &sheet.folds {
                let (color, dash) = fold_style(layer);
                write!(svg, r##"<g data-layer="{layer}" fill="none" stroke="{color}" stroke-width="0.25" stroke-dasharray="{dash}"><path d="M {} {} L {} {}"/></g>"##,a[0],h-a[1],b[0],h-b[1]).unwrap();
            }
            for Label {
                text,
                center: [x, y],
                height,
                rotated,
            } in sheet.labels.iter().chain(&sheet.fold_labels)
            {
                let y = h - y;
                let angle = if *rotated { -90 } else { 0 };
                let text = text
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                write!(svg, r##"<text x="{x}" y="{y}" transform="rotate({angle} {x} {y})" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="{height}" fill="#247449">{text}</text>"##).unwrap();
            }
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
        svg.into_bytes()
    }

    pub(super) fn pdf(&self) -> Result<Vec<u8>, PluginError> {
        let (width, height) = (self.width * POINTS_PER_MM, self.height * POINTS_PER_MM);
        if width.max(height) > 14_400.0 {
            return Err(invalid(
                "export_pdf",
                "PDF sheet dimensions must be at most 5,080 mm per side",
            ));
        }
        let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
        let kids = (0..self.sheets.len())
            .map(|i| format!("{} 0 R", 3 + i * 2))
            .collect::<Vec<_>>()
            .join(" ");
        objects.push(format!(
            "<< /Type /Pages /Count {} /Kids [{kids}] >>",
            self.sheets.len()
        ));
        let font_id = 3 + self.sheets.len() * 2;
        for sheet in &self.sheets {
            let content_id = objects.len() + 2;
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.8} {height:.8}] /Resources << /Font << /F1 {font_id} 0 R >> >> /Contents {content_id} 0 R >>"));
            let mut content = format!(
                "q
{POINTS_PER_MM:.10} 0 0 {POINTS_PER_MM:.10} 0 0 cm
0.1 w
"
            );
            for (hole, cut) in &sheet.cuts {
                content.push_str(if self.underside {
                    "0.63 0.63 0.63 RG\n"
                } else if *hole {
                    "0 0 1 RG
"
                } else {
                    "1 0 0 RG
"
                });
                cut.write_pdf(&mut content);
            }
            for (layer, [a, b]) in &sheet.folds {
                let (rgb, dash) = fold_print_style(layer);
                writeln!(
                    content,
                    "% {layer}\nq {rgb} RG [{dash}] 0 d 0.1 w {:.8} {:.8} m {:.8} {:.8} l S Q",
                    a[0], a[1], b[0], b[1]
                )
                .unwrap();
            }
            for label in sheet.labels.iter().chain(&sheet.fold_labels) {
                let [x, y] = label.center;
                let (text, offset_x, offset_y) = label.courier_text();
                let matrix = if label.rotated { "0 1 -1 0" } else { "1 0 0 1" };
                writeln!(
                    content,
                    "{LABEL_RGB} rg BT /F1 {:.8} Tf {matrix} {x:.8} {y:.8} Tm {offset_x:.8} {offset_y:.8} Td <{text}> Tj ET",
                    label.height
                )
                .unwrap();
            }
            if self.underside {
                content.push_str("0 0 0 rg BT /F1 3 Tf 5 5 Td (UNDERSIDE - LEFT/RIGHT FLIP - ENGRAVE ONLY; GREY = REFERENCE) Tj ET\n");
            }
            content.push_str(
                "Q
",
            );
            objects.push(format!(
                "<< /Length {} >>
stream
{content}endstream",
                content.len()
            ));
        }
        objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".into());
        let mut pdf = String::from(
            "%PDF-1.7
",
        );
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            write!(
                pdf,
                "{} 0 obj
{object}
endobj
",
                i + 1
            )
            .unwrap();
        }
        let xref = pdf.len();
        write!(
            pdf,
            "xref
0 {}
0000000000 65535 f\x20
",
            offsets.len() + 1
        )
        .unwrap();
        for offset in offsets {
            writeln!(pdf, "{offset:010} 00000 n ").unwrap();
        }
        write!(
            pdf,
            "trailer
<< /Size {} /Root 1 0 R >>
startxref
{xref}
%%EOF
",
            objects.len() + 1
        )
        .unwrap();
        Ok(pdf.into_bytes())
    }

    pub(super) fn eps(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        let (width, height) = (self.width * POINTS_PER_MM, self.height * POINTS_PER_MM);
        self.sheets.iter().map(move |sheet| {
            let mut eps = format!(
                "%!PS-Adobe-3.0 EPSF-3.0
%%BoundingBox: 0 0 {:.0} {:.0}
%%HiResBoundingBox: 0 0 {width:.8} {height:.8}
%%EndComments
gsave
{POINTS_PER_MM:.10} {POINTS_PER_MM:.10} scale
0.1 setlinewidth
",
                width.ceil(),
                height.ceil()
            );
            for (hole, cut) in &sheet.cuts {
                eps.push_str(if self.underside { "0.63 0.63 0.63 setrgbcolor\n" } else if *hole {
                    "0 0 1 setrgbcolor
"
                } else {
                    "1 0 0 setrgbcolor
"
                });
                eps.push_str(
                    "newpath
",
                );
                match cut {
                    Cut::Circle {
                        center: [x, y],
                        radius,
                    } => {
                        writeln!(eps, "{x:.8} {y:.8} {radius:.8} 0 360 arc").unwrap();
                    }
                    Cut::Polygon(points) => {
                        for (i, [x, y]) in points.iter().enumerate() {
                            writeln!(
                                eps,
                                "{x:.8} {y:.8} {}",
                                if i == 0 { "moveto" } else { "lineto" }
                            )
                            .unwrap();
                        }
                    }
                }
                eps.push_str(
                    "closepath stroke
",
                );
            }
            for (layer, [a,b]) in &sheet.folds {
                let (rgb,dash) = fold_print_style(layer);
                writeln!(eps, "% {layer}\ngsave {rgb} setrgbcolor [{dash}] 0 setdash newpath {:.8} {:.8} moveto {:.8} {:.8} lineto stroke grestore",a[0],a[1],b[0],b[1]).unwrap();
            }
            for label in sheet.labels.iter().chain(&sheet.fold_labels) {
                let [x, y] = label.center;
                let angle = if label.rotated { 90 } else { 0 };
                let (text, offset_x, offset_y) = label.courier_text();
                writeln!(
                    eps,
                    "gsave {LABEL_RGB} setrgbcolor {x:.8} {y:.8} translate {angle} rotate /Courier findfont {:.8} scalefont setfont newpath {offset_x:.8} {offset_y:.8} moveto <{text}> show grestore",
                    label.height
                )
                .unwrap();
            }
            if self.underside { eps.push_str("0 0 0 setrgbcolor /Courier findfont 3 scalefont setfont 5 5 moveto (UNDERSIDE - LEFT/RIGHT FLIP - ENGRAVE ONLY; GREY = REFERENCE) show\n"); }
            eps.push_str(
                "grestore
showpage
%%EOF
",
            );
            eps.into_bytes()
        })
    }
}

fn fold_style(layer: &str) -> (&'static str, &'static str) {
    match layer {
        "POSITIONING" => ("#009eaa", "none"),
        "POSITIONING_BOTTOM" => ("#a329a3", "none"),
        "FOLD_MOUNTAIN" => ("#247449", "4 1"),
        "FOLD_VALLEY" => ("#185abd", "4 1 1 1"),
        _ => ("#a329a3", "1 1"),
    }
}
fn fold_print_style(layer: &str) -> (&'static str, &'static str) {
    match layer {
        "POSITIONING" => ("0 0.62 0.67", ""),
        "POSITIONING_BOTTOM" => ("0.64 0.16 0.64", ""),
        "FOLD_MOUNTAIN" => ("0.14 0.45 0.29", "4 1"),
        "FOLD_VALLEY" => ("0.09 0.35 0.74", "4 1 1 1"),
        _ => ("0.64 0.16 0.64", "1 1"),
    }
}

impl Cut {
    fn write_pdf(&self, out: &mut String) {
        match self {
            Self::Polygon(points) => {
                for (i, [x, y]) in points.iter().enumerate() {
                    writeln!(out, "{x:.8} {y:.8} {}", if i == 0 { "m" } else { "l" }).unwrap();
                }
            }
            Self::Circle {
                center: [x, y],
                radius: r,
            } => {
                // Eight cubic arcs keep the radial error below 0.000005 × radius.
                let angle = std::f64::consts::FRAC_PI_4;
                let tangent = (4.0 / 3.0) * (angle / 4.0).tan();
                writeln!(out, "{:.8} {y:.8} m", x + r).unwrap();
                for i in 0..8 {
                    let (sa, ca) = (angle * i as f64).sin_cos();
                    let (sb, cb) = (angle * (i + 1) as f64).sin_cos();
                    writeln!(
                        out,
                        "{:.8} {:.8} {:.8} {:.8} {:.8} {:.8} c",
                        x + r * (ca - tangent * sa),
                        y + r * (sa + tangent * ca),
                        x + r * (cb + tangent * sb),
                        y + r * (sb - tangent * cb),
                        x + r * cb,
                        y + r * sb
                    )
                    .unwrap();
                }
            }
        }
        out.push_str(
            "h S
",
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn folded_guides_stay_separate_in_every_format() {
        use super::*;
        use crate::{DxfEntity, DxfPart, Placement, SheetDxfContent, text_entity};
        let mut entities = vec![
            DxfEntity {
                kind: "LWPOLYLINE".into(),
                layer: "OUTLINE".into(),
                pairs: vec![
                    (90, "4".into()),
                    (70, "1".into()),
                    (10, "0".into()),
                    (20, "0".into()),
                    (10, "100".into()),
                    (20, "0".into()),
                    (10, "100".into()),
                    (20, "100".into()),
                    (10, "0".into()),
                    (20, "100".into()),
                ],
            },
            text_entity("N-1", [50., 50.], 3.),
        ];
        for (i, layer) in ["FOLD_MOUNTAIN", "FOLD_VALLEY", "TAB_FOLD"]
            .iter()
            .enumerate()
        {
            let y = (i + 1) * 20;
            entities.push(DxfEntity {
                kind: "LINE".into(),
                layer: (*layer).into(),
                pairs: vec![
                    (10, "0".into()),
                    (20, y.to_string()),
                    (11, "100".into()),
                    (21, y.to_string()),
                ],
            });
        }
        let mut label = text_entity("E01", [20., 30.], 2.);
        label.layer = "FOLD_IDS".into();
        entities.push(label);
        let part = DxfPart {
            slice: 1,
            label: "N-1".into(),
            entities,
            min_x: 0.,
            min_y: 0.,
            max_x: 100.,
            max_y: 100.,
        };
        let sheets = vec![PackSheet {
            placements: vec![Placement {
                part,
                x: 5.,
                y: 5.,
                rotate: false,
            }],
            ..Default::default()
        }];
        let layout = Layout::new(&sheets, 120., 120.).unwrap();
        layout.check_inventory(&["N-1".into()]).unwrap();
        let cut = layout.sheet_dxf(0, None, SheetDxfContent::Cut);
        let guide = layout.sheet_dxf(0, None, SheetDxfContent::Guides);
        let svg = String::from_utf8(layout.svg(5., &[Some(10000.)])).unwrap();
        let pdf = String::from_utf8(layout.pdf().unwrap()).unwrap();
        let eps = String::from_utf8(layout.eps().next().unwrap()).unwrap();
        for layer in ["FOLD_MOUNTAIN", "FOLD_VALLEY", "TAB_FOLD"] {
            assert!(!cut.contains(&format!("8\n{layer}\n")));
            assert!(guide.contains(&format!("8\n{layer}\n")));
            assert!(svg.contains(&format!("data-layer=\"{layer}\"")));
            assert!(pdf.contains(&format!("% {layer}")));
            assert!(eps.contains(&format!("% {layer}")));
        }
        assert!(!guide.contains("8\nOUTLINE\n"));
        let mountain = layout.sheet_dxf(0, None, SheetDxfContent::Layer("FOLD_MOUNTAIN"));
        assert!(mountain.contains("8\nFOLD_MOUNTAIN\n"));
        assert!(!mountain.contains("8\nTAB_FOLD\n") && !mountain.contains("8\nOUTLINE\n"));
        assert!(svg.contains("mm\" height=\""));
        assert!(svg.contains("stroke-dasharray"));
    }
    use super::*;
    use crate::{DxfEntity, DxfPart, Placement, SheetDxfContent, circle_entity, text_entity};

    #[test]
    fn layout_formats_share_closed_paths_and_sheet_sizes() {
        let path = DxfEntity {
            kind: "LWPOLYLINE".into(),
            layer: "OUTLINE".into(),
            pairs: [
                (70, "1"),
                (10, "0"),
                (20, "0"),
                (10, "100"),
                (20, "0"),
                (10, "100"),
                (20, "80"),
                (10, "0"),
                (20, "80"),
            ]
            .into_iter()
            .map(|(code, value)| (code, value.into()))
            .collect(),
        };
        let part = DxfPart {
            slice: 1,
            label: "A-1".into(),
            entities: vec![
                path,
                circle_entity([50.0, 40.0], 10.0),
                text_entity("A-1", [25.0, 40.0], 10.0),
            ],
            min_x: 0.0,
            min_y: 0.0,
            max_x: 100.0,
            max_y: 80.0,
        };
        let sheets: Vec<_> = [false, true]
            .into_iter()
            .map(|rotate| PackSheet {
                placements: vec![Placement {
                    part: part.clone(),
                    x: 5.0,
                    y: 5.0,
                    rotate,
                }],
                ..PackSheet::default()
            })
            .collect();
        let mut bad = sheets.clone();
        bad[0].placements[0].part.label = "A-99".into();
        assert!(Layout::new(&bad, 400.0, 600.0).is_err());
        bad[0].placements[0].part.entities.pop();
        assert!(Layout::new(&bad, 400.0, 600.0).is_err());
        let layout = Layout::new(&sheets, 400.0, 600.0).unwrap();
        let combined = layout.combined_dxf([1., 0., 0.], None, &[None; 2]);
        let combined = std::str::from_utf8(&combined).unwrap();
        let single = layout.sheet_dxf(0, None, SheetDxfContent::All);
        for (dxf, labels) in [(combined, 2), (&single, 1)] {
            assert!(dxf.contains("2\nPART_IDS\n70\n0\n62\n2\n"));
            assert!(dxf.contains("2\nGUIDE\n70\n0\n62\n3\n"));
            assert_eq!(dxf.matches("8\nPART_IDS\n").count(), labels);
            assert!(dxf.contains("8\nGUIDE\n"));
        }
        let cuts = layout.sheet_dxf(0, None, SheetDxfContent::Cut);
        let guides = layout.sheet_dxf(0, None, SheetDxfContent::Guides);
        assert!(!cuts.contains("8\nPART_IDS\n"));
        assert!(guides.contains("8\nPART_IDS\n"));
        assert!(!guides.contains("8\nOUTLINE\n"));
        assert!(
            layout
                .check_inventory(&["A-1".into(), "A-2".into()])
                .is_err()
        );
        let one = Layout::new(&sheets[..1], 400.0, 600.0).unwrap();
        assert!(one.check_inventory(&["A-1".into()]).is_ok());
        assert!(one.check_inventory(&["A-1".into(), "A-2".into()]).is_err());
        let svg = layout.svg(5.0, &[Some(7900.0); 2]);
        let pdf = layout.pdf().unwrap();
        let eps: Vec<_> = layout.eps().collect();
        let svg_text = std::str::from_utf8(&svg).unwrap();
        assert_eq!(svg_text.matches("<polygon ").count(), 2);
        assert!(svg_text.contains("rotate(-90 45 570)"));
        let pdf_text = std::str::from_utf8(&pdf).unwrap();
        assert_eq!(
            pdf_text
                .matches("/MediaBox [0 0 1133.85826772 1700.78740157]")
                .count(),
            2
        );
        assert_eq!(pdf_text.matches("h S").count(), 4);
        assert_eq!(pdf_text.matches("<412D31> Tj").count(), 2);
        assert!(pdf_text.contains("1 0 0 1 30.00000000 45.00000000 Tm"));
        assert!(pdf_text.contains("0 1 -1 0 45.00000000 30.00000000 Tm"));
        for (page, angle) in eps.iter().zip([0, 90]) {
            let text = std::str::from_utf8(page).unwrap();
            assert!(text.contains("%%BoundingBox: 0 0 1134 1701"));
            assert!(text.contains("%%HiResBoundingBox: 0 0 1133.85826772 1700.78740157"));
            assert_eq!(text.matches("closepath stroke").count(), 2);
            assert!(text.contains(&format!("translate {angle} rotate /Courier")));
            assert!(text.contains("<412D31> show"));
        }
        if let Some(dir) = std::env::var_os("SLABLABS_TEST_OUTPUT") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::write(dir.join("layout.svg"), svg).unwrap();
            std::fs::write(dir.join("layout.pdf"), pdf).unwrap();
            for (i, page) in eps.iter().enumerate() {
                std::fs::write(dir.join(format!("sheet-{}.eps", i + 1)), page).unwrap();
            }
        }
    }
}
