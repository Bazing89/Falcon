use falcon_engine::geom::V2;
use falcon_engine::kiid::Kiid;

use super::super::super::palette::form::sheet_of;
use super::super::super::State;

pub(super) struct SheetHit {
    pub(super) id: Kiid,
    pub(super) name: String,
    pub(super) side: &'static str,
    pub(super) offset: i64,
    pub(super) at: V2,
}

pub(super) fn sheet_edge(s: &State, at: V2) -> Option<SheetHit> {
    use falcon_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let doc = design.document(&sheet_of(s).0?).ok()?;
    let margin = (8.0 * super::super::per_point(s)).round() as i64;
    design.screen(doc).items.iter().find_map(|item| {
        let SchItem::Sheet(sheet) = item else { return None };
        let (x, y) = (i64::from(at.x - sheet.position.x), i64::from(at.y - sheet.position.y));
        let (w, h) = (i64::from(sheet.size.x), i64::from(sheet.size.y));
        if x < -margin || y < -margin || x > w + margin || y > h + margin {
            return None;
        }
        let (down, across) = (y.clamp(0, h), x.clamp(0, w));
        let sides = [("left", x.abs(), down), ("right", (x - w).abs(), down), ("top", y.abs(), across), ("bottom", (y - h).abs(), across)];
        let (side, _, along) = sides.into_iter().min_by_key(|(_, gap, _)| *gap)?;
        let edge = match side {
            "left" => V2::new(sheet.position.x, sheet.position.y + along as i32),
            "right" => V2::new(sheet.position.x + sheet.size.x, sheet.position.y + along as i32),
            "top" => V2::new(sheet.position.x + along as i32, sheet.position.y),
            _ => V2::new(sheet.position.x + along as i32, sheet.position.y + sheet.size.y),
        };
        Some(SheetHit { id: sheet.uuid, name: sheet.name().to_owned(), side, offset: along * 100, at: edge })
    })
}
