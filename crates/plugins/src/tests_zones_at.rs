use serde_json::json;

use crate::tests::{engine, error, go, value};
use crate::Mode;

#[test]
fn zones_at_takes_nanometres_only() {
    let mut engine = engine("zones-at-nm");
    let fraction = error(go(&mut engine, "return falcon.board.zonesAt([[12500000.5, 3000000]]);", Mode::Apply));
    assert!(fraction.contains("12500000.5 is not a whole number of nanometres"), "{fraction}");
    assert!(fraction.contains("write 12.5 mm as 12500000"), "{fraction}");
    let guessed = error(go(&mut engine, "return falcon.board.zonesAt([[50, 30]]);", Mode::Apply));
    assert!(guessed.contains("looks like millimetres"), "{guessed}");
    assert!(guessed.contains("write 50 mm as 50000000"), "{guessed}");
    let answered = value(go(&mut engine, "return falcon.board.zonesAt([[50000000, 30000000]]);", Mode::Apply));
    assert_eq!(answered, json!([[]]));
    let points = value(go(&mut engine, "return falcon.board.zonesAt([{ x: 50000000, y: 30000000 }]);", Mode::Apply));
    assert_eq!(points, json!([[]]));
}
