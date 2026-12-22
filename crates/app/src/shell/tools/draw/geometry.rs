use falcon_engine::core::pcb_draw::arc_geometry;
use falcon_engine::geom::V2;
use falcon_engine::pcb::shape::{Shape as BoardShape, ShapeType};
use falcon_engine::pcb::trigo::{EdaAngle, rotate_point_about};
use serde_json::{Value, json};

use super::{BEZIER_STEPS, at_json};

pub(super) fn snapped_direction(origin: V2, at: V2) -> V2 {
    let vector = at - origin;
    let length = f64::from(vector.euclidean_norm());
    let angle = (degrees(vector) / 45.0).round() * 45.0;
    let (sin, cos) = angle.to_radians().sin_cos();
    origin + V2::new((length * cos).round() as i32, (length * sin).round() as i32)
}

pub(super) fn bezier_geometry(points: &[V2], cursor: V2) -> Option<(V2, V2, V2, V2)> {
    let start = *points.first()?;
    Some(match points.len() {
        1 => (start, cursor, cursor, cursor),
        2 => (start, points[1], cursor, cursor),
        _ => (start, points[1], points[2], points[2] + points[2] - cursor),
    })
}

pub(super) fn bezier_polyline(start: V2, c1: V2, c2: V2, end: V2) -> Vec<V2> {
    let [p0, p1, p2, p3] = [start, c1, c2, end].map(|v| (f64::from(v.x), f64::from(v.y)));
    (0..=BEZIER_STEPS)
        .map(|k| {
            let t = f64::from(k) / f64::from(BEZIER_STEPS);
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            V2::new((w[0] * p0.0 + w[1] * p1.0 + w[2] * p2.0 + w[3] * p3.0).round() as i32, (w[0] * p0.1 + w[1] * p1.1 + w[2] * p2.1 + w[3] * p3.1).round() as i32)
        })
        .collect()
}

pub(super) fn degrees(v: V2) -> f64 {
    EdaAngle::from_vector(f64::from(v.x), f64::from(v.y)).0.rem_euclid(360.0)
}

pub(super) fn subtended(start: f64, end: f64, clockwise: bool) -> f64 {
    let mut angle = end - start;
    if end <= start {
        angle += 360.0;
    }
    if clockwise {
        angle -= 360.0;
    }
    -angle
}

pub(super) fn bezier_args(start: V2, c1: V2, c2: V2, end: V2) -> Value {
    json!({ "start": at_json(start), "c1": at_json(c1), "c2": at_json(c2), "end": at_json(end) })
}

pub(super) fn arc_points(origin: V2, start: V2, end: V2, clockwise: bool) -> Option<Vec<V2>> {
    let (arc_start, arc_end) = arc_geometry(origin, start, end, clockwise).ok()?;
    let mut shape = BoardShape::new(ShapeType::Arc);
    (shape.base.arc_center, shape.base.start, shape.base.end) = (origin, arc_start, arc_end);
    let sweep = shape.base.arc_angle().0;
    let steps = 96;
    Some((0..=steps).map(|k| rotate_point_about(arc_start, origin, EdaAngle(-sweep * f64::from(k) / f64::from(steps)))).collect())
}
