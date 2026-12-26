//! Organise Me: a to-do list for Linux and Windows.
//!
//! `organise-me` opens the window; `organise-me --widget` the desktop widget.

// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod draw;
mod feed;
mod row;
mod settings;
mod settings_view;
mod shares;
mod state;
mod sync;
mod theme;
mod widget;

use eframe::egui;

fn main() -> eframe::Result {
    let is_widget = std::env::args().any(|a| a == "--widget");
    // One of each at a time.
    let Some(_lock) = settings::lock(if is_widget { "widget" } else { "window" }) else {
        return Ok(());
    };
    let viewport = if is_widget {
        widget::viewport()
    } else {
        egui::ViewportBuilder::default()
            .with_title("Organise Me")
            .with_app_id("organise-me")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([760.0, 480.0])
    };
    eframe::run_native(
        "Organise Me",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            Ok(if is_widget {
                Box::new(widget::Widget::new(cc)) as Box<dyn eframe::App>
            } else {
                Box::new(app::App::new(cc))
            })
        }),
    )
}
