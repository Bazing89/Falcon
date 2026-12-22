// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/drc_re_numeric_constraint_types.h (GetOverlayBitmap and GetFieldPositions of the numeric constraints) and resources/bitmaps_png/png/constraint_*.png.

use falcon_engine::pcb::drc::rule_editor::enums::ConstraintName;
use rune::{Color, El, Shape, canvas, el};

use super::{Draft, Fields, RuleEditor};
use crate::theme::{size, step, stroke};

struct Diagram {
    image: &'static [u8],
    size: [u32; 2],
    dimensions: &'static [&'static [[u32; 2]]],
}

macro_rules! diagram {
    ($name:literal, $size:expr $(, $path:expr)*) => {
        Diagram {
            image: include_bytes!(concat!("../../../assets/rule_editor/constraint_", $name, "_dark.png")),
            size: $size,
            dimensions: &[$(&$path),*],
        }
    };
}

fn diagram(name: ConstraintName) -> Option<Diagram> {
    use ConstraintName::*;
    Some(match name {
        CopperToEdgeClearance => diagram!("copper_to_edge_clearance", [240, 240], [[201, 157], [201, 198]]),
        CopperToHoleClearance => diagram!("copper_to_hole_clearance", [240, 240], [[189, 81], [189, 159]]),
        CourtyardClearance => diagram!("courtyard_clearance", [280, 280], [[244, 122], [244, 137]]),
        PhysicalClearance => diagram!("clearance", [381, 256], [[76, 120], [76, 159]]),
        CreepageDistance => diagram!("creepage_distance", [261, 256], [[176, 76], [204, 103], [214, 128], [207, 150], [160, 175]]),
        HoleSize => diagram!("hole_size", [256, 256], [[149, 92], [184, 92]]),
        HoleToHoleDistance => diagram!("hole_to_hole_distance", [256, 256], [[96, 91], [160, 91]]),
        MaximumViaCount => diagram!("maximum_via_count", [377, 256]),
        MinimumAnnularWidth => diagram!("minimum_annular_width", [240, 240], [[200, 59], [200, 99]]),
        MinimumClearance => diagram!("minimum_clearance", [240, 240], [[202, 90], [202, 150]]),
        MinimumConnectionWidth => diagram!("minimum_connection_width", [240, 240], [[200, 105], [200, 131]]),
        MinimumSoldermaskSliver => diagram!("minimum_soldermask_sliver", [330, 360], [[219, 273], [228, 273]]),
        MinimumThermalReliefSpokeCount => diagram!("minimum_thermal_relief_spoke_count", [240, 240]),
        MinimumDrillSize => diagram!("minimum_drill_size", [240, 240], [[200, 99], [200, 141]]),
        MinimumViaDiameter => diagram!("minimum_via_diameter", [240, 240], [[200, 59], [200, 180]]),
        SilkToSilkClearance => diagram!("silk_to_silk_clearance", [400, 300], [[160, 69], [225, 69]], [[178, 268], [207, 268]]),
        SilkToSoldermaskClearance => diagram!("silk_to_soldermask_clearance", [245, 163], [[210, 64], [210, 81]]),
        SoldermaskExpansion => diagram!("soldermask_expansion", [377, 232], [[340, 52], [340, 70]]),
        SolderpasteExpansion => diagram!("solderpaste_expansion", [377, 232], [[193, 80], [204, 80]]),
        AbsoluteLength => diagram!("absolute_length_2", [418, 155], [[6, 148], [277, 148], [349, 76], [412, 76]]),
        MatchedLengthDiffPair => diagram!("matched_length_diff_pair_v2", [418, 168], [[6, 162], [277, 162], [349, 90], [412, 90]], [[6, 37], [84, 37]]),
        MinimumTextHeightAndThickness => diagram!("minimum_text_height_and_thickness", [240, 240], [[195, 26], [195, 154]], [[75, 212], [100, 212]]),
        RoutingWidth => diagram!("routing_width", [220, 130], [[74, 83], [74, 89]]),
        RoutingDiffPair => diagram!("routing_diff_pair", [423, 274], [[61, 85], [61, 91]], [[172, 91], [172, 96]], [[81, 43], [149, 43]]),
        ViaStyle => diagram!("via_style", [380, 240], [[129, 59], [129, 181]], [[268, 101], [268, 139]]),
        ViasUnderSmd => diagram!("vias_under_smd", [377, 232]),
        AllowedOrientation => diagram!("allowed_orientation", [392, 252]),
        PermittedLayers => diagram!("permitted_layers", [377, 256]),
        CustomRule => return None,
    })
}

pub(super) fn illustration(e: &RuleEditor, d: &Draft, ink: Color) -> Option<El> {
    let diagram = diagram(d.panel)?;
    let image = e.images.load(diagram.image);
    if rune::is_headless() {
        let _ = image.wait();
    }
    let [w, h] = diagram.size.map(|n| n as f32);
    let anchor = match (&d.fields, diagram.dimensions) {
        (Fields::Numeric { .. }, [path]) => (path[0][1] + path[path.len() - 1][1]) as f32 / 2.0,
        _ => h / 2.0,
    };
    let scale = (size::COLUMN_XL / w).min(size::COLUMN_L / (2.0 * anchor.max(h - anchor)));
    let mut marks = Shape::new();
    for path in diagram.dimensions {
        let points: Vec<_> = path.iter().map(|point| point.map(|n| n as f32 * scale)).collect();
        let end = points.len() - 1;
        for (at, next) in [(0, 1), (end, end - 1)] {
            let [x, y] = points[at];
            let dx = points[next][0] - x;
            let dy = points[next][1] - y;
            let half = step::S1 / dx.hypot(dy);
            marks = marks.stroke([[x - dy * half, y + dx * half], [x + dy * half, y - dx * half]], stroke::RING, ink);
        }
        marks = marks.stroke(points, stroke::RING, ink);
    }
    let left = (size::COLUMN_XL - w * scale) / 2.0;
    let top = size::COLUMN_L / 2.0 - anchor * scale;
    let picture = el().size(w * scale, h * scale).pixels(image.pixels()).child(canvas(marks).w_full().h_full());
    Some(el().key(format!("rule-overlay-{}", d.id)).size(size::COLUMN_XL, size::COLUMN_L).a11y_hidden()
        .child(picture.pin(Some(left), Some(top), None, None)))
}
