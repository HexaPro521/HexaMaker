//! Colours, and the small pictures on the buttons.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use hexa_ui::{Palette, SIM};

pub fn get(ctx: &egui::Context) -> Palette {
    Palette::new(&SIM, ctx.global_style().visuals.dark_mode)
}
pub fn on_mac() -> bool {
    #[cfg(target_arch = "wasm32")]
    return super::web::on_mac();
    #[cfg(not(target_arch = "wasm32"))]
    cfg!(target_os = "macos")
}
/// Shortcut names as this system writes them.
pub fn keys(t: &str) -> String {
    if on_mac() { t.replace("Ctrl", "Cmd") } else { t.into() }
}

/// Draws the sign of a tool.
pub fn sign(p: &Painter, r: Rect, name: &str, c: Color32) {
    let s = Stroke::new(1.4, c);
    let k = r.width() / 16.0;
    let at = |x: f32, y: f32| -> Pos2 { pos2(r.left() + k * x, r.top() + k * y) };
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let fill = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(pts.iter().map(|(x, y)| at(*x, *y)).collect(), c, Stroke::NONE));
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * k, c);
    };
    let frame = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h) * k), 1.5 * k, s, egui::StrokeKind::Middle);
    };
    match name {
        "Text" => {
            line(&[(3.0, 4.6), (3.0, 3.0), (13.0, 3.0), (13.0, 4.6)]);
            line(&[(8.0, 3.0), (8.0, 13.4)]);
            line(&[(6.0, 13.4), (10.0, 13.4)]);
        }
        "Button" => {
            frame(1.4, 4.0, 13.2, 7.6);
            line(&[(5.0, 7.8), (11.0, 7.8)]);
        }
        "Field" => {
            frame(1.4, 4.0, 13.2, 7.6);
            line(&[(4.2, 6.0), (4.2, 9.6)]);
        }
        "Long field" => {
            frame(1.8, 2.0, 12.4, 12.0);
            line(&[(4.4, 5.2), (11.6, 5.2)]);
            line(&[(4.4, 8.0), (11.6, 8.0)]);
            line(&[(4.4, 10.8), (8.4, 10.8)]);
        }
        "Tick box" => {
            frame(2.4, 2.4, 11.2, 11.2);
            line(&[(5.0, 8.2), (7.2, 10.6), (11.2, 5.4)]);
        }
        "Slider" => {
            line(&[(1.4, 8.0), (14.6, 8.0)]);
            dot(6.0, 8.0, 2.8);
        }
        "Choice" => {
            frame(1.4, 4.0, 13.2, 7.6);
            line(&[(8.8, 6.8), (10.6, 8.8), (12.4, 6.8)]);
        }
        "List" => {
            for y in [3.6, 8.0, 12.4] {
                dot(2.8, y, 1.2);
                line(&[(5.8, y), (14.0, y)]);
            }
        }
        "Picture" => {
            frame(1.6, 2.6, 12.8, 10.8);
            line(&[(2.6, 12.0), (6.4, 7.0), (9.0, 10.4), (10.6, 8.6), (13.4, 12.0)]);
            dot(11.0, 5.4, 1.2);
        }
        "Box" => fill(&[(2.4, 3.6), (13.6, 3.6), (13.6, 12.4), (2.4, 12.4)]),
        "Code" => {
            line(&[(5.0, 3.6), (1.2, 8.0), (5.0, 12.4)]);
            line(&[(11.0, 3.6), (14.8, 8.0), (11.0, 12.4)]);
            line(&[(9.4, 2.4), (6.6, 13.6)]);
        }
        _ => {}
    }
}
