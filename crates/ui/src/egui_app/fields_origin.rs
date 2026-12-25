//! The number that a field showed first. A field shows fewer digits than the
//! document stores (four decimals of an inch), so a number typed back after
//! another edit would store the short text. It gives the stored number of the
//! first look again, to the last bit.
//! Provenance: our own commit policy over egui's documented temp data.

use egui::Ui;

/// What a field showed first and what it wrote last. A stored number that is
/// neither came from elsewhere (undo, an agent, another operation): the first
/// look is then of that one.
#[derive(Clone, Copy, PartialEq)]
struct First {
    stored: f64,
    written: f64,
    /// What the shown number was measured from.
    frame: u64,
}

/// Draw the field of `v` with `draw`; `shown` is its text of a stored number.
/// `frame` names what the shown number is measured from: another one starts a
/// new first look. The field keeps one, so a zero that moves leaves nothing.
pub(in crate::egui_app) fn kept<R>(
    ui: &mut Ui,
    v: &mut f64,
    frame: u64,
    shown: impl Fn(f64) -> String,
    draw: impl FnOnce(&mut Ui, &mut f64) -> R,
) -> R {
    let key = ui.next_auto_id().with("first_number");
    let was = ui.data(|d| d.get_temp::<First>(key));
    let mut first = was
        .filter(|f| f.frame == frame && (*v == f.stored || *v == f.written))
        .unwrap_or(First { stored: *v, written: *v, frame });
    let before = *v;
    let out = draw(ui, v);
    if *v != before && *v != first.stored && shown(*v) == shown(first.stored) {
        *v = first.stored;
    }
    first.written = *v;
    if was != Some(first) {
        ui.data_mut(|d| d.insert_temp(key, first));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of one field; `typed` is what the user leaves in it.
    fn draw(ctx: &egui::Context, v: &mut f64, frame: u64, typed: Option<f64>) {
        // The textures delta must be taken (egui panics when it is dropped).
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            kept(ui, v, frame, |v| format!("{v:.1}"), |_, v| *v = typed.unwrap_or(*v));
        });
        out.textures_delta.clear();
    }

    /// Review of #8857: each work zero left an entry behind.
    #[test]
    fn a_field_keeps_one_first_number_however_often_the_zero_moves() {
        let (ctx, mut v) = (egui::Context::default(), 1.0);
        for zero in 0..50 {
            draw(&ctx, &mut v, f64::from(zero).to_bits(), None);
        }
        assert_eq!(ctx.data(|d| d.count::<First>()), 1);
    }

    /// The shown text of one zero is not the text of another: the number that
    /// was there first under the old zero does not come back under the new one.
    #[test]
    fn a_new_zero_starts_a_new_first_number() {
        let (ctx, mut v) = (egui::Context::default(), 1.04);
        draw(&ctx, &mut v, 1, None);
        draw(&ctx, &mut v, 1, Some(3.0));
        draw(&ctx, &mut v, 1, Some(1.0));
        assert_eq!(v, 1.04, "typed back under the same zero");
        draw(&ctx, &mut v, 1, Some(3.0));
        draw(&ctx, &mut v, 2, None);
        draw(&ctx, &mut v, 2, Some(1.0));
        assert_eq!(v, 1.0, "typed under another zero");
    }
}
