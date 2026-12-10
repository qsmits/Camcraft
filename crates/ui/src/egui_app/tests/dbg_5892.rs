use super::*;

#[test]
fn dbg_5892() {
    let mut h = shell_harness();
    h.run();
    let p = hud(h.state()).nav_rect(viewcube::Nav::Top).center();
    set_pos(&mut h, p);
    eprintln!("DBG layer at p: {:?}", h.ctx.layer_id_at(p));
    button_at(&mut h, egui::PointerButton::Primary, p, true);
    eprintln!("DBG after press layer: {:?}", h.ctx.layer_id_at(p));
    button_at(&mut h, egui::PointerButton::Primary, p, false);
    h.run_steps(2);
    eprintln!("DBG name={}", viewcube::caption::view_name(&h.state().state.cam));
    for _ in 0..3 { h.run(); }
    let p = hud(h.state()).nav_rect(viewcube::Nav::Front).center();
    set_pos(&mut h, p);
    button_at(&mut h, egui::PointerButton::Primary, p, true);
    button_at(&mut h, egui::PointerButton::Primary, p, false);
    eprintln!("DBG second name={}", viewcube::caption::view_name(&h.state().state.cam));
}
