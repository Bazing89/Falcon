#[test]
fn a_length_shows_kicad_decimals_for_its_unit() {
    use crate::shell::model::{Units, field_length, length_text};
    assert_eq!(length_text(110_490_000, Units::Mm), "110.4900 mm");
    assert_eq!(length_text(254_000, Units::Mil), "10.00 mil");
    assert_eq!(length_text(25_400_000, Units::Inch), "1.0000 in");
    assert_eq!([field_length(203_200, Units::Mm), field_length(203_200, Units::Mil), field_length(203_200, Units::Inch)], ["0.2032", "8", "0.008"], "a prefilled edit field shows KiCad's full precision");
}

#[test]
fn every_motion_token_settles_inside_200_ms_without_overshoot() {
    use super::motion::{FAST, MODERATE, SLOW};
    for (name, spring) in [("FAST", FAST), ("MODERATE", MODERATE), ("SLOW", SLOW)] {
        let settled = spring.settling_duration(0.02);
        assert!(settled <= 0.2, "{name} settles in {settled} s");
        assert!(spring.bounce <= 0.0, "{name} overshoots");
    }
    assert!(super::motion::FAST_EXIT < 0.2 && super::motion::MODERATE_EXIT < 0.2);
}

#[test]
fn the_default_fade_of_every_mounted_element_and_dialog_runs_on_the_motion_tokens() {
    use super::motion::{MODERATE, MODERATE_EXIT};
    let springs = rune::default_transition().springs;
    assert_eq!(springs.enter, MODERATE);
    assert_eq!(springs.exit.duration, MODERATE_EXIT);
    assert!(springs.exit.bounce <= 0.0);
    assert!(springs.exit.settling_duration(0.02) <= 0.2);
}

#[test]
fn pull_request_strips_draw_sheets_in_the_app_colours() {
    for appearance in super::Appearance::ALL {
        let app: std::collections::HashMap<_, _> = super::schematic::sheet_colors(super::LayerPalette::Falcon, &appearance.colors(), None).into_iter().collect();
        let strip = falcon_render::sch::falcon_sheet_theme(appearance == super::Appearance::Cold);
        assert_eq!(strip.len(), app.len());
        for (layer, color) in strip {
            let own = &app[&layer];
            let apart = [own.r - color.r, own.g - color.g, own.b - color.b, own.a - color.a].into_iter().fold(0.0_f64, |most, gap| most.max(gap.abs()));
            assert!(apart < 0.01, "layer {layer} in {appearance:?}: {own:?} and {color:?}");
        }
    }
}

#[test]
fn guides_and_their_labels_read_against_their_ground_in_both_themes() {
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let contrast = |a: rune::Color, b: rune::Color| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        assert!(contrast(c.guide, c.ground) >= 4.5, "{}: the guide on its casing", appearance.name());
        assert!(contrast(c.guide_ink, c.guide) >= 4.5, "{}: the spacing label", appearance.name());
        assert_ne!(c.guide, c.accent, "{}: KiCad's snap lines use the accent", appearance.name());
    }
}

#[test]
fn the_state_ladder_sits_apart_from_the_ground_in_both_themes() {
    let over = |top: rune::Color, bottom: rune::Color| rune::Color {
        r: top.r * top.a + bottom.r * (1.0 - top.a),
        g: top.g * top.a + bottom.g * (1.0 - top.a),
        b: top.b * top.a + bottom.b * (1.0 - top.a),
        a: 1.0,
    };
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let ratio = |a: rune::Color, b: rune::Color| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        let ground = c.panel;
        let gap = |x: rune::Color| (luminance(x) - luminance(ground)).abs();
        let hover = over(c.hover, ground);
        let selected = over(c.selected_wash, ground);
        let pressed = over(c.pressed, ground);
        assert!(gap(hover) >= 0.03, "{}: a hovered row differs from the ground by at least 0.03", appearance.name());
        assert!(gap(selected) >= 0.06, "{}: a selected row differs from the ground by at least 0.06", appearance.name());
        assert!(gap(selected) > gap(hover), "{}: selected sits further from the ground than hover", appearance.name());
        assert!(gap(pressed) > gap(selected), "{}: pressed sits further from the ground than selected", appearance.name());
        let disabled = over(c.disabled_ink, ground);
        let inked = over(c.ink, ground);
        assert!(gap(disabled) < gap(inked), "{}: disabled ink sits closer to the ground than rest ink", appearance.name());
        assert!(ratio(over(c.focus_ring, selected), selected) >= 3.0, "{}: the focus ring reads on a selected row at 3:1", appearance.name());
    }
}

#[test]
fn the_primary_pair_reads_on_the_ground_in_both_themes_without_a_hue() {
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let contrast = |a: rune::Color, b: rune::Color| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        assert!(contrast(c.primary_fill, c.ground) >= 4.5, "{}: the primary fill reads on the ground", appearance.name());
        assert!(contrast(c.primary_ink, c.primary_fill) >= 4.5, "{}: the primary ink reads on its fill", appearance.name());
        let spread = c.primary_fill.r.max(c.primary_fill.g).max(c.primary_fill.b) - c.primary_fill.r.min(c.primary_fill.g).min(c.primary_fill.b);
        assert!(spread < 0.09, "{}: the primary fill carries no hue ({spread})", appearance.name());
        let [_, a, b, _] = c.accent.to_oklab();
        let hue = b.atan2(a).to_degrees();
        assert!((hue - 48.0).abs() < 1.0, "{}: expected orange data marks, got hue {hue}", appearance.name());
    }
}

#[test]
fn kit_controls_draw_focus_in_the_ring_ink_not_the_accent() {
    for appearance in super::Appearance::ALL {
        let theme = super::Theme::of(appearance);
        assert_eq!(theme.kit.c.border_focus, theme.c.focus_ring, "{}: a focus ring is never a colour", appearance.name());
    }
}

#[test]
fn the_cold_theme_tells_a_pressed_control_from_an_active_one() {
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        assert_ne!(c.active, c.pressed, "{}: a pressed control looks like an active one", appearance.name());
    }
}

