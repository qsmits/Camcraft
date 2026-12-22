//! (walk4: owner JOB walk) THROWAWAY harness (never committed): the owner's "first five minutes" walk
//! as headless 1366x768 screenshots. Each step drives the app the way a user
//! does (ribbon commands through `panes::run_cmd`, window doors through
//! `actions::target`, kit buttons by their label) and writes one PNG to
//! `<repo>/walk-out/NN-name.png`, plus a `WALK` log line with the status.
//! Run: `cargo test -p camcraft-ui --lib flow_walk -- --nocapture --test-threads=1`.
//! Provenance: our own capture rig (guide_images.rs pattern).

use std::path::PathBuf;

use egui::{ColorImage, TextureOptions};
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use camcraft_app::machine::library::MachineSource;
use camcraft_app::operation::KindInfo;

use super::super::world;
use super::*;
use crate::actions;
use crate::state::SetupPage;
use crate::viewport::View3D;

const SIZE: Vec2 = Vec2::new(1366.0, 768.0);

fn out_dir() -> PathBuf {
    let d = super::guide_projects::workspace_root().join("walk-out");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn status(h: &Harness<'static, ShellUi>) -> String {
    h.state().state.status.to_string()
}

/// Render the shell with the real 3D view in its viewport and write the PNG.
fn shot(h: &mut Harness<'static, ShellUi>, file: &str) {
    h.run_steps(3);
    let _gpu_lock = crate::headless_gpu::gpu_guard();
    match crate::headless_gpu::device() {
        Ok(gpu) => {
            let sh = &mut h.state_mut();
            let [w, height] = sh.viewport_points.map(|n| n.max(1.0).round() as u32);
            let mut view = View3D::new(&gpu.device, super::super::shell::VIEW3D_FORMAT, w, height);
            let scene = world::collect(&sh.state);
            view.set_document(&gpu.device, &gpu.queue, &scene.parts);
            view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
            view.set_arrows(&gpu.device, &gpu.queue, &scene.arrows.flat());
            view.set_marks(&gpu.device, &gpu.queue, &scene.marks.flat());
            let (vw, vh) = view.extent();
            let mvp = sh.state.cam.mvp(f64::from(vw.max(1)) / f64::from(vh.max(1)));
            let mut enc = gpu
                .device
                .create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("flow-walk-3d") });
            view.render(&gpu.queue, &mut enc, &mvp, sh.state.cam.eye_f32(), sh.state.display);
            gpu.queue.submit([enc.finish()]);
            if let Some((rgba, rw, rh)) = view.snapshot_rgba(&gpu.device, &gpu.queue) {
                let img = ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &rgba);
                if let Some(tex) = sh.viewport_tex.as_mut() {
                    tex.set(img, TextureOptions::LINEAR);
                }
            }
        }
        Err(e) => println!("WALK note: no headless GPU ({e}), the viewport is the stand-in"),
    }
    h.run_steps(2);
    let Ok(full) = h.render() else {
        println!("WALK {file}: render FAILED");
        return;
    };
    let mut png = Vec::new();
    let enc = PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive);
    if enc.write_image(full.as_raw(), full.width(), full.height(), image::ExtendedColorType::Rgba8).is_err() {
        println!("WALK {file}: encode FAILED");
        return;
    }
    let path = out_dir().join(file);
    let ok = std::fs::write(&path, &png).is_ok();
    println!("WALK {file} ({}x{}, {} bytes, written {ok}) status: {}", full.width(), full.height(), png.len(), status(h));
}

fn cmd(h: &mut Harness<'static, ShellUi>, c: Cmd) {
    panes::run_cmd(c, &mut h.state_mut().state);
    h.run_steps(3);
}

fn settle(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.settle();
    h.run_steps(3);
}

/// Click the first button labelled `label`; false when none is on screen.
fn click(h: &mut Harness<'static, ShellUi>, label: &str) -> bool {
    // The lowest button of that name: a window footer's Close sits below the
    // title row's Close, which shares the name.
    let found = h
        .query_all_by_role_and_label(egui::accesskit::Role::Button, label)
        .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
        .map(|n| n.click())
        .is_some();
    if found {
        h.run_steps(3);
    }
    println!("WALK click {label:?}: {}", if found { "clicked" } else { "NOT ON SCREEN" });
    found
}

fn kind_index(label: &str) -> usize {
    KindInfo::ALL.iter().position(|k| k.label == label).unwrap_or_else(|| panic!("no kind {label}"))
}

fn active_setup(h: &Harness<'static, ShellUi>) -> String {
    camcraft_app::setup::active(&h.state().state.world).unwrap_or_default()
}

/// The catalog tool that best fits `pred`, nearest to `d` mm.
fn catalog_pick(pred: impl Fn(&camcraft_app::tools::Tool) -> bool, d: f64) -> Option<(String, camcraft_app::tools::Tool)> {
    camcraft_app::tools::catalog()
        .into_iter()
        .filter(|(_, t)| pred(t))
        .min_by(|a, b| (a.1.diameter - d).abs().total_cmp(&(b.1.diameter - d).abs()))
        .map(|(n, t)| (n.to_owned(), t))
}

fn create_and_generate(h: &mut Harness<'static, ShellUi>, kind: &str, n: &mut u32, slug: &str) {
    cmd(h, Cmd::Create(kind_index(kind)));
    settle(h);
    let name = match &h.state().state.ui_target {
        UiTarget::Operation(n) if camcraft_app::model::find_by_name(&h.state().state.world, n).is_some() => Some(n.clone()),
        _ => None,
    };
    println!("WALK created {kind}: {name:?}, status: {}", status(h));
    let Some(name) = name else {
        *n += 1;
        shot(h, &format!("{n:02}-{slug}-not-created.png"));
        return;
    };
    *n += 1;
    shot(h, &format!("{n:02}-{slug}-page.png"));
    cmd(h, Cmd::Run);
    settle(h);
    {
        let st = &h.state().state;
        let moves = camcraft_app::model::find_by_name(&st.world, &name)
            .and_then(|e| camcraft_app::model::toolpath_of(&st.world, &e))
            .map_or(0, |tp| tp.path.moves.len());
        println!("WALK generated {name}: {moves} moves, status: {}", status(h));
        if let Some(tp) = camcraft_app::model::find_by_name(&st.world, &name).and_then(|e| camcraft_app::model::toolpath_of(&st.world, &e)) {
            for m in &tp.path.moves {
                println!("WALKMOVE {name} {:?} {:?} -> {:?} arc {:?}", m.kind, m.from, m.to, m.arc);
            }
        }
    }
    *n += 1;
    shot(h, &format!("{n:02}-{slug}-generated.png"));
}


/// Every labelled node on screen, to the log (what a user could read or click).
fn dump(h: &Harness<'static, ShellUi>, tag: &str) {
    use egui_kittest::kittest::NodeT;
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        if a.is_hidden() {
            continue;
        }
        let label = a.label().unwrap_or_default();
        let value = a.value().unwrap_or_default();
        if label.is_empty() && value.is_empty() {
            continue;
        }
        println!("WALKDUMP {tag} | {:?} | {label} | {value} {}", a.role(), if a.is_disabled() { "(disabled)" } else { "" });
    }
}

/// Click the TOPMOST node of that label (any role); false when none.
fn click_top(h: &mut Harness<'static, ShellUi>, label: &str) -> bool {
    let found = h
        .query_all_by_label(label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .map(|n| n.click())
        .is_some();
    if found {
        h.run_steps(3);
    }
    println!("WALK click_top {label:?}: {}", if found { "clicked" } else { "NOT ON SCREEN" });
    found
}

fn has(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn op_target(h: &Harness<'static, ShellUi>) -> Option<String> {
    match &h.state().state.ui_target {
        UiTarget::Operation(n) => Some(n.clone()),
        _ => None,
    }
}

fn gen_info(h: &Harness<'static, ShellUi>, name: &str) {
    let st = &h.state().state;
    let tp = camcraft_app::model::find_by_name(&st.world, name).and_then(|e| camcraft_app::model::toolpath_of(&st.world, &e));
    let moves = tp.as_ref().map_or(0, |t| t.path.moves.len());
    println!("WALK generated {name}: {moves} moves, status: {}", status(h));
    if let Some(tp) = tp {
        let zs = tp.path.moves.iter().map(|m| m.to.z);
        let (mn, mx) = zs.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        println!("WALKZ {name} min Z {mn:.3} max Z {mx:.3}");
        for m in tp.path.moves.iter().take(14) {
            println!("WALKMOVE {name} {:?} {:?} -> {:?}", m.kind, m.from, m.to);
        }
    }
}

/// A user creates an operation from the ribbon (the kind's button), then
/// presses the page's Generate. Falls back to the command when no button
/// of that name is on screen (logged).
fn make_op(h: &mut Harness<'static, ShellUi>, kind: &str, n: &mut u32, slug: &str) -> Option<String> {
    let before = op_target(h);
    // The ribbon: pick the tab (Tab role), then the kind's Button by its short caption.
    let (tab, cap) = match kind {
        "Face" => ("2D", "Face"),
        "2D Pocket" => ("2D", "Pocket"),
        _ => ("Drill", "Drill"),
    };
    let tab_ok = h
        .query_all_by_role_and_label(egui::accesskit::Role::Tab, tab)
        .next()
        .map(|n| n.click())
        .is_some();
    h.run_steps(3);
    let clicked = tab_ok
        && h.query_all_by_role_and_label(egui::accesskit::Role::Button, cap)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .map(|n| n.click())
            .is_some();
    h.run_steps(3);
    println!("WALK ribbon: tab {tab:?} clicked {tab_ok}, button {cap:?} clicked {clicked}");
    let mut name = op_target(h).filter(|t| Some(t) != before.as_ref());
    if name.is_none() {
        println!("WALK NOTE ribbon click on {kind:?} did not create it (clicked={clicked}); using the command");
        cmd(h, Cmd::Create(kind_index(kind)));
        name = op_target(h);
    }
    settle(h);
    println!("WALK created {kind}: {name:?}, status: {}", status(h));
    *n += 1;
    shot(h, &format!("{n:02}-{slug}-page.png"));
    dump(h, &format!("{slug}-page"));
    let name = name?;
    if !click(h, "Generate") {
        println!("WALK NOTE no Generate button; using Cmd::Run");
        cmd(h, Cmd::Run);
    }
    settle(h);
    gen_info(h, &name);
    if kind == "Drill" {
        for g in ["Tool group", "Heights", "Passes", "Feeds", "Cutting data"] {
            if click_top(h, g) {
                *n += 1;
                shot(h, &format!("{n:02}-{slug}-group-{}.png", g.replace(' ', "-")));
                dump(h, &format!("{slug}-group-{g}"));
            }
        }
        *n += 1;
        shot(h, &format!("{n:02}-{slug}-first-generate.png"));
        let moves0 = camcraft_app::model::find_by_name(&h.state().state.world, &name)
            .and_then(|e| camcraft_app::model::toolpath_of(&h.state().state.world, &e))
            .map_or(0, |t| t.path.moves.len());
        if moves0 == 0 {
            println!("WALK DRILL first Generate gave nothing; the user presses Detect holes");
            click(h, "Detect holes");
            settle(h);
            click(h, "Generate");
            settle(h);
            gen_info(h, &name);
        }
    }
    *n += 1;
    shot(h, &format!("{n:02}-{slug}-generated.png"));
    dump(h, &format!("{slug}-generated"));
    Some(name)
}

#[test]
fn flow_walk() {
    let mut h = Harness::builder().with_size(SIZE).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::fresh());
    h.run_steps(4);
    let mut n = 0u32;

    // STEP 1: new document, import, Use this stock, material.
    cmd(&mut h, Cmd::New);
    settle(&mut h);
    n += 1;
    shot(&mut h, &format!("{n:02}-new-document.png"));
    let root = super::guide_projects::workspace_root().join("testdata/models");
    let part = ["Milling-test.step", "filleted_block.step"].iter().map(|f| root.join(f)).find(|p| p.is_file()).expect("a public STEP part");
    println!("WALK import {} (state shortcut: no file dialog in the harness)", part.display());
    h.state_mut().state.pending.push_back(CommandKind::ImportFile(part));
    settle(&mut h);
    n += 1;
    shot(&mut h, &format!("{n:02}-imported.png"));
    cmd(&mut h, Cmd::Stock);
    if !has(&h, crate::egui_app::stock_page::USE_STOCK) {
        println!("WALK NOTE no 'Use this stock' after the Stock ribbon button");
    }
    n += 1;
    shot(&mut h, &format!("{n:02}-stock-page.png"));
    click(&mut h, crate::egui_app::stock_page::USE_STOCK);
    settle(&mut h);
    dump(&h, "stock-page");
    // material through the combo
    let mut ok = false;
    let combo = h
        .query_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Workpiece material")
        .next()
        .map(|c| c.click())
        .is_some();
    if combo {
        h.run_steps(3);
        n += 1;
        shot(&mut h, &format!("{n:02}-material-open.png"));
        dump(&h, "material-open");
        ok = click_top(&mut h, "Mild steel");
        h.run_steps(3);
    } else {
        println!("WALK NOTE no 'Workpiece material' combo on screen");
    }
    if !ok {
        println!("WALK NOTE FALLBACK: material set by command");
        if let Some(m) = camcraft_app::tools::WorkMaterial::ALL.iter().find(|m| m.label().to_lowercase().contains("mild")) {
            h.state_mut().state.pending.push_back(CommandKind::SetStockMaterial(Some(*m)));
        }
    }
    settle(&mut h);
    println!("WALK material in force: {:?}", {
        let st = &h.state().state;
        camcraft_app::stock_material::of_setup(&st.world, camcraft_app::setup::active(&st.world).as_deref()).map(|m| m.label())
    });
    n += 1;
    shot(&mut h, &format!("{n:02}-stock-material.png"));

    // STEP 2: machine through the Machines window.
    let setup = active_setup(&h);
    actions::target(&mut h.state_mut().state, UiTarget::SetupNode(setup.clone(), SetupPage::Machine));
    h.run_steps(3);
    n += 1;
    shot(&mut h, &format!("{n:02}-machines-this-setup.png"));
    dump(&h, "machines-setup");
    h.state_mut().state.machines_pane.page = crate::egui_app::machines_window::Page::Library;
    h.run_steps(3);
    dump(&h, "machines-library");
    let fe = "Fehlmann Picomax 55 (iTNC 530)";
    let picked = click_top(&mut h, fe);
    n += 1;
    shot(&mut h, &format!("{n:02}-machines-library.png"));
    let used = picked && {
        let lbl = format!("Use for {setup}");
        click(&mut h, &lbl)
    };
    settle(&mut h);
    if !used {
        println!("WALK NOTE FALLBACK: machine assigned by command");
        h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Fehlmann Picomax 55 (iTNC 530)")));
        settle(&mut h);
    }
    n += 1;
    shot(&mut h, &format!("{n:02}-machine-assigned.png"));
    if !click(&mut h, "Close") {
        h.state_mut().state.machines_pane.window = None;
    }

    // tools: state shortcut (the tool window's Add per row is not driven here)
    use camcraft_app::tools::ToolKind;
    let picks = [
        catalog_pick(|t| t.kind == ToolKind::EndMill && t.corner_r == 0.0, 50.0),
        catalog_pick(|t| t.kind == ToolKind::EndMill && t.corner_r == 0.0, 10.0),
        catalog_pick(|t| t.kind == ToolKind::Drill, 25.0).map(|(n, mut t)| {
            // The part's only hole is O25 and the catalog has no O25 drill: a
            // 25 mm drill is made from the nearest catalog row (state shortcut).
            t.diameter = 25.0;
            (format!("{n}-as-25"), t)
        }),
    ];
    let mild = camcraft_app::tools::WorkMaterial::ALL.iter().copied().find(|m| m.label().to_lowercase().contains("mild"));
    for (name, tool) in picks.into_iter().flatten() {
        let unk = camcraft_app::cutting_rows::row_in(&tool, None).map(|r| (r.rpm, r.feed));
        let ms = camcraft_app::cutting_rows::row_in(&tool, mild).map(|r| (r.rpm, r.feed));
        println!("WALK TOOLROWS {name} d={} unknown/doc row (rpm,feed) {unk:?} mild-steel row {ms:?}", tool.diameter);
        h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name, tool });
    }
    settle(&mut h);

    // STEP 2b: the vise from the setup page's Workholding group.
    cmd(&mut h, Cmd::Setups);
    n += 1;
    shot(&mut h, &format!("{n:02}-setup-page.png"));
    dump(&h, "setup-page");
    if !has(&h, "Add built-in vise\u{2026}") {
        click_top(&mut h, "WORKHOLDING");
        n += 1;
        shot(&mut h, &format!("{n:02}-workholding-group.png"));
    }
    let mut vise = click_top(&mut h, "Add built-in vise\u{2026}");
    if !vise {
        println!("WALK NOTE no 'Add built-in vise...' on the setup page; opening the Fixtures page");
        actions::target(&mut h.state_mut().state, UiTarget::SetupNode(setup.clone(), SetupPage::Fixtures));
        h.run_steps(3);
        dump(&h, "fixtures-page");
        vise = click_top(&mut h, "Add built-in vise\u{2026}");
    }
    settle(&mut h);
    n += 1;
    shot(&mut h, &format!("{n:02}-vise-dialog.png"));
    dump(&h, "vise-dialog");
    // Owner test 9: the owner's 125 mm vise; turn the part when only that fits.
    let size = vise && click(&mut h, "125 mm");
    settle(&mut h);
    n += 1;
    shot(&mut h, &format!("{n:02}-vise-125.png"));
    let turn_offered = has(&h, "Turn the part 90\u{b0} and place");
    println!("WALK vise 125 mm clicked {size}, turn-and-place offered {turn_offered}");
    let placed = vise && if turn_offered { click(&mut h, "Turn the part 90\u{b0} and place") } else { click(&mut h, "Place") };
    settle(&mut h);
    println!("WALK vise dialog open {vise}, Place clicked {placed}, dialog still open: {}", h.state().state.fixture_lib.is_some());
    n += 1;
    shot(&mut h, &format!("{n:02}-vise-placed.png"));
    dump(&h, "vise-placed");
    // the vise row: turn the part if needed (judged from the shot), raise
    let set_dialog_state = h.state().state.fixture_lib.is_some();
    if set_dialog_state {
        println!("WALK NOTE the vise dialog is still open after Place");
    }
    println!("WALK row has Turn {} / Stock above {} / Raise {}", has(&h, "Turn the part 90\u{b0}"), has(&h, "Stock above the jaws"), has(&h, "Raise on parallels"));
    if !has(&h, "Raise on parallels") {
        actions::target(&mut h.state_mut().state, UiTarget::SetupNode(setup.clone(), SetupPage::Fixtures));
        h.run_steps(3);
        println!("WALK row (Fixtures page) has Raise {}", has(&h, "Raise on parallels"));
        dump(&h, "fixtures-page-2");
    }
    n += 1;
    shot(&mut h, &format!("{n:02}-vise-row.png"));
    let raised = click_top(&mut h, "Raise on parallels");
    settle(&mut h);
    println!("WALK raise clicked {raised}");
    n += 1;
    shot(&mut h, &format!("{n:02}-raised.png"));
    dump(&h, "after-raise");
    {
        let st = &h.state().state;
        let jaws = camcraft_app::vise_jaws::jaw_top_z(&st.world, None);
        let top = camcraft_app::model::stock_world_aabb_for(&st.world, None).map(|b| (b.min.z, b.max.z));
        println!("WALKFACT jaw top {jaws:?}, stock z range {top:?}");
    }

    // STEP 3: Face
    let face = make_op(&mut h, "Face", &mut n, "face");
    // STEP 4: Drill
    let drill = make_op(&mut h, "Drill", &mut n, "drill");
    // STEP 5: Pocket
    let pocket = make_op(&mut h, "2D Pocket", &mut n, "pocket");
    println!("WALK ops {face:?} {drill:?} {pocket:?}");
    // select the Face, then a later op, in the Browser (click the row, else target)
    for (who, slug) in [(&face, "view-face-selected"), (&pocket, "view-later-selected")] {
        if let Some(name) = who {
            if !click_top(&mut h, &format!("Browser: {name}")) && !click_top(&mut h, name) {
                actions::target(&mut h.state_mut().state, UiTarget::Operation(name.clone()));
            }
            h.run_steps(3);
            println!("WALKFACT {slug}: stock drawn down to plane {:?}", crate::stock_as_left::plane(&h.state().state));
            n += 1;
            shot(&mut h, &format!("{n:02}-{slug}.png"));
            click(&mut h, "Front view");
            n += 1;
            shot(&mut h, &format!("{n:02}-{slug}-front.png"));
            click(&mut h, "Isometric view");
        }
    }
    if let Some(name) = &drill {
        actions::target(&mut h.state_mut().state, UiTarget::Operation(name.clone()));
        h.run_steps(3);
        dump(&h, "drill-final");
        n += 1;
        shot(&mut h, &format!("{n:02}-drill-reselected.png"));
    }
    dump(&h, "browser-all");

    // STEP 6: Simulate (the playhead at the end of the run)
    cmd(&mut h, Cmd::Simulate);
    {
        let st = &mut h.state_mut().state;
        let total = crate::egui_app::shell::cached_script(st).total;
        if let Some(sim) = st.sim.as_mut() {
            sim.t = total * 0.5;
            sim.playing = false;
        }
        println!("WALK simulate: armed {}, total {total:.1} s", st.sim.is_some());
    }
    n += 1;
    shot(&mut h, &format!("{n:02}-simulate-half.png"));
    {
        let st = &mut h.state_mut().state;
        let total = crate::egui_app::shell::cached_script(st).total;
        if let Some(sim) = st.sim.as_mut() {
            sim.t = total;
        }
    }
    h.run_steps(4);
    n += 1;
    shot(&mut h, &format!("{n:02}-simulate-end.png"));
    dump(&h, "simulate");
    cmd(&mut h, Cmd::Simulate);

    // STEP 7: Post
    let setup = active_setup(&h);
    actions::target(&mut h.state_mut().state, UiTarget::SetupNode(setup, SetupPage::Post));
    h.run_steps(3);
    n += 1;
    shot(&mut h, &format!("{n:02}-post-window.png"));
    dump(&h, "post-window");
    let posted = click(&mut h, "Post\u{2026}");
    settle(&mut h);
    println!("WALK post dialog open {}", h.state().state.post_dialog.is_some());
    n += 1;
    shot(&mut h, &format!("{n:02}-post-dialog.png"));
    dump(&h, "post-dialog");
    if posted {
        let out = out_dir();
        if let Some(d) = h.state_mut().state.post_dialog.as_mut() {
            // typing the target folder/name: state shortcut (no native file dialog here)
            d.target_dir = out.display().to_string();
            d.file_name = "program.h".to_owned();
        }
        h.run_steps(3);
        let ok = click(&mut h, "Post\u{2026}");
        settle(&mut h);
        h.run_steps(5);
        println!("WALK dialog Post clicked {ok}; status: {}", status(&h));
        n += 1;
        shot(&mut h, &format!("{n:02}-after-post.png"));
        dump(&h, "after-post");
    }
    let prog = out_dir().join("program.h");
    println!("WALK program.h exists {} ({} bytes)", prog.is_file(), std::fs::metadata(&prog).map_or(0, |m| m.len()));
    h.state_mut().state.post_dialog = None;
    h.state_mut().state.post_window = None;
    h.run_steps(3);
}
