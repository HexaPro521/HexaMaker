//! Starts the program on Windows, macOS and Linux.

use eframe::egui;
use hexamaker::ui::{Gui, app::App, gpu};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Make = Box<dyn FnOnce(&eframe::CreationContext) -> Box<dyn eframe::App>>;

pub fn main() -> eframe::Result {
    hexamaker::ui::motion::detect();
    let data = data_dir();
    let view = egui::ViewportBuilder::default().with_app_id("hexamaker").with_icon(hexa_ui::window_icon(&hexa_ui::MAKER));
    // A program that was made here has its project at its end, and then is only that.
    #[cfg(any(windows, target_os = "linux"))]
    let inside = std::env::current_exe().ok().and_then(|p| hexamaker::export::program::inside(&p));
    // On macOS it lies next to it.
    #[cfg(target_os = "macos")]
    let inside = std::env::current_exe().ok().and_then(|p| std::fs::read(p.parent()?.join(hexamaker::make::mac::PROJECT)).ok()).and_then(|b| hexamaker::io::decode(&b).ok());
    if let Some(d) = inside
        && let Ok(code) = hexamaker::lang::Built::new(&d)
    {
        let kept = data.map(|p| p.join("apps").join(format!("{}.json", hexamaker::ui::app::file_name(&d.name))));
        let view = view.with_inner_size([d.w as f32, d.h as f32]).with_min_inner_size([200.0, 200.0]).with_title(&d.name);
        return window(d.name.clone(), view, Box::new(move |cc| Box::new(hexamaker::ui::play::Player::new(cc, &d, code, kept))));
    }
    let mut app = App::new(data);
    if let Some(f) = std::env::args_os().nth(1) {
        app.open(&PathBuf::from(f));
    }
    let view = view.with_inner_size([1280.0, 860.0]).with_min_inner_size([760.0, 480.0]).with_title("HexaMaker").with_drag_and_drop(true);
    window(
        "HexaMaker".into(),
        view,
        Box::new(move |cc| {
            if let Some(r) = &cc.wgpu_render_state {
                app.graphics = gpu::describe(&r.adapter.get_info());
            }
            Box::new(Gui::new(cc, app))
        }),
    )
}

fn window(name: String, view: egui::ViewportBuilder, make: Make) -> eframe::Result {
    // The window takes the app only once a graphics system works.
    let make = Rc::new(RefCell::new(Some(make)));
    let tries = gpu::attempts();
    let mut result = Ok(());
    for (i, backends) in tries.iter().enumerate() {
        #[allow(unused_mut)]
        let mut options = eframe::NativeOptions {
            viewport: view.clone(),
            centered: true,
            wgpu_options: gpu::config(*backends, i + 1 == tries.len()),
            ..Default::default()
        };
        // The standard Quit command would close the app without asking to save.
        // Without that menu, Cmd+Q reaches the app like any other shortcut.
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            options.event_loop_builder = Some(Box::new(|b| {
                b.with_default_menu(false);
            }));
        }
        let slot = make.clone();
        result = eframe::run_native(&name, options, Box::new(move |cc| Ok(slot.borrow_mut().take().ok_or("the app is already running")?(cc))));
        if result.is_ok() || make.borrow().is_none() {
            break;
        }
    }
    if let Err(e) = &result {
        // Release builds have no console, so say it in a window.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(&name)
            .set_description(format!("{name} cannot draw its window. Updating the graphics driver may help.\n\n{e}"))
            .show();
    }
    result
}

/// Folder for settings and recovery files.
fn data_dir() -> Option<PathBuf> {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(base?.join("HexaMaker"))
}
