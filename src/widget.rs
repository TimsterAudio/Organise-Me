//! The desktop widget: a small window of its own showing Today. It's a
//! separate process (`organise-me --widget`), so it stays when the main
//! window is minimised or closed.

use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Margin, Ui, ViewportCommand};
use organise_core::lists::{self, List};
use organise_core::When;
use serde::{Deserialize, Serialize};

use crate::app::events;
use crate::draw::{self, Icon};
use crate::settings::{self, Settings};
use crate::state::{today, State};
use crate::theme::{self, pal};

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Place {
    pos: Option<(f32, f32)>,
    size: Option<(f32, f32)>,
    on_top: bool,
}

fn place_file() -> std::path::PathBuf {
    settings::home().join("widget.json")
}

fn start(arg: &[&str]) -> Result<(), String> {
    std::env::current_exe()
        .and_then(|exe| std::process::Command::new(exe).args(arg).spawn())
        .map(|mut child| {
            // Collect it when it ends.
            std::thread::spawn(move || child.wait());
        })
        .map_err(|e| format!("Couldn't start it: {e}"))
}

pub fn spawn() -> Result<(), String> {
    start(&["--widget"])
}

pub struct Widget {
    st: State,
    new: String,
    place: Place,
    saved: Place,
    checked: Instant,
}

fn load() -> Place {
    std::fs::read(place_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn viewport() -> egui::ViewportBuilder {
    let place = load();
    let mut v = egui::ViewportBuilder::default()
        .with_title("Organise Me widget")
        .with_app_id("organise-me-widget")
        .with_decorations(false)
        .with_min_inner_size([240.0, 200.0])
        .with_inner_size(place.size.map_or([300.0, 440.0], |s| [s.0, s.1]));
    if let Some((x, y)) = place.pos {
        v = v.with_position([x, y]);
    }
    if place.on_top {
        v = v.with_always_on_top();
    }
    v
}

impl Widget {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Widget {
        let st = State::new(&cc.egui_ctx);
        theme::install(&cc.egui_ctx, &st.settings.theme);
        let place = load();
        Widget {
            st,
            new: String::new(),
            place,
            saved: place,
            checked: Instant::now(),
        }
    }

    fn save_place(&mut self) {
        if self.place != self.saved {
            if let Ok(b) = serde_json::to_vec(&self.place) {
                let _ = settings::write_private(&place_file(), &b);
            }
            self.saved = self.place;
        }
    }
}

impl eframe::App for Widget {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_place();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = pal(&ctx);
        self.st.tick(&ctx);
        // Settings changed in the main window.
        if self.checked.elapsed() >= Duration::from_secs(2) {
            self.checked = Instant::now();
            let (settings, problem) = Settings::load();
            if problem.is_none() && settings != self.st.settings {
                theme::set_theme(&ctx, &settings.theme);
                self.st.apply(settings, &ctx);
            }
        }
        let (outer, inner, dragging) = ctx.input(|i| {
            (
                i.viewport().outer_rect,
                i.viewport().inner_rect,
                i.pointer.any_down(),
            )
        });
        if !dragging {
            if let Some(r) = outer {
                self.place.pos = Some((r.min.x, r.min.y));
            }
            if let Some(r) = inner {
                self.place.size = Some((r.width(), r.height()));
            }
            self.save_place();
        }
        let now = today();
        let frame = egui::Frame::new()
            .fill(p.sheet)
            .stroke(egui::Stroke::new(1.0, p.grid))
            .inner_margin(Margin::same(10));
        egui::CentralPanel::no_frame().frame(frame).show(ui, |ui| {
            let bar = ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 24.0), egui::Sense::hover());
                draw::icon(ui.painter(), r.center(), Icon::Today, p.warn);
                ui.label(egui::RichText::new("Today").font(theme::display(22.0)));
                ui.label(egui::RichText::new(now.format("%-d %b").to_string()).color(p.ink2));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text("Close the widget")
                        .clicked()
                    {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    if ui
                        .selectable_label(self.place.on_top, "Pin")
                        .on_hover_text("Keep above other windows")
                        .clicked()
                    {
                        self.place.on_top = !self.place.on_top;
                        let level = if self.place.on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        };
                        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
                    }
                    if ui
                        .small_button("Open")
                        .on_hover_text("Open Organise Me")
                        .clicked()
                    {
                        self.st.message = start(&[]).err();
                    }
                });
            });
            let drag = ui.interact(
                bar.response.rect,
                ui.id().with("drag"),
                egui::Sense::click_and_drag(),
            );
            if drag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.separator();
            if let Some(m) = &self.st.message {
                ui.colored_label(p.heat, m);
            }
            let typed = ui.add(
                egui::TextEdit::singleline(&mut self.new)
                    .hint_text("Add to Today, then press Enter")
                    .desired_width(f32::INFINITY),
            );
            if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if !self.new.trim().is_empty() {
                    let mut t = self.st.store.new_todo();
                    t.title = self.new.trim().to_string();
                    t.when = When::On(now);
                    self.st.store.put_todo(t);
                    self.new.clear();
                }
                typed.request_focus();
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(ui.available_height() - 12.0)
                .show(ui, |ui| {
                    events(ui, &self.st, now);
                    let ids: Vec<(String, String, bool)> =
                        lists::todos(&self.st.store, &List::Today, now, &self.st.linger)
                            .iter()
                            .map(|t| (t.id.clone(), t.title.clone(), t.done.is_some()))
                            .collect();
                    if ids.is_empty() {
                        ui.colored_label(p.ink2, "Nothing left for today.");
                    }
                    for (id, title, done) in ids {
                        ui.horizontal(|ui| {
                            if draw::check(ui, done).clicked() {
                                self.st.set_done(&id, !done);
                            }
                            let c = if done { p.ink2 } else { p.ink };
                            ui.add(
                                egui::Label::new(egui::RichText::new(title).color(c)).truncate(),
                            );
                        });
                    }
                });
            // A corner to resize by, as there's no window frame.
            let corner = ui.max_rect().right_bottom() + vec2(8.0, 8.0);
            let grip = egui::Rect::from_min_max(corner - vec2(16.0, 16.0), corner);
            for d in [4.0, 8.0, 12.0] {
                ui.painter().line_segment(
                    [corner - vec2(d, 2.0), corner - vec2(2.0, d)],
                    egui::Stroke::new(1.0, p.ink2),
                );
            }
            let r = ui.interact(grip, ui.id().with("grip"), egui::Sense::drag());
            if r.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(
                    egui::ResizeDirection::SouthEast,
                ));
            }
        });
    }
}
