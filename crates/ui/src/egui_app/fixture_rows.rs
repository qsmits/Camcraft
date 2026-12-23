//! One fixture's row on the Fixtures page (#509): drawn to fit a
//! default-width properties pane - the name and its position wrap on
//! one line, the verbs (Place, Locate part, Unmark, Delete) stand on the next, the
//! Fixed caption wraps instead of truncating, and the place draft is a
//! labelled X / Y / Z / roll / pitch / yaw form, with the Model page's six
//! quarter-turn buttons (#2174), one click from every row. Every edit
//! still lands through the same commands (`MoveFixture`,
//! `SetFixtureFixed`, `UntagFixture`, `DeleteFixture`); the draft is
//! view state, never history.
//! A built-in vise (#788) adds its jaw opening: Set and "Open to stock",
//! each one `SetVise`. A built-in accessory (#789) adds its figures and
//! "Apply sizes", one `SetAccessory` (`fixture_accessory_rows`).
//! Provenance: our own layout over our own commands; specced from the
//! contributor's hands-on report on #509, no HSMWorks material involved.

use egui::Ui;

use camcraft_app::schema::Location;
use camcraft_app::{fixture, model, units};

use crate::state::{CommandKind, FixtureUi, State, euler_deg, quat_yaw_deg};

use super::layout::prop_row;
use super::fields::{num_plain_row, num_row};

const FIXED_HELP: &str = "On: a table or tailstock - it stands still while a rotary turns the part, \
     so it is collision-checked in the machine frame. Off: a chuck, turning with the part.";

/// The draft that opens `name`'s place form at where it stands now.
fn draft_of(name: &str, loc: &Location) -> FixtureUi {
    let [roll, pitch, yaw] = euler_deg(loc.rot);
    FixtureUi {
        name: name.to_owned(),
        x: loc.pos.x,
        y: loc.pos.y,
        z: loc.pos.z,
        roll_deg: roll,
        pitch_deg: pitch,
        yaw_deg: yaw,
    }
}

/// Draw one fixture in the card grammar (ui/card-layout, G6, R8): the item
/// line (its name, what it is, and a "..." menu with Place, Locate part,
/// Unmark and Delete), the place or locate form while armed, a vise's rows,
/// its position on one row, its own rows (plate, accessory, profile), and an
/// "Advanced" fold with the collision mesh and the Fixed flag. `loc` is
/// where it stands, `fixed` its current turns-with-the-part flag.
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str, loc: &Location, fixed: bool) {
    let u = state.units();
    let def = model::find_by_name(&state.world, name).and_then(|e| fixture::def_of(&state.world, &e));
    item_line(ui, state, name, loc, def.as_ref());
    if state.fixture_ui.name == name {
        place_form(ui, state, name);
    }
    if super::locate_form::armed_for(state, name, None) {
        super::locate_form::form(ui, state);
    }
    if let Some(d) = &def
        && let Some(p) = &d.vise
    {
        super::vise_card::rows(ui, state, name, p, d.setup.clone());
    }
    // R8 with section 4's short form for a read-only value: trailing zeros
    // dropped, so the three coordinates fit one line of the field column.
    let mm = |v: f64| {
        // In the pages' 0.01 mm steps: float noise (21.7195) reads 21.72.
        let t = units::len(super::stock_info::snap_len(v), u, 3);
        let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_owned() } else { t };
        // Dust under the shown step is a plain 0, never "-0".
        if t == "-0" { "0".to_owned() } else { t.replace('-', "\u{2212}") }
    };
    let pos = format!("X {}  Y {}  Z {} {}", mm(loc.pos.x), mm(loc.pos.y), mm(loc.pos.z), u.suffix());
    super::layout::grammar::value(ui, POSITION, &pos);
    let [r, pt, y] = euler_deg(loc.rot);
    if r.abs() > 0.05 || pt.abs() > 0.05 || y.abs() > 0.05 {
        super::layout::grammar::value(ui, "Turned", &angles_text(loc.rot));
    }
    super::fixture_plate_rows::plate_rows(ui, state, name);
    super::fixture_accessory_rows::sizes(ui, state, name);
    super::fixture_profile_rows::row(ui, state, name);
    advanced(ui, state, name, fixed);
}

/// The position row's label.
pub(crate) const POSITION: &str = "Position";
/// The accessible name of an item's "..." menu, after its name.
pub(crate) const ITEM_MENU: &str = "actions";

/// The item line: name, what it is, and the item's menu (G6).
fn item_line(ui: &mut Ui, state: &mut State, name: &str, loc: &Location, def: Option<&camcraft_app::schema::FixtureDef>) {
    let u = state.units();
    let what = match def {
        Some(d) if d.vise.is_some() => {
            let p = d.vise.as_ref().map(|p| p.max_opening).unwrap_or_default();
            let along = if (quat_yaw_deg(loc.rot).abs() / 90.0).round() as i64 % 2 == 0 { "X" } else { "Y" };
            format!("Built-in vise · jaws along {along} · opens {} {}", units::len(p, u, 3), u.suffix())
        }
        Some(d) if d.accessory.is_some() => match d.accessory.as_ref().and_then(camcraft_app::accessory::shank::of) {
            Some(h) => format!("Block and shank · Ø{} {}", units::len(h.shank_diameter, u, 3), u.suffix()),
            None => "Built-in accessory".to_owned(),
        },
        _ => "Fixture".to_owned(),
    };
    let mut pick = None;
    // The line keeps to the visible pane, so its menu button is never cut.
    let cut = super::layout::pane_cut(ui);
    let room = egui::Rect::from_min_size(cut.min, egui::vec2(cut.width(), 2.0 * ui.spacing().interact_size.y + 4.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let resp = super::layout::kit_button(ui, true, true, "\u{b7}\u{b7}\u{b7}");
            let menu = format!("{name} {ITEM_MENU}");
            resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(menu.as_str()));
            let items = [
                solidcraft_ui_kit::Item::action("place", "Place\u{2026}", ""),
                solidcraft_ui_kit::Item::action("locate", "Locate part\u{2026}", ""),
                solidcraft_ui_kit::Item::action("unmark", "Unmark", ""),
                solidcraft_ui_kit::Item::sep(),
                solidcraft_ui_kit::Item { danger: true, ..solidcraft_ui_kit::Item::action("delete", "Delete", "") },
            ];
            pick = solidcraft_ui_kit::Menu::button_items(&resp.on_hover_text(menu.as_str()), &items).map(|i| i.id);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
                ui.add(egui::Label::new(egui::RichText::new(what).small().weak()).truncate());
            });
        });
    });
    match pick.as_deref() {
        Some("place") => state.fixture_ui = if state.fixture_ui.name == name { FixtureUi::default() } else { draft_of(name, loc) },
        Some("locate") => super::locate_form::arm_or_stop(state, name, None),
        Some("unmark") => state.pending.push_back(CommandKind::UntagFixture(name.to_owned())),
        Some("delete") => state.pending.push_back(CommandKind::DeleteFixture(name.to_owned())),
        _ => {}
    }
}

/// The item's Advanced fold: how the collision check sees it, and whether
/// it turns with the part (M13.8 (2), #339). Each change is its command.
fn advanced(ui: &mut Ui, state: &mut State, name: &str, fixed: bool) {
    let mesh = state.fixture_mesh_state(name).map(|m| m.label().to_owned());
    super::layout::grammar::fold(ui, ("fixture-advanced", name), &[], |ui| {
        if let Some(m) = &mesh {
            super::layout::grammar::value(ui, "Collision", m);
        }
        let mut on = fixed;
        if ui.checkbox(&mut on, "Fixed (does not turn with the part)").on_hover_text(FIXED_HELP).changed() {
            state.pending.push_back(CommandKind::SetFixtureFixed { name: name.to_owned(), fixed: on });
        }
    });
}

/// The row's orientation text: the yaw alone for an upright fixture,
/// all three angles (the place form's) once it is tilted (#2174).
fn angles_text(rot: [f64; 4]) -> String {
    let [r, p, y] = euler_deg(rot);
    if r.abs() < 0.05 && p.abs() < 0.05 {
        format!("yaw {:.1}°", quat_yaw_deg(rot))
    } else {
        format!("roll {r:.1}°  pitch {p:.1}°  yaw {y:.1}°")
    }
}

/// The quarter-turn buttons (#2174): the Model page's six, two rows of
/// three, each one `TurnFixture` that lands at once.
const TURNS: [(&str, usize, f64); 6] =
    [("X+", 0, 90.0), ("X-", 0, -90.0), ("Y+", 1, 90.0), ("Y-", 1, -90.0), ("Z+", 2, 90.0), ("Z-", 2, -90.0)];

/// The place draft: one labelled field per axis and the Model page's
/// three angles, then Apply, which queues `MoveFixture` - the one
/// undoable way a fixture moves. The quarter-turn buttons below queue a
/// `TurnFixture` each (#2174), as the Model page's turn a model.
fn place_form(ui: &mut Ui, state: &mut State, name: &str) {
    let u = state.units();
    let d = &mut state.fixture_ui;
    prop_row(ui, "Place X", |ui| num_row(ui, u, &mut d.x));
    prop_row(ui, "Place Y", |ui| num_row(ui, u, &mut d.y));
    prop_row(ui, "Place Z", |ui| num_row(ui, u, &mut d.z));
    prop_row(ui, "Tilt about X (roll)", |ui| num_plain_row(ui, &mut d.roll_deg));
    prop_row(ui, "Tilt about Y (pitch)", |ui| num_plain_row(ui, &mut d.pitch_deg));
    prop_row(ui, "Turn about Z (yaw)", |ui| num_plain_row(ui, &mut d.yaw_deg));
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if ui.small_button("Apply").clicked() {
            let d = &state.fixture_ui;
            state.pending.push_back(CommandKind::MoveFixture {
                name: name.to_owned(),
                pos: [d.x, d.y, d.z],
                roll_deg: d.roll_deg,
                pitch_deg: d.pitch_deg,
                yaw_deg: d.yaw_deg,
            });
        }
    });
    ui.label("Quarter-turns about world axes (apply immediately):");
    for row in [0usize, 3] {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            for (label, axis, degrees) in &TURNS[row..row + 3] {
                if ui.small_button(format!("Turn {label}")).clicked() {
                    state.pending.push_back(CommandKind::TurnFixture { name: name.to_owned(), axis: *axis, degrees: *degrees });
                }
            }
        });
    }
}
