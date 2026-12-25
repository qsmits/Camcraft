//! #7557: the 3D selection takes SolidCraft's `sel_face` and `sel_edge`.
//! The inks are the tokens of the live theme (not the rest amber), follow a
//! theme change without a restart, and keep apart from the verdict and the
//! toolpath colours under every colour-vision eye.
//! Provenance: our own tests over our own palettes; the metric is the
//! CIEDE2000 of `cvd`.

use camcraft_app::schema::ColorVision;

use crate::egui_app::colorvision::{self, MIN_DE00, ink3, palette_for, selection_inks};
use crate::egui_app::cvd;
use crate::state::State;

const ALL: [ColorVision; 4] = [ColorVision::Off, ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan];

fn wide(c: [f32; 3]) -> [f64; 3] {
    [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
}

fn seen(mode: ColorVision, a: [f32; 3], b: [f32; 3]) -> f64 {
    cvd::seen_apart(wide(a), wide(b), mode)
}

/// Pin: the face ink is `sel_face` and the edge ink `sel_edge` of the
/// built-in tokens, on each ground and in each mode (fails if a table row
/// goes back to a literal).
#[test]
fn the_selection_inks_are_the_solidcraft_tokens() {
    let want = |dark: bool| {
        let t = if dark { solidcraft_theme::Tokens::dark() } else { solidcraft_theme::Tokens::light() };
        (ink3(t.sel_face), ink3(t.sel_edge))
    };
    for light in [false, true] {
        for mode in ALL {
            assert_eq!(selection_inks(mode, light), want(!light), "{mode:?} light {light}");
            let p = palette_for(mode, light);
            assert_eq!((p.select_hot, p.select_warm), want(!light), "table {mode:?} light {light}");
        }
    }
}

/// Pin: the selection no longer wears the rest amber, and it reads as
/// neither rest nor gouge under any eye, on any ground set.
#[test]
fn the_selection_is_neither_a_rest_nor_a_gouge_mark() {
    for light in [false, true] {
        for mode in ALL {
            let p = palette_for(mode, light);
            for (name, sel) in [("face", p.select_hot), ("edge", p.select_warm)] {
                for (other, c) in [("rest", p.rest), ("gouge", p.gouge)] {
                    let d = seen(mode, sel, c);
                    assert!(d >= MIN_DE00, "{mode:?} light {light}: {name}/{other} {d:.1}");
                }
            }
        }
    }
}

/// Pin: the selected edge and face stay apart from the toolpath move
/// colours that are lines over the part (feed and plunge), under each eye.
#[test]
fn the_selection_stays_apart_from_feed_and_plunge() {
    for light in [false, true] {
        for mode in ALL {
            let p = palette_for(mode, light);
            for (name, sel) in [("face", p.select_hot), ("edge", p.select_warm)] {
                for (other, c) in [("feed", p.feed), ("plunge", p.plunge)] {
                    let d = seen(mode, sel, c);
                    assert!(d >= MIN_DE00 * 0.5, "{mode:?} light {light}: {name}/{other} {d:.1}");
                }
            }
        }
    }
}

/// Numbers for the PR table; asserts only that the table prints.
#[test]
fn the_selection_contrast_table() {
    for light in [false, true] {
        for mode in ALL {
            let p = palette_for(mode, light);
            let row = |sel: [f32; 3]| {
                [("rest", p.rest), ("gouge", p.gouge), ("unjudged", p.unjudged), ("feed", p.feed), ("rapid", p.rapid), ("plunge", p.plunge), ("clean", p.clean)]
                    .map(|(n, c)| format!("{n} {:.1}", seen(mode, sel, c)))
                    .join(", ")
            };
            eprintln!("TABLE {mode:?} light {light} face: {}", row(p.select_hot));
            eprintln!("TABLE {mode:?} light {light} edge: {}", row(p.select_warm));
            eprintln!("TABLE {mode:?} light {light} stock drawn sel/plain: {:.1}", seen(mode, p.stock_drawn(true), p.stock_drawn(false)));
        }
    }
}

/// Pin: the viewport palette follows the live theme at run time. A theme
/// file's palette for the dark base changes the ink on the next read, and
/// removing it brings the built-in tokens back; no restart in between.
#[test]
fn the_viewport_palette_follows_the_theme_at_run_time() {
    let state = State::new();
    let before = colorvision::palette_live(&state.session_prefs);
    assert_eq!(before.select_hot, ink3(solidcraft_theme::Tokens::dark().sel_face));
    let mut tokens = solidcraft_theme::Tokens::dark();
    tokens.sel_face = egui::Color32::from_rgb(200, 30, 120);
    tokens.sel_edge = egui::Color32::from_rgb(250, 250, 10);
    solidcraft_theme::set_custom(Some(solidcraft_theme::Custom { dark: true, tokens }));
    let during = colorvision::palette_live(&state.session_prefs);
    solidcraft_theme::set_custom(None);
    assert_eq!(during.select_hot, ink3(tokens.sel_face));
    assert_eq!(during.select_warm, ink3(tokens.sel_edge));
    assert_eq!(colorvision::palette_live(&state.session_prefs), before, "the built-in tokens are back");
    // The rest of the palette is the mode's own.
    assert_eq!(during.rest, before.rest);
}

/// Pin: the light viewport reads the light set, and a selected edge and
/// face read on it (3:1 for a graphic).
#[test]
fn the_selection_reads_on_the_light_and_the_dark_ground() {
    for (light, ground) in [(false, crate::egui_app::theme::Tokens::DARK.viewport), (true, crate::egui_app::theme::Tokens::LIGHT.viewport)] {
        for (name, c) in [("face", selection_inks(ColorVision::Off, light).0), ("edge", selection_inks(ColorVision::Off, light).1)] {
            let r = crate::egui_app::contrast::ratio(colorvision::ink(c), ground);
            eprintln!("TABLE ground light {light} {name} {r:.2}:1");
            assert!(r >= 2.9, "{name} on the {} ground reads {r:.2}:1", if light { "light" } else { "dark" });
        }
    }
}

/// Pin: hover and the Geometry-page picks are not the selection. Each
/// overlay ink that marks a hovered or picked item stays 20 or more
/// CIEDE2000 from the selected face and edge, on each ground.
#[test]
fn hover_and_picks_stay_different_from_the_selection() {
    use crate::egui_app::ground_ink::{Overlay, overlay_ink};
    for light in [false, true] {
        let (face, edge) = selection_inks(ColorVision::Off, light);
        for o in [Overlay::Hover, Overlay::RowHover, Overlay::Pick] {
            for (name, sel) in [("face", face), ("edge", edge)] {
                let d = seen(ColorVision::Off, overlay_ink(o, light), sel);
                eprintln!("TABLE hover {o:?} light {light} vs {name}: {d:.1}");
                assert!(d >= MIN_DE00, "{o:?} light {light} vs {name}: {d:.1}");
            }
        }
    }
}

/// Second action: a selected model that is hidden draws nothing (so no
/// selection ink shows), and it is a selected, drawn part again when it is
/// shown; the selection itself never left. A theme switch in between does
/// not touch the selected state.
#[test]
fn a_selected_model_that_is_hidden_draws_nothing_and_returns_selected() {
    use camcraft_app::commands::ImportModel;
    use camcraft_app::geometry::{Point3, cube};
    let mut st = State::new();
    st.history.execute(&st.world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 10.0))));
    st.pending.push_back(crate::state::CommandKind::Select(Some("part".into())));
    st.drain_actions();
    let drawn = |st: &State| crate::egui_app::world::collect(st).parts.iter().filter(|p| !p.stock && p.selected).count();
    assert_eq!(drawn(&st), 1, "selected and drawn");
    st.hidden_models.push("part".into());
    assert_eq!(drawn(&st), 0, "hidden: nothing is drawn");
    crate::egui_app::theme::set_current(&crate::egui_app::theme::Tokens::LIGHT);
    st.hidden_models.clear();
    assert_eq!(drawn(&st), 1, "shown again, still selected, after a theme switch");
    crate::egui_app::theme::set_current(&crate::egui_app::theme::Tokens::DARK);
}

/// Pin: a rapid line over a selected face or edge stays 20 or more apart
/// from `sel_face` and `sel_edge` under each eye, on each ground (the old
/// rapid blues were 1.7 to 16), and keeps its distance from the other move
/// inks, rest, gouge and the pick violet.
#[test]
fn a_rapid_line_stays_clear_of_the_selection_and_the_other_inks() {
    use crate::egui_app::ground_ink::{Overlay, overlay_ink};
    for light in [false, true] {
        for mode in ALL {
            let p = palette_for(mode, light);
            let pick = overlay_ink(Overlay::Pick, light);
            for (name, c) in [("face", p.select_hot), ("edge", p.select_warm)] {
                let d = seen(mode, p.rapid, c);
                eprintln!("TABLE rapid {mode:?} light {light} vs {name}: {d:.1}");
                assert!(d >= MIN_DE00, "{mode:?} light {light}: rapid/{name} {d:.1}");
            }
            for (name, c) in [("feed", p.feed), ("plunge", p.plunge), ("rest", p.rest), ("gouge", p.gouge), ("pick", pick)] {
                let d = seen(mode, p.rapid, c);
                eprintln!("TABLE rapid {mode:?} light {light} vs {name}: {d:.1}");
                assert!(d >= MIN_DE00, "{mode:?} light {light}: rapid/{name} {d:.1}");
            }
        }
    }
}

/// Pin: the rapids of the operations that are not selected can be seen on a plain
/// part and are never taken for the rapids of the selected one, under each eye.
#[test]
fn the_rapids_of_the_other_operations_show_on_a_plain_part() {
    use crate::egui_app::{ground_ink::other_rapid, theme::Tokens};
    // The drawn faces of a plain part from the start view: the top and a flank.
    let part = [[0.52, 0.55, 0.60], [0.58, 0.61, 0.66]];
    for (light, ground) in [(false, Tokens::DARK.viewport), (true, Tokens::LIGHT.viewport)] {
        for mode in ALL {
            let p = palette_for(mode, light);
            let others = other_rapid(p.rapid_others, crate::path_overlay::OTHERS_DIM, ground);
            for face in part {
                let d = seen(mode, others, face);
                assert!(d >= MIN_DE00, "{mode:?} light {light}: other rapid/part {d:.1}");
            }
            let d = seen(mode, others, p.rapid);
            assert!(d >= MIN_DE00, "{mode:?} light {light}: other rapid/selected rapid {d:.1}");
        }
    }
}
