use falcon_engine::font::{Glyph, Metrics, TextAttributes, get_font};
use falcon_engine::geom::V2;
use rune::{El, Shape, canvas};

use crate::theme::{Colors, space};

pub(super) fn font(name: &str, c: &Colors) -> El {
    let face = get_font(name, false, false, &[]);
    let attrs = TextAttributes { size: V2::new(1000, 1000), ..TextAttributes::default() };
    let glyphs = face.get_lines_as_glyphs("R12  4.7 kΩ", V2::new(6000, 1000), &attrs, &Metrics::DEFAULT);
    let mut shape = Shape::new().view_box(120.0, 20.0);
    for glyph in glyphs {
        match glyph {
            Glyph::Stroke(glyph) => {
                for stroke in glyph.strokes {
                    let points = stroke.iter().map(|p| [p.x as f32 / 100.0, p.y as f32 / 100.0]).collect::<Vec<_>>();
                    shape = shape.stroke(points, 1.0, c.ink);
                }
            }
            Glyph::Outline(glyph) => {
                let points = |path: &[V2]| path.iter().map(|p| [p.x as f32 / 100.0, p.y as f32 / 100.0]).collect::<Vec<_>>();
                for polygon in glyph.polygons {
                    shape = shape.fill(points(&polygon.outline), c.ink);
                    for hole in polygon.holes {
                        shape = shape.fill(points(&hole), c.panel);
                    }
                }
            }
        }
    }
    canvas(shape).size(space::ROW_H * 6.0, space::ROW_H).fill(c.panel).label("Font sample, R12 4.7 kΩ")
}

pub(super) fn direction(degrees: f32, elevation: bool, c: &Colors) -> El {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = if elevation { (cos, -sin) } else { (sin, -cos) };
    let point = |distance: f32, side: f32| [14.0 + distance * x - side * y, 14.0 + distance * y + side * x];
    let shape = Shape::new().view_box(28.0, 28.0)
        .stroke([[1.0, 14.0], [27.0, 14.0]], 1.0, c.edge)
        .stroke([[14.0, 1.0], [14.0, 27.0]], 1.0, c.edge)
        .stroke([[14.0, 14.0], point(11.0, 0.0)], 1.5, c.ink)
        .fill([point(13.0, 0.0), point(7.0, -3.0), point(7.0, 3.0)], c.ink);
    let hint = if elevation { "Elevation above the board plane" } else { "Azimuth around the board" };
    canvas(shape).size(space::ROW_H, space::ROW_H).help(hint).label(hint)
}
