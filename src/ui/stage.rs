//! The screen that is made: choosing, moving and sizing its things.

use super::app::{Act, App};
use super::face::{self, Look};
use super::theme;
use crate::model::*;
use eframe::egui::{self, CursorIcon, Id, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

const HANDLES: [(i8, i8); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

fn handle(r: Rect, (x, y): (i8, i8)) -> Pos2 {
    r.center() + vec2(r.width() / 2.0 * x as f32, r.height() / 2.0 * y as f32)
}

/// The handles that a thing of this size has room for.
fn handles(r: Rect, touch: bool) -> impl Iterator<Item = (i8, i8)> {
    let need = if touch { 44.0 } else { 28.0 };
    HANDLES.into_iter().filter(move |(x, y)| (*x != 0 || r.width() >= need) && (*y != 0 || r.height() >= need))
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let pal = theme::get(ui.ctx());
    let all = ui.max_rect();
    ui.painter().rect_filled(all, 0.0, pal.bg);
    let room = all.shrink(if app.narrow { 14.0 } else { 26.0 });
    let (stage, k) = face::fit(room, app.doc.w, app.doc.h, 1.6);
    app.stage = (stage, k);
    if let Some(m) = &mut app.run {
        super::play::show(m, &mut app.pics, ui, room, 1.6);
        app.after_play();
        return;
    }
    let touch = hexa_ui::touched(ui.ctx());
    let resp = ui.interact(all, Id::unique("stage"), Sense::click_and_drag());
    resp.ctx.accesskit_node_builder(resp.id, |a| a.set_label("Screen"));

    let look = Look::new(app.doc.dark, app.doc.accent);
    let s = &app.doc.screens[app.screen];
    ui.painter().rect_filled(stage, 0.0, s.color.map_or(look.bg, face::rgb));
    ui.painter().rect_stroke(stage, 0.0, Stroke::new(1.0, pal.line), StrokeKind::Outside);
    ui.scope_builder(egui::UiBuilder::new().max_rect(stage), |ui| {
        ui.set_clip_rect(stage.intersect(ui.clip_rect()));
        for i in &s.items {
            if !i.visible {
                ui.set_opacity(0.35);
            }
            face::still(ui, i, face::place(stage, i, k), k, &look, &mut app.pics, &app.doc.pictures);
            ui.set_opacity(1.0);
        }
    });
    if s.items.is_empty() {
        let c = if s.color.is_some_and(|c| c.iter().map(|c| *c as u32).sum::<u32>() < 380) || (s.color.is_none() && app.doc.dark) { egui::Color32::from_gray(150) } else { egui::Color32::from_gray(110) };
        face::note(ui, stage.center(), if app.narrow { "Tap a thing below to add it" } else { "Click a thing above, or drag it here" }, c);
    }

    // What the pointer does.
    let spot = |p: Pos2| ((p - stage.min) / k).to_pos2();
    let hit = |app: &App, p: Pos2| {
        let slack = if touch { 6.0 } else { 0.0 };
        app.doc.screens[app.screen].items.iter().rev().find(|i| face::place(stage, i, k).expand(slack).contains(p)).map(|i| i.id)
    };
    let one = if let [one] = app.chosen[..] { app.doc.item(one).cloned() } else { None };
    let grip = |p: Pos2| {
        let r = face::place(stage, one.as_ref()?, k);
        let near: f32 = if touch { 18.0 } else { 7.0 };
        // Small things keep their middle for moving.
        let own = r.shrink(near.min(r.width().min(r.height()) * 0.25)).contains(p);
        handles(r, touch).filter(|_| !own).map(|h| (h, handle(r, h).distance(p))).filter(|h| h.1 <= near).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
    };
    let more = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    if let Some(p) = resp.hover_pos()
        && app.act.is_none()
    {
        let c = match grip(p) {
            Some((x, y)) if x == y => CursorIcon::ResizeNwSe,
            Some((x, y)) if x == -y => CursorIcon::ResizeNeSw,
            Some((_, 0)) => CursorIcon::ResizeHorizontal,
            Some(_) => CursorIcon::ResizeVertical,
            None if hit(app, p).is_some() => CursorIcon::Move,
            None => CursorIcon::Default,
        };
        ui.set_cursor_icon(c);
    }
    let from = ui.input(|i| i.pointer.press_origin());
    if resp.drag_started_by(PointerButton::Primary)
        && let Some(p) = from
    {
        app.take_name();
        if let (Some((x, y)), Some(i)) = (grip(p), &one) {
            app.act = Some(Act::Size(x, y, [i.x, i.y, i.w, i.h]));
        } else if let Some(id) = hit(app, p) {
            if !app.chosen.contains(&id) {
                app.choose(id, more);
            }
            let old = app.doc.screens[app.screen].items.iter().filter(|i| app.chosen.contains(&i.id)).map(|i| (i.id, i.x, i.y)).collect();
            app.act = Some(Act::Move(p, old));
        } else {
            if !more {
                app.chosen.clear();
            }
            app.act = Some(Act::Lasso(p));
        }
    }
    app.guides.clear();
    let free = ui.input(|i| i.modifiers.alt) || !app.settings.snap;
    if let (Some(act), Some(p)) = (app.act.clone(), resp.interact_pointer_pos()) {
        match act {
            Act::Move(from, old) => {
                let by = (p - from) / k;
                shift(app, &old, by.x as f64, by.y as f64, if free { 0.0 } else { 6.0 / k as f64 });
            }
            Act::Size(x, y, old) => size(app, (x, y), old, spot(p), if free { 0.0 } else { 6.0 / k as f64 }),
            Act::Lasso(from) => {
                let r = Rect::from_two_pos(from, p);
                ui.painter().rect(r, 0.0, pal.accent.gamma_multiply(0.12), Stroke::new(1.0, pal.accent), StrokeKind::Inside);
                if resp.drag_stopped() {
                    let inside: Vec<u64> = app.doc.screens[app.screen].items.iter().filter(|i| r.contains_rect(face::place(stage, i, k)) || (i.kind != Kind::Box && r.intersects(face::place(stage, i, k)))).map(|i| i.id).collect();
                    for id in inside {
                        if !app.chosen.contains(&id) {
                            app.chosen.push(id);
                        }
                    }
                }
            }
        }
    }
    if app.act.is_some() && !resp.dragged() {
        app.act = None;
    }
    if resp.clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        app.take_name();
        match hit(app, p) {
            Some(id) => app.choose(id, more),
            None => {
                app.chosen.clear();
                app.event = Event::Screen(app.doc.screens[app.screen].id, 0);
            }
        }
    }
    if (resp.double_clicked() || resp.triple_clicked())
        && let [one] = app.chosen[..]
    {
        app.show_code(Event::Item(one, 0));
    }
    if resp.secondary_clicked()
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(id) = hit(app, p)
        && !app.chosen.contains(&id)
    {
        app.choose(id, false);
    }
    if !app.chosen.is_empty() || !resp.secondary_clicked() {
        resp.context_menu(|ui| super::panels::thing_menu(app, ui));
    }

    // Frames around what is chosen, and lines to what it lines up with.
    let p = ui.painter();
    for i in app.doc.screens[app.screen].items.iter().filter(|i| app.chosen.contains(&i.id)) {
        let r = face::place(stage, i, k);
        p.rect_stroke(r.expand(1.0), 0.0, Stroke::new(1.5, pal.accent), StrokeKind::Outside);
        p.rect_stroke(r.expand(1.0), 0.0, Stroke::new(0.5, egui::Color32::from_black_alpha(120)), StrokeKind::Inside);
        if app.chosen.len() == 1 {
            for h in handles(r, touch) {
                let b = Rect::from_center_size(handle(r, h), if touch { vec2(11.0, 11.0) } else { vec2(8.0, 8.0) });
                p.rect(b, 2.0, egui::Color32::WHITE, Stroke::new(1.5, pal.accent), StrokeKind::Inside);
            }
        }
    }
    for (upright, v) in &app.guides {
        let v = *v as f32 * k;
        let l = if *upright { [pos2(stage.left() + v, stage.top()), pos2(stage.left() + v, stage.bottom())] } else { [pos2(stage.left(), stage.top() + v), pos2(stage.right(), stage.top() + v)] };
        p.line_segment(l, Stroke::new(1.0, egui::Color32::from_rgb(0xEC, 0x48, 0x99)));
    }
}

/// Edges and middles of the screen and of the other things.
fn lines(app: &App) -> (Vec<f64>, Vec<f64>) {
    let (w, h) = (app.doc.w, app.doc.h);
    // 24 is a good distance from the edge.
    let (mut xs, mut ys) = (vec![0.0, 24.0, w / 2.0, w - 24.0, w], vec![0.0, 24.0, h / 2.0, h - 24.0, h]);
    for i in app.doc.screens[app.screen].items.iter().filter(|i| i.visible && !app.chosen.contains(&i.id)) {
        xs.extend([i.x, i.x + i.w / 2.0, i.x + i.w]);
        ys.extend([i.y, i.y + i.h / 2.0, i.y + i.h]);
    }
    (xs, ys)
}
/// The smallest step that brings one of the marks to a line.
fn snap(marks: &[f64], lines: &[f64], near: f64) -> Option<(f64, f64)> {
    lines.iter().flat_map(|l| marks.iter().map(move |m| (l - m, *l))).filter(|s| s.0.abs() <= near).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}
fn shift(app: &mut App, old: &[(u64, f64, f64)], dx: f64, dy: f64, near: f64) {
    let items = &app.doc.screens[app.screen].items;
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (id, x, y) in old {
        if let Some(i) = items.iter().find(|i| i.id == *id) {
            b = [b[0].min(*x), b[1].min(*y), b[2].max(x + i.w), b[3].max(y + i.h)];
        }
    }
    let (xs, ys) = lines(app);
    let sx = snap(&[b[0] + dx, (b[0] + b[2]) / 2.0 + dx, b[2] + dx], &xs, near);
    let sy = snap(&[b[1] + dy, (b[1] + b[3]) / 2.0 + dy, b[3] + dy], &ys, near);
    if near > 0.0 {
        app.guides.extend(sx.map(|s| (true, s.1)));
        app.guides.extend(sy.map(|s| (false, s.1)));
    }
    let put = |v: f64, d: f64, s: Option<(f64, f64)>| match s {
        Some((by, _)) => v + d + by,
        None => (v + d).round(),
    };
    for (id, x, y) in old {
        if let Some(i) = app.doc.item_mut(*id) {
            (i.x, i.y) = (put(*x, dx, sx).clamp(-1e5, 1e5), put(*y, dy, sy).clamp(-1e5, 1e5));
        }
    }
}
fn size(app: &mut App, (hx, hy): (i8, i8), [x, y, w, h]: [f64; 4], p: Pos2, near: f64) {
    let (xs, ys) = lines(app);
    let mut side = |way: i8, a: f64, len: f64, at: f64, lines: &[f64], upright: bool| {
        if way == 0 {
            return (a, len);
        }
        let mut at = at;
        match snap(&[at], lines, near) {
            Some((_, l)) => {
                at = l;
                app.guides.push((upright, l));
            }
            None => at = at.round(),
        }
        let at = if way < 0 { at.min(a + len - 4.0) } else { at.max(a + 4.0) };
        if way < 0 { (at, a + len - at) } else { (a, at - a) }
    };
    let (nx, nw) = side(hx, x, w, p.x as f64, &xs, true);
    let (ny, nh) = side(hy, y, h, p.y as f64, &ys, false);
    if let [one] = app.chosen[..]
        && let Some(i) = app.doc.item_mut(one)
    {
        (i.x, i.y, i.w, i.h) = (nx, ny, nw.min(1e4), nh.min(1e4));
    }
}
