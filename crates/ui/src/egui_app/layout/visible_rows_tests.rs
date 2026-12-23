//! Gate map: ui::egui_app::layout::visible_rows.
//! Provenance: our own comparison with a complete egui list in the same scroll area.

use crate::egui_app::{layout, test_harness::Harness};
use egui_kittest::kittest::Queryable;

const GROUPS: usize = 70;

#[derive(Default)]
struct List {
    clip: bool,
    offset: f32,
    end: f32,
    drawn: Vec<usize>,
    clicked: Vec<usize>,
    footer: Option<(egui::Id, egui::Rect)>,
}

fn frame(ui: &mut egui::Ui, list: &mut List, lines: usize) {
    list.drawn.clear();
    let area = egui::ScrollArea::vertical().vertical_scroll_offset(list.offset).show(ui, |ui| {
        let mut row = |ui: &mut egui::Ui, i: usize| {
            list.drawn.push(i);
            ui.horizontal(|ui| {
                if layout::small_button(ui, format!("Remove {i:02}")).clicked() {
                    list.clicked.push(i);
                }
            });
            for _ in 1..lines {
                ui.horizontal(|ui| layout::list_row(ui, "Details"));
            }
        };
        if list.clip {
            super::draw(ui, GROUPS, lines, row);
        } else {
            for i in 0..GROUPS {
                row(ui, i);
            }
        }
        let footer = layout::list_row(ui, "After the list");
        list.footer = Some((footer.id, footer.rect));
    });
    list.end = area.content_size.y - area.inner_rect.height();
}

#[test]
fn clipping_preserves_the_footer_and_original_click_indices() {
    for lines in [1, 2] {
        let mut h = Harness::builder().with_size(egui::vec2(320.0, 204.0))
            .build_ui_state(move |ui, list| frame(ui, list, lines), List::default());
        h.run_steps(3);
        let end = h.state().end;
        for (i, offset) in [(0, 0.0), (35, end / 2.0), (69, end)] {
            h.state_mut().offset = offset;
            h.state_mut().clip = false;
            h.run_steps(3);
            let footer = h.state().footer.expect("reference footer");
            h.state_mut().clip = true;
            h.run_steps(3);
            assert_eq!(h.state().footer, Some(footer), "{lines} lines at {offset}");
            let drawn = &h.state().drawn;
            assert!(drawn.len() < GROUPS / 2 && drawn.contains(&i), "{drawn:?}");
            if i == 35 {
                assert!(!drawn.contains(&0) && !drawn.contains(&69), "{drawn:?}");
            }
            h.get_by_label(&format!("Remove {i:02}")).click();
            h.run_steps(3);
            assert_eq!(std::mem::take(&mut h.state_mut().clicked), vec![i]);
        }
    }
}
