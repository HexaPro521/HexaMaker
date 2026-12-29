//! Draws the things of an app: still ones for the editor, and living ones while it runs.
//! `page.html` gives them the same look in the browser.

use crate::model::{Item, Kind, Picture, Rgb};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui, WidgetInfo, pos2, text::LayoutJob, vec2};
use std::collections::{BTreeMap, HashMap};

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
/// Letters that can be read on a colour.
fn on(c: Color32) -> Color32 {
    if c.r() as f32 * 0.299 + c.g() as f32 * 0.587 + c.b() as f32 * 0.114 > 150.0 { Color32::from_rgb(0x1B, 0x1B, 0x1D) } else { Color32::WHITE }
}

/// Colours of the app that is made, not of HexaMaker.
#[derive(Clone, Copy)]
pub struct Look {
    pub bg: Color32,
    pub text: Color32,
    pub field: Color32,
    pub line: Color32,
    pub accent: Color32,
}
impl Look {
    pub fn new(dark: bool, accent: Rgb) -> Look {
        let c = Color32::from_rgb;
        if dark {
            Look { bg: c(0x1E, 0x1E, 0x20), text: c(0xED, 0xED, 0xF0), field: c(0x2C, 0x2C, 0x30), line: c(0x4A, 0x4A, 0x51), accent: rgb(accent) }
        } else {
            Look { bg: Color32::WHITE, text: c(0x1B, 0x1B, 0x1D), field: c(0xF4, 0xF4, 0xF6), line: c(0xC9, 0xC9, 0xD0), accent: rgb(accent) }
        }
    }
    fn fill(&self, i: &Item) -> Color32 {
        i.fill.map_or(
            match i.kind {
                Kind::Button | Kind::Box => self.accent,
                Kind::Field | Kind::Area | Kind::Choice | Kind::List => self.field,
                _ => Color32::TRANSPARENT,
            },
            rgb,
        )
    }
    fn letters(&self, i: &Item) -> Color32 {
        i.color.map_or(if i.fill.is_some() || i.kind == Kind::Button { on(self.fill(i)) } else { self.text }, rgb)
    }
}

/// Pictures of the project on the graphics card.
#[derive(Default)]
pub struct Pictures(HashMap<u64, (Picture, Option<TextureHandle>)>);
impl Pictures {
    fn get(&mut self, ctx: &egui::Context, all: &BTreeMap<u64, Picture>, id: u64) -> Option<TextureHandle> {
        let p = all.get(&id)?;
        if self.0.get(&id).is_none_or(|x| x.0 != *p) {
            let t = image::load_from_memory(&p.bytes()).ok().map(|i| {
                let i = i.into_rgba8();
                let c = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
                ctx.load_texture(format!("picture {id}"), c, egui::TextureOptions::LINEAR)
            });
            self.0.insert(id, (p.clone(), t));
        }
        self.0[&id].1.clone()
    }
}

fn font(i: &Item, k: f32) -> FontId {
    FontId::new(i.size as f32 * k, if i.bold { FontFamily::Name(hexa_ui::BOLD.into()) } else { FontFamily::Proportional })
}
fn aligned(i: &Item) -> Align {
    [Align::Min, Align::Center, Align::Max][i.align.min(2) as usize]
}
/// Letters inside a rectangle, broken into lines, in its vertical middle.
fn words(p: &Painter, r: Rect, t: &str, font: FontId, c: Color32, align: Align) {
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let mut job = LayoutJob::simple(t.into(), font, c, r.width());
    job.halign = align;
    let g = p.layout_job(job);
    let x = match align {
        Align::Min => r.left(),
        Align::Center => r.center().x,
        Align::Max => r.right(),
    };
    let y = (r.center().y - g.size().y / 2.0).max(r.top());
    p.with_clip_rect(r.intersect(p.clip_rect())).galley(pos2(x, y), g, c);
}
fn corner(i: &Item, r: Rect, k: f32) -> CornerRadius {
    CornerRadius::same((i.round as f32 * k).min(r.width().min(r.height()) / 2.0).clamp(0.0, 255.0) as u8)
}

/// Draws everything except what is typed into fields and the lines of a list.
fn base(ui: &Ui, p: &Painter, i: &Item, r: Rect, k: f32, l: &Look, pics: (&mut Pictures, &BTreeMap<u64, Picture>), light: f32) {
    let mut fill = l.fill(i);
    if light != 1.0 {
        let f = |c: u8| (c as f32 * light).min(255.0) as u8;
        fill = Color32::from_rgba_premultiplied(f(fill.r()), f(fill.g()), f(fill.b()), fill.a());
    }
    let c = corner(i, r, k);
    if fill.a() > 0 {
        p.rect_filled(r, c, fill);
    }
    let letters = l.letters(i);
    match i.kind {
        Kind::Text => words(p, r, &i.text, font(i, k), letters, aligned(i)),
        Kind::Button => words(p, r.shrink2(vec2(8.0 * k, 0.0)), &i.text, font(i, k), letters, aligned(i)),
        Kind::Field | Kind::Area | Kind::Choice | Kind::List => {
            p.rect_stroke(r, c, Stroke::new(k.max(0.7), l.line), StrokeKind::Inside);
            if i.kind == Kind::Choice {
                let t = i.chosen.checked_sub(1).and_then(|c| i.items.get(c)).map_or("", |t| t);
                words(p, Rect::from_min_max(r.min + vec2(10.0 * k, 0.0), r.max - vec2(30.0 * k, 0.0)), t, font(i, k), letters, aligned(i));
                let m = pos2(r.right() - 16.0 * k, r.center().y);
                p.line(vec![m + vec2(-5.0, -2.5) * k, m + vec2(0.0, 2.5) * k, m + vec2(5.0, -2.5) * k], Stroke::new(1.6 * k, letters));
            }
        }
        Kind::Check => {
            let s = i.size as f32 * 1.25 * k;
            let b = Rect::from_center_size(pos2(r.left() + s / 2.0, r.center().y), vec2(s, s));
            let q = p.with_clip_rect(r.intersect(p.clip_rect()));
            if i.on {
                q.rect_filled(b, 3.0 * k, l.accent);
                let at = |x: f32, y: f32| b.min + vec2(x, y) * s;
                q.line(vec![at(0.24, 0.52), at(0.43, 0.71), at(0.77, 0.3)], Stroke::new(s * 0.11, on(l.accent)));
            } else {
                q.rect(b, 3.0 * k, l.field, Stroke::new(k.max(1.0), l.line), StrokeKind::Inside);
            }
            words(p, Rect::from_min_max(pos2(b.right() + 8.0 * k, r.top()), r.max), &i.text, font(i, k), letters, aligned(i));
        }
        Kind::Slider => {
            let (a, b) = (r.left() + 8.0 * k, r.right() - 8.0 * k);
            let x = a + (b - a) * share(i);
            let y = r.center().y;
            let line = |a: f32, b: f32, c| {
                p.rect_filled(Rect::from_min_max(pos2(a, y - 2.5 * k), pos2(b.max(a), y + 2.5 * k)), 2.5 * k, c);
            };
            line(a, b, l.line);
            line(a, x, l.accent);
            p.circle_filled(pos2(x, y), 8.0 * k, l.accent);
        }
        Kind::Picture => {
            let t = i.picture.and_then(|n| pics.0.get(ui.ctx(), pics.1, n));
            if let Some(t) = t {
                let s = t.resolution_vec2();
                let f = (r.width() / s.x).min(r.height() / s.y);
                let r = Rect::from_center_size(r.center(), s * f);
                egui::Image::new(&t).corner_radius(corner(i, r, k)).paint_at_in(p, r);
            }
        }
        Kind::Box => {}
    }
}
trait PaintIn {
    fn paint_at_in(&self, p: &Painter, r: Rect);
}
impl PaintIn for egui::Image<'_> {
    fn paint_at_in(&self, p: &Painter, r: Rect) {
        if let egui::ImageSource::Texture(t) = self.source(p.ctx()) {
            p.add(egui::epaint::RectShape::filled(r, self.image_options().corner_radius, Color32::WHITE).with_texture(t.id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
    }
}
/// How far a slider is, from 0 to 1.
fn share(i: &Item) -> f32 {
    if i.max > i.min { ((i.value - i.min) / (i.max - i.min)) as f32 } else { 0.0 }
}
fn rows(i: &Item, k: f32) -> f32 {
    (i.size as f32 * 1.3 + 10.0) * k
}
fn row(p: &Painter, i: &Item, n: usize, r: Rect, k: f32, l: &Look) {
    let chosen = n + 1 == i.chosen;
    if chosen {
        p.rect_filled(r, 6.0 * k, l.accent);
    }
    words(p, r.shrink2(vec2(8.0 * k, 0.0)), &i.items[n], font(i, k), if chosen { on(l.accent) } else { l.letters(i) }, aligned(i));
}

/// A thing in the editor: nothing happens when it is clicked.
pub fn still(ui: &Ui, i: &Item, r: Rect, k: f32, l: &Look, pics: &mut Pictures, all: &BTreeMap<u64, Picture>) {
    let p = ui.painter();
    base(ui, p, i, r, k, l, (pics, all), 1.0);
    match i.kind {
        Kind::Field | Kind::Area => {
            let (t, c) = if i.text.is_empty() { (&i.hint, l.letters(i).gamma_multiply(0.55)) } else { (&i.text, l.letters(i)) };
            let inside = r.shrink2(vec2(10.0, if i.kind == Kind::Area { 8.0 } else { 0.0 }) * k);
            if i.kind == Kind::Area {
                let mut job = LayoutJob::simple(t.clone(), font(i, k), c, inside.width().max(1.0));
                job.halign = Align::Min;
                let g = p.layout_job(job);
                p.with_clip_rect(inside.intersect(p.clip_rect())).galley(inside.min, g, c);
            } else {
                words(p, inside, t, font(i, k), c, aligned(i));
            }
        }
        Kind::List => {
            let inside = r.shrink(4.0 * k);
            let p = p.with_clip_rect(inside.intersect(p.clip_rect()));
            let h = rows(i, k);
            for n in (0..i.items.len()).take((inside.height() / h).ceil().max(0.0) as usize) {
                row(&p, i, n, Rect::from_min_size(inside.min + vec2(0.0, h * n as f32), vec2(inside.width(), h)), k, l);
            }
        }
        Kind::Picture if i.picture.is_none() => {
            p.rect(r, 4.0, l.field, Stroke::new(1.0, l.line), StrokeKind::Inside);
            super::theme::sign(p, Rect::from_center_size(r.center(), vec2(28.0, 28.0)), "Picture", l.line);
        }
        _ => {}
    }
}

/// A thing in the running app. Gives which of its codes have to run, and whether it is held.
pub fn live(ui: &mut Ui, i: &mut Item, r: Rect, k: f32, l: &Look, pics: &mut Pictures, all: &BTreeMap<u64, Picture>, acts: bool) -> (Vec<usize>, bool) {
    let id = Id::unique(("thing", i.id));
    let mut out = vec![];
    let tell = |resp: &Response, role: Role, name: &str| {
        let name = name.to_string();
        resp.widget_info(move || WidgetInfo::labeled(role, true, name.clone()));
    };
    let ring = |ui: &Ui, resp: &Response| {
        if resp.has_focus() {
            ui.painter().rect_stroke(r.expand(3.0 * k), corner(i, r, k), Stroke::new(2.0, l.accent), StrokeKind::Inside);
        }
    };
    match i.kind {
        Kind::Text | Kind::Button | Kind::Picture | Kind::Box => {
            let click = i.kind == Kind::Button || acts;
            let resp = ui.interact(r, id, if click { Sense::click_and_drag() } else { Sense::hover() });
            let held = resp.is_pointer_button_down_on();
            base(ui, ui.painter(), i, r, k, l, (pics, all), if i.kind != Kind::Button { 1.0 } else if held { 0.88 } else if resp.hovered() { 1.08 } else { 1.0 });
            if click {
                tell(&resp, Role::Button, if i.text.is_empty() { &i.name } else { &i.text });
                ring(ui, &resp);
                // A finger that moves a little still presses.
                let pressed = resp.clicked() || (resp.drag_stopped() && resp.interact_pointer_pos().is_some_and(|p| r.contains(p)));
                if pressed {
                    out.push(0);
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            } else {
                tell(&resp, Role::Label, if i.text.is_empty() { &i.name } else { &i.text });
            }
            return (out, held);
        }
        Kind::Field | Kind::Area => {
            base(ui, ui.painter(), i, r, k, l, (pics, all), 1.0);
            let c = l.letters(i);
            let (f, hint, align) = (font(i, k), egui::RichText::new(i.hint.clone()).color(c.gamma_multiply(0.55)), aligned(i));
            let label = if i.hint.is_empty() { i.name.clone() } else { i.hint.clone() };
            let area = i.kind == Kind::Area;
            let margin = vec2(10.0, if area { 8.0 } else { 0.0 }) * k;
            let mut enter = false;
            let resp = ui
                .scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(margin)).scope_id(id.with("in")), |ui| {
                    ui.set_clip_rect(r.shrink(1.0).intersect(ui.clip_rect()));
                    let edit = if area { TextEdit::multiline(&mut i.text) } else { TextEdit::singleline(&mut i.text) };
                    let edit = edit.id(id).font(f).text_color(c).hint_text(hint).frame(egui::Frame::NONE).align(egui::Align2([align, if area { Align::Min } else { Align::Center }])).desired_width(f32::INFINITY).char_limit(100_000);
                    if area {
                        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| ui.add(edit.min_size(vec2(ui.available_width(), ui.available_height())))).inner
                    } else {
                        ui.add_sized(ui.available_size(), edit)
                    }
                })
                .inner;
            resp.ctx.accesskit_node_builder(resp.id, |a| a.set_label(label));
            if !area && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                enter = true;
                resp.request_focus();
            }
            if resp.has_focus() {
                ui.painter().rect_stroke(r, corner(i, r, k), Stroke::new(2.0 * k.max(0.7), l.accent), StrokeKind::Inside);
            }
            if resp.changed() {
                out.push(0);
            }
            if enter {
                out.push(1);
            }
        }
        Kind::Check => {
            let resp = ui.interact(r, id, Sense::click());
            base(ui, ui.painter(), i, r, k, l, (pics, all), 1.0);
            let (on, name) = (i.on, i.text.clone());
            resp.widget_info(move || WidgetInfo::selected(Role::CheckBox, true, on, name.clone()));
            ring(ui, &resp);
            if resp.clicked() {
                i.on = !i.on;
                out.push(0);
            }
        }
        Kind::Slider => {
            let resp = ui.interact(r, id, Sense::click_and_drag());
            tell(&resp, Role::Slider, &i.name);
            ring(ui, &resp);
            let old = i.value;
            let mut v = old;
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked()) {
                v = i.min + (i.max - i.min) * ((p.x - r.left() - 8.0 * k) / (r.width() - 16.0 * k).max(1.0)).clamp(0.0, 1.0) as f64;
            }
            if resp.has_focus() {
                let by = ui.input(|i| i.key_pressed(egui::Key::ArrowRight) as i32 - i.key_pressed(egui::Key::ArrowLeft) as i32);
                v += by as f64 * if i.step > 0.0 { i.step } else { (i.max - i.min) / 100.0 };
            }
            if v != old {
                if i.step > 0.0 {
                    v = i.min + ((v - i.min) / i.step).round() * i.step;
                }
                // Without the long tails of 0.1 + 0.2.
                i.value = ((v * 1e9).round() / 1e9).clamp(i.min, i.max);
                if i.value != old {
                    out.push(0);
                }
            }
            base(ui, ui.painter(), i, r, k, l, (pics, all), 1.0);
        }
        Kind::Choice => {
            let resp = ui.interact(r, id, Sense::click());
            tell(&resp, Role::ComboBox, &i.name);
            base(ui, ui.painter(), i, r, k, l, (pics, all), 1.0);
            ring(ui, &resp);
            egui::Popup::menu(&resp).width(r.width()).show(|ui| {
                ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for (n, t) in i.items.iter().enumerate() {
                        if ui.selectable_label(n + 1 == i.chosen, t).clicked() {
                            if n + 1 != i.chosen {
                                out.push(0);
                            }
                            i.chosen = n + 1;
                            ui.close();
                        }
                    }
                });
            });
        }
        Kind::List => {
            base(ui, ui.painter(), i, r, k, l, (pics, all), 1.0);
            let inside = r.shrink(4.0 * k);
            let h = rows(i, k);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inside).scope_id(id), |ui| {
                ui.set_clip_rect(inside.intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, h, i.items.len(), |ui, range| {
                    for n in range {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                        let (on, name) = (n + 1 == i.chosen, i.items[n].clone());
                        resp.widget_info(move || WidgetInfo::selected(Role::ListBoxOption, true, on, name.clone()));
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 6.0 * k, l.line.gamma_multiply(0.35));
                        }
                        row(ui.painter(), i, n, r, k, l);
                        if resp.clicked() {
                            i.chosen = n + 1;
                            out.push(0);
                        }
                    }
                });
            });
        }
    }
    (out, false)
}

/// The largest place for a screen inside a rectangle, and its scale.
pub fn fit(r: Rect, w: f64, h: f64, most: f32) -> (Rect, f32) {
    let k = (r.width() / w as f32).min(r.height() / h as f32).clamp(0.01, most);
    (Rect::from_center_size(r.center(), vec2(w as f32, h as f32) * k), k)
}
pub fn place(stage: Rect, i: &Item, k: f32) -> Rect {
    Rect::from_min_size(stage.min + vec2(i.x as f32, i.y as f32) * k, vec2(i.w as f32, i.h as f32) * k)
}
/// Words in the middle, when there is nothing else.
pub fn note(ui: &Ui, at: Pos2, t: &str, c: Color32) {
    ui.painter().text(at, Align2::CENTER_CENTER, t, FontId::proportional(14.0), c);
}
