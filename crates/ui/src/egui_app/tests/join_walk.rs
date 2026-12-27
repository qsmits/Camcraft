//! THROWAWAY harness (never committed): the joiner's job walk. It reads
//! `walk.txt` in the workspace root, one act per line (`verb|args`), and does
//! each with real pointer and key events.
//! Provenance: our own capture rig (guide_images.rs pattern).

use std::path::PathBuf;

use egui::accesskit::Role;
use egui::{ColorImage, TextureOptions};
use egui_kittest::kittest::NodeT;
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use super::super::world;
use super::*;
use crate::state::UiTarget;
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

#[derive(Debug)]
struct Drop(PathBuf);
impl egui::DroppedFile for Drop {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

thread_local! {
    static PREFIX: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

type H = Harness<'static, ShellUi>;

/// Wait as a user does until the running work has landed.
fn settle(h: &mut H) {
    h.run_steps(3);
    // A large edge or wall pick runs on its own thread, at most two minutes here.
    let since = std::time::Instant::now();
    h.state_mut().state.settle();
    h.run_steps(15);
}

fn dump(h: &H, tag: &str) {
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        if a.is_hidden() || a.bounding_box().is_none() {
            continue;
        }
        let label = a.label().unwrap_or_default();
        let value = a.value().unwrap_or_default();
        if label.is_empty() && value.is_empty() {
            continue;
        }
        let r = n.rect();
        let off = if a.is_disabled() { " (disabled)" } else { "" };
        let on = a.toggled().map_or(String::new(), |t| format!(" {t:?}"));
        println!("WALKDUMP {tag} | {:?} | {label} | {value} | {:.0},{:.0} {:.0}x{:.0}{off}{on}", a.role(), r.left(), r.top(), r.width(), r.height());
    }
}

/// Texts that run into each other, or out of their pane, in the two cards and
/// in the top window.
fn overlaps(h: &H, tag: &str) {
    let windows: Vec<egui::Rect> = h.root().children_recursive().filter(|n| n.accesskit_node().role() == Role::Window && n.accesskit_node().bounding_box().is_some()).map(|n| n.rect()).collect();
    let mut panes: Vec<egui::Rect> = windows.last().copied().into_iter().collect();
    if windows.is_empty() {
        panes.extend([Tab::Browser, Tab::Properties].into_iter().filter_map(|t| h.state().dock.rect_of(&t)));
    }
    for pane in panes {
        let mut runs: Vec<(egui::Rect, String)> = Vec::new();
        for n in h.root().children_recursive() {
            let a = n.accesskit_node();
            if a.role() != Role::TextRun || a.is_hidden() || a.bounding_box().is_none() {
                continue;
            }
            let (r, t) = (n.rect(), a.value().unwrap_or_default());
            if !t.trim().is_empty() && pane.contains(r.center()) && !runs.iter().any(|(q, u)| *u == t && (q.min - r.min).length() < 1.0) {
                runs.push((r, t));
            }
        }
        for (i, (r, t)) in runs.iter().enumerate() {
            if r.right() > pane.right() + 1.0 || r.left() < pane.left() - 1.0 {
                println!("WALKCUT {tag} | {t:?} {r:?} leaves {pane:?}");
            }
            for (q, u) in &runs[i + 1..] {
                let x = r.intersect(*q);
                if x.width() > 2.0 && x.height() > 4.0 {
                    println!("WALKOVERLAP {tag} | {t:?} {r:?} | {u:?} {q:?}");
                }
            }
        }
    }
}

fn role_of(s: &str) -> Option<Role> {
    Some(match s {
        "b" => Role::Button,
        "field" => Role::SpinButton,
        "text" => Role::TextInput,
        "combo" => Role::ComboBox,
        "item" => Role::MenuItem,
        "check" => Role::CheckBox,
        "tab" => Role::Tab,
        "row" => Role::Row,
        "label" => Role::Label,
        _ => return None,
    })
}

/// The nodes of `what`: `label`, `role:label`, `~part of a label`, in reading order.
fn rects(h: &H, what: &str) -> Vec<egui::Rect> {
    let (role, rest) = what.split_once(':').and_then(|(r, l)| role_of(r).map(|r| (Some(r), l))).unwrap_or((None, what));
    let part = rest.strip_prefix('~');
    let mut out = Vec::new();
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        if a.is_hidden() || a.bounding_box().is_none() || role.is_some_and(|r| r != a.role()) {
            continue;
        }
        let l = a.label().unwrap_or_default();
        let v = a.value().unwrap_or_default();
        if part.map_or(l == rest || (l.is_empty() && v == rest), |p| l.contains(p) || v.contains(p)) {
            out.push(n.rect());
        }
    }
    out.sort_by(|a: &egui::Rect, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
    out
}

/// `what#n`: the nth of them; a negative n counts from the end.
fn at(h: &H, what: &str) -> Option<(egui::Rect, usize, usize)> {
    let (name, k) = what.rsplit_once('#').and_then(|(a, b)| b.parse::<i32>().ok().map(|b| (a, b))).unwrap_or((what, 0));
    let v = rects(h, name);
    let i = if k < 0 { v.len().checked_sub(k.unsigned_abs() as usize)? } else { k as usize };
    v.get(i).map(|r| (*r, i, v.len()))
}

/// The node, scrolled into view by the wheel over its card, as a hand does.
fn reach(h: &mut H, what: &str) -> Option<egui::Rect> {
    let screen = h.ctx.content_rect();
    for _ in 0..120 {
        let (r, i, n) = at(h, what)?;
        let mut room = screen;
        let window = h.root().children_recursive().find(|n| n.accesskit_node().role() == Role::Window && n.accesskit_node().bounding_box().is_some() && n.rect().height() < screen.height() + 40.0 && n.rect().contains(egui::pos2(r.center().x, r.center().y.min(n.rect().bottom() - 1.0)))).map(|n| n.rect());
        let windowed = window.is_some();
        if let Some(w) = window {
            room = egui::Rect::from_min_max(w.min, egui::pos2(w.right(), w.bottom() - 64.0));
        }
        for tab in [Tab::Browser, Tab::Properties].into_iter().filter(|_| !windowed) {
            if let Some(leaf) = h.state().dock.rect_of(&tab)
                && (leaf.left()..=leaf.right()).contains(&r.center().x)
                && h.state().state.machines_pane.window.is_none()
                && r.top() >= leaf.top() - 1.0
            {
                // The page's header and band stand above its scroll.
                room = egui::Rect::from_min_max(egui::pos2(leaf.left(), leaf.top() + if matches!(h.state().state.ui_target, UiTarget::Operation(_)) { 140.0 } else { 50.0 }), egui::pos2(leaf.right(), leaf.bottom() - if tab == Tab::Properties { 66.0 } else { 40.0 }));
            }
        }
        let c = r.center();
        if c.y - 4.0 >= room.top() && c.y + 4.0 <= room.bottom() - 2.0 && screen.contains(c) {
            // The page scrolls smoothly: a row that still moves is not there yet.
            h.run_steps(6);
            if at(h, what).is_none_or(|(now, _, _)| (now.center() - c).length() > 0.5) {
                continue;
            }
            if n > 1 {
                println!("WALK note {what:?}: {i} of {n}");
            }
            return Some(r);
        }
        let over = egui::pos2(c.x.clamp(4.0, screen.right() - 4.0), room.center().y);
        let dy = if c.y > room.center().y { -40.0 } else { 40.0 };
        point(h, over);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Trackpad,
        });
        h.run_steps(8);
        if at(h, what).is_some_and(|(b, _, _)| (b.top() - r.top()).abs() < 0.5) {
            if screen.contains(c) && at(h, what).is_some_and(|(b, _, _)| b.center().y < room.top() || b.center().y > room.bottom() - 6.0) {
                return Some(r); // in the header or the footer, which do not scroll
            }
            println!("WALK FAIL {what:?} is outside the page at {r:?} and does not scroll into view");
            return None;
        }
    }
    None
}

fn point(h: &mut H, p: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(p));
    h.run_steps(2);
}

fn button(h: &mut H, b: egui::PointerButton, p: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton { pos: p, button: b, pressed, modifiers: Modifiers::NONE });
    h.run_steps(1);
}

fn press(h: &mut H, p: egui::Pos2, b: egui::PointerButton, times: u32) {
    point(h, p);
    h.run_steps(12); // an earlier click at this place is no part of a double click
    for _ in 0..times {
        button(h, b, p, true);
        button(h, b, p, false);
    }
    h.run_steps(14);
}

fn world_px(h: &H, p: [f64; 3]) -> Option<egui::Pos2> {
    let st = &h.state().state;
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let mvp = st.cam.mvp(f64::from((x1 - x0) / (y1 - y0)));
    interact::project_uv(&mvp, p).map(|uv| egui::pos2(x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0)))
}

fn facts(_h: &H, _arg: &str) {}

fn numbers<T: std::str::FromStr>(s: &str) -> Vec<T> {
    s.split(',').filter_map(|s| s.trim().parse().ok()).collect()
}

fn run_line(h: &mut H, n: &mut u32, line: &str) {
    let started = std::time::Instant::now();
    let a: Vec<&str> = line.split('|').collect();
    let verb = a[0].trim();
    let arg = a.get(1).copied().unwrap_or_default();
    let root = super::guide_projects::workspace_root();
    let primary = egui::PointerButton::Primary;
    match verb {
        "shot" => {
            *n += 1;
            let name = PREFIX.with(|p| p.borrow().clone());
            shot(h, &format!("{name}-{n:03}-{arg}.png"));
            overlaps(h, arg);
        }
        "dump" => dump(h, arg),
        "facts" => facts(h, arg),
        "settle" => settle(h),
        "theme" => {
            // The kit's theme is one for the process: a fresh window can stand in the
            // light of the road before, so go through the other one first.
            h.state_mut().state.pending.push_back(CommandKind::SelectTheme(if arg == "dark" { camcraft_app::schema::ThemeRef::Named("light".into()) } else { camcraft_app::schema::ThemeRef::Dark }));
            h.run_steps(4);
            let to = if arg == "dark" { camcraft_app::schema::ThemeRef::Dark } else { camcraft_app::schema::ThemeRef::Named(arg.into()) };
            h.state_mut().state.pending.push_back(CommandKind::SelectTheme(to));
            h.run_steps(4);
        }
        "steps" => h.run_steps(arg.parse().unwrap_or(4)),
        // Time of a still window: n frames with no input.
        "frames" => {
            let mut ms = Vec::new();
            for _ in 0..arg.parse().unwrap_or(60) {
                let t = std::time::Instant::now();
                h.run_steps(1);
                ms.push(t.elapsed().as_secs_f64() * 1e3);
            }
            ms.sort_by(f64::total_cmp);
            println!("WALKFRAMES {} frames, middle {:.1} ms, longest {:.1} ms", ms.len(), ms.get(ms.len() / 2).unwrap_or(&0.0), ms.last().unwrap_or(&0.0));
        }
        "drop" => {
            point(h, egui::pos2(680.0, 400.0));
            h.input_mut().dropped_files.push(std::sync::Arc::new(Drop(root.join(arg))));
            settle(h);
        }
        "click" | "dbl" | "right" | "try" => {
            // `a or b`: the first that is on screen.
            let mut found = None;
            for w in arg.split(" or ") {
                found = reach(h, w);
                if found.is_some() {
                    break;
                }
            }
            let Some(r) = found else {
                println!("WALK {} {line:?}: NOT ON SCREEN", if verb == "try" { "note" } else { "FAIL" });
                return;
            };
            let b = if verb == "right" { egui::PointerButton::Secondary } else { primary };
            // A trackpad scroll past the end glides back when the pointer moves: aim again.
            point(h, r.center());
            h.run_steps(40);
            let r = at(h, arg.split(" or ").find(|w| at(h, w).is_some()).unwrap_or(arg)).map_or(r, |(now, _, _)| if (now.center().x - r.center().x).abs() < 1.0 && (now.center().y - r.center().y).abs() < 40.0 { now } else { r });
            press(h, r.center(), b, if verb == "dbl" { 2 } else { 1 });
        }
        "at" => {
            if let [x, y] = numbers::<f32>(arg)[..] {
                press(h, egui::pos2(x, y), primary, 1);
            }
        }
        "hover" => {
            if let Some(r) = reach(h, arg) {
                point(h, r.center());
                h.run_steps(40);
            }
        }
        // The left button held from a point of the part over a way on the screen: ldrag|x,y,z|dx,dy
        "ldrag" => {
            let to = a.get(2).map(|d| numbers::<f32>(d)).unwrap_or_default();
            if let ([x, y, z], [dx, dy]) = (&numbers::<f64>(arg)[..], &to[..])
                && let Some(p) = world_px(h, [*x, *y, *z])
            {
                let cam = |h: &H| { let c = &h.state().state.cam; format!("yaw {:.3} pitch {:.3} target {:?} dist {:.2}", c.yaw, c.pitch, c.target, c.dist) };
                let before = cam(h);
                point(h, p);
                h.run_steps(3);
                button(h, primary, p, true);
                h.run_steps(1);
                for i in 1..=8_u8 {
                    point(h, p + egui::vec2(*dx, *dy) * (f32::from(i) / 8.0));
                    h.run_steps(1);
                }
                button(h, primary, p + egui::vec2(*dx, *dy), false);
                h.run_steps(6);
                println!("WALK {} drag moved the view: {before} -> {}", if cam(h) == before { "FAIL" } else { "ok" }, cam(h));
            } else { println!("WALK FAIL {line:?}"); }
        }
        // What the view lights under the pointer, the picks of the open operation and the view tool.
        "lit" => {
            let st = &h.state().state;
            let picks = camcraft_app::model::find_by_name(&st.world, &st.op_ui.name).and_then(|e| camcraft_app::model::operation_of(&st.world, &e)).map(|o| format!("{:?}", o.src));
            println!("WALKLIT {arg} light {:?} tool {:?} pick {:?} source {}", st.hover.as_ref().map(|h| (h.entity.clone(), format!("{:?}", h.feature))), st.nav_tool, st.geo_pick, picks.unwrap_or_default().chars().take(260).collect::<String>());
        }
        // The pointer rests on a point of the part, no click.
        "over" => {
            let p = if let [x, y, z] = numbers::<f64>(arg)[..] { world_px(h, [x, y, z]) } else { None };
            if let Some(p) = p { point(h, p); h.run_steps(20); } else { println!("WALK FAIL {line:?}"); }
        }
        "pick" | "dpick" => {
            let p = if let [x, y, z] = numbers::<f64>(arg)[..] { world_px(h, [x, y, z]) } else { None };
            match p {
                Some(p) => {
                    println!("WALK pick at {p:?}");
                    press(h, p, primary, if verb == "dpick" { 2 } else { 1 });
                }
                None => println!("WALK FAIL {line:?}"),
            }
        }
        "type" => {
            // type|field|text : click the field, select all, type, Enter.
            let Some(r) = reach(h, arg) else {
                println!("WALK FAIL {line:?}: NOT ON SCREEN");
                return;
            };
            press(h, r.center(), primary, 1);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.run_steps(2);
            h.event(egui::Event::Text(a.get(2).copied().unwrap_or_default().to_owned()));
            h.run_steps(2);
            if a.get(3).is_none() {
                h.key_press(egui::Key::Enter);
            }
            h.run_steps(5);
        }
        "key" => {
            if let Some(k) = egui::Key::from_name(arg) {
                let m = if a.get(2) == Some(&"cmd") { egui::Modifiers::COMMAND } else { egui::Modifiers::NONE };
                h.key_press_modifiers(m, k);
                h.run_steps(5);
            }
        }
        // unless|X|Y: when X is not on screen, click Y (a folded group).
        "unless" => {
            if at(h, arg).is_none()
                && let Some(r) = a.get(2).and_then(|y| reach(h, y))
            {
                press(h, r.center(), primary, 1);
            }
        }
        "expect" => println!("WALK {} expect {arg:?}", if arg.split(" or ").any(|w| at(h, w).is_some()) { "ok" } else { "FAIL" }),
        "absent" => println!("WALK {} absent {arg:?}", if at(h, arg).is_none() { "ok" } else { "FAIL" }),
        "status" => println!("WALK {} status has {arg:?}: {}", if status(h).contains(arg) { "ok" } else { "FAIL" }, status(h)),
        "opendialog" => crate::file_dialog::ANSWER.with(|c| *c.borrow_mut() = Some(root.join(arg))),
        "modeldialog" => crate::file_dialog::ANSWER.with(|c| *c.borrow_mut() = Some(root.join("walk-out").join(arg))),
        "savedialog" => crate::file_dialog::ANSWER.with(|c| *c.borrow_mut() = Some(root.join("walk-out").join(arg))),
        // A file in the walk's own home before the next `new`: file|XDG_DATA_HOME/camcraft/...|text
        "file" => {
            let text = a.get(2).copied().unwrap_or_default();
            if let Some((key, name)) = arg.split_once('/')
                && let Some(d) = std::env::var_os(key)
            {
                let f = PathBuf::from(d).join(name);
                if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
                println!("WALK file {} {:?}", f.display(), std::fs::write(&f, text));
            } else { println!("WALK FAIL {line:?}"); }
        }
        "cat" => {
            let (key, rest) = arg.split_once('/').unwrap_or((arg, ""));
            let d = PathBuf::from(std::env::var_os(key).unwrap_or_default()).join(rest);
            for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                println!("WALKFILE {} {}", f.file_name().to_string_lossy(), std::fs::read_to_string(f.path()).unwrap_or_default().chars().take(700).collect::<String>().replace('\n', " "));
            }
        }
        "mytools" => {
            let dir = std::env::current_dir().unwrap_or_default().join(out_dir()).join(format!("tools-{arg}"));
            let _ = std::fs::create_dir_all(&dir);
            if arg == "broken" {
                let _ = std::fs::write(camcraft_app::my_tools::library_path(&dir), "{ not a library");
            }
            h.state_mut().state.tool_list.mine.dir = Some(Some(dir));
            h.state_mut().state.reload_my_tools();
        }
        "new" => {
            *h = fresh(numbers::<f32>(arg).try_into().map_or(SIZE, |[x, y]: [f32; 2]| Vec2::new(x, y)));
        }
        _ => println!("WALK FAIL unknown verb {line:?}"),
    }
    let took = started.elapsed().as_secs_f32();
    if took > std::env::var("WALK_SLOW").ok().and_then(|v| v.parse().ok()).unwrap_or(8.0) {
        println!("WALK SLOW {took:.1} s {line}");
    }
    println!("WALK did {line} -> {}", status(h));
}

fn fresh(size: Vec2) -> H {
    let _ = out_dir();
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_step_dt(1.0 / 30.0).build_ui_state(frame, ShellUi::blank());
    h.state_mut().state.start_with_setup();
    h.state_mut().state.setup_groups.all_more = false; // as a user finds the page
    h.run_steps(4);
    h
}

/// Each road starts without an item of the user's or of another road. The home
/// is the walk's own (`walk.sh`); anywhere else the walk stops.
fn own_home() {
    for key in ["XDG_DATA_HOME", "XDG_CONFIG_HOME"] {
        let d = PathBuf::from(std::env::var_os(key).unwrap_or_default());
        assert!(d.components().any(|c| c.as_os_str() == "walk-home"), "WALK STOP: {key} is {d:?}, not the walk's own folder");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the walk's own folder");
        let left = std::fs::read_dir(&d).map_or(1, Iterator::count);
        assert_eq!(left, 0, "WALK STOP: {d:?} holds something before the road made it");
    }
}

/// What the road wrote (posted programs, projects), under the road's own name: two
/// roads can post the same file name. A program that goes beside its project is in `walks`.
fn keep_written(road: &str, walks: &std::path::Path, since: std::time::SystemTime) {
    let out = out_dir();
    // A post that writes a job writes a folder (Agie): its files belong to the road too.
    let jobs = std::fs::read_dir(&out).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| d.is_dir());
    for dir in [out.clone(), walks.to_owned()].into_iter().chain(jobs) {
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let new = f.metadata().ok().filter(std::fs::Metadata::is_file).and_then(|m| m.modified().ok()).is_some_and(|t| t >= since);
            if !new || name.ends_with(".png") || name.starts_with("posted__") {
                continue;
            }
            println!("WALK kept {road} {name} {:?}", std::fs::copy(f.path(), out.join(format!("posted__{road}__{name}"))).map_err(|e| e.to_string()));
        }
    }
}

/// Each file of `walks/` is one walk in its own window; a panic ends only it.
#[test]
fn join_walk() {
    let dir = super::guide_projects::workspace_root().join("walks");
    let mut files: Vec<_> = std::fs::read_dir(&dir).expect("walks").flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "txt"));
    files.sort();
    for f in files {
        let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        println!("\nWALK ===== {name}");
        own_home();
        PREFIX.with(|p| *p.borrow_mut() = name.clone());
        let script = std::fs::read_to_string(&f).unwrap_or_default();
        let since = std::time::SystemTime::now() - std::time::Duration::from_millis(20);
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut h = fresh(SIZE);
            let mut n = 0;
            for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
                run_line(&mut h, &mut n, line);
            }
        }));
        if done.is_err() {
            println!("WALK FAIL ===== {name} panicked");
        }
        keep_written(&name, &dir, since);
    }
}
