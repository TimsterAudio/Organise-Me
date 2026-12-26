//! Icons and small controls, drawn by hand.

use chrono::{Datelike, Months, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui,
};

use crate::theme::{self, pal};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Inbox,
    Today,
    Upcoming,
    Anytime,
    Someday,
    Logbook,
    Trash,
    Project,
    Area,
    Flag,
    Settings,
}

pub fn colour(ctx: &egui::Context, i: Icon) -> Color32 {
    let p = pal(ctx);
    match i {
        Icon::Inbox | Icon::Project => p.cold,
        Icon::Today => p.warn,
        Icon::Upcoming | Icon::Flag => p.heat,
        Icon::Anytime | Icon::Logbook => p.ok,
        Icon::Someday => p.trace,
        Icon::Trash | Icon::Area | Icon::Settings => p.ink2,
    }
}

/// Draw `i` in a 16 × 16 space centred on `c`.
pub fn icon(painter: &Painter, c: Pos2, i: Icon, col: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y);
    let s = Stroke::new(1.6, col);
    let line = |pts: &[(f32, f32)]| {
        painter.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    let boxed = |a: (f32, f32), b: (f32, f32)| {
        painter.rect_stroke(
            Rect::from_min_max(at(a.0, a.1), at(b.0, b.1)),
            CornerRadius::same(2),
            s,
            StrokeKind::Middle,
        );
    };
    match i {
        Icon::Inbox => {
            boxed((-7.0, -6.0), (7.0, 6.0));
            line(&[
                (-7.0, 1.0),
                (-3.0, 1.0),
                (-2.0, 3.0),
                (2.0, 3.0),
                (3.0, 1.0),
                (7.0, 1.0),
            ]);
        }
        Icon::Today => {
            let pts: Vec<Pos2> = (0..11)
                .map(|k| {
                    let a = std::f32::consts::PI * (k as f32 / 5.0 - 0.5);
                    let r = if k % 2 == 0 { 8.0 } else { 3.6 };
                    at(a.cos() * r, a.sin() * r + 0.5)
                })
                .collect();
            painter.add(Shape::line(pts, s));
        }
        Icon::Upcoming => {
            boxed((-7.0, -6.0), (7.0, 7.0));
            line(&[(-7.0, -2.0), (7.0, -2.0)]);
            line(&[(-3.5, -8.0), (-3.5, -5.0)]);
            line(&[(3.5, -8.0), (3.5, -5.0)]);
        }
        Icon::Anytime => {
            line(&[
                (0.0, -7.0),
                (7.0, -3.0),
                (0.0, 1.0),
                (-7.0, -3.0),
                (0.0, -7.0),
            ]);
            line(&[(-7.0, 1.0), (0.0, 5.0), (7.0, 1.0)]);
        }
        Icon::Someday => {
            boxed((-7.0, -6.0), (7.0, -2.0));
            line(&[(-6.0, -2.0), (-6.0, 7.0), (6.0, 7.0), (6.0, -2.0)]);
            line(&[(-2.0, 1.0), (2.0, 1.0)]);
        }
        Icon::Logbook => {
            boxed((-6.0, -7.0), (6.0, 7.0));
            line(&[(-3.0, 0.0), (-0.5, 2.5), (3.5, -2.5)]);
        }
        Icon::Trash => {
            line(&[(-7.0, -4.0), (7.0, -4.0)]);
            line(&[(-2.5, -4.0), (-2.5, -7.0), (2.5, -7.0), (2.5, -4.0)]);
            line(&[(-5.0, -4.0), (-4.0, 7.0), (4.0, 7.0), (5.0, -4.0)]);
        }
        Icon::Project => {
            painter.circle_stroke(c, 6.0, s);
        }
        Icon::Area => {
            line(&[
                (0.0, -7.0),
                (6.0, -3.5),
                (6.0, 3.5),
                (0.0, 7.0),
                (-6.0, 3.5),
                (-6.0, -3.5),
                (0.0, -7.0),
            ]);
        }
        Icon::Flag => {
            line(&[(-4.0, 7.0), (-4.0, -6.0), (5.0, -4.0), (-4.0, -1.0)]);
        }
        Icon::Settings => {
            for (y, x) in [(-5.0, 2.0), (0.0, -3.0), (5.0, 3.0)] {
                line(&[(-7.0, y), (7.0, y)]);
                painter.circle_filled(at(x, y), 2.6, col);
            }
        }
    }
}

/// The tick box on a to-do.
pub fn check(ui: &mut Ui, done: bool) -> Response {
    let p = pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    let b = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    let edge = if resp.hovered() { p.trace } else { p.ink2 };
    if done {
        ui.painter().rect_filled(b, CornerRadius::same(4), p.trace);
        let c = b.center();
        ui.painter().add(Shape::line(
            vec![
                c + vec2(-4.0, 0.0),
                c + vec2(-1.0, 3.0),
                c + vec2(4.0, -3.5),
            ],
            Stroke::new(2.0, p.sheet),
        ));
    } else {
        ui.painter().rect_stroke(
            b,
            CornerRadius::same(4),
            Stroke::new(1.3, edge),
            StrokeKind::Inside,
        );
    }
    resp
}

/// A sidebar line: icon, name and a count.
pub fn nav(ui: &mut Ui, i: Icon, name: &str, count: usize, on: bool, indent: f32) -> Response {
    let p = pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    if on || resp.hovered() {
        let fill = if on { p.grid } else { p.faint };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    }
    let x = rect.left() + 16.0 + indent;
    icon(
        ui.painter(),
        pos2(x, rect.center().y),
        i,
        colour(ui.ctx(), i),
    );
    let font = if on {
        theme::semi(15.0)
    } else {
        theme::medium(15.0)
    };
    let clip = Rect::from_min_max(rect.min, rect.max - vec2(30.0, 0.0));
    ui.painter().with_clip_rect(clip).text(
        pos2(x + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        font,
        p.ink,
    );
    if count > 0 {
        ui.painter().text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            count.to_string(),
            theme::body(13.0),
            p.ink2,
        );
    }
    resp
}

/// A month to pick a day from. Returns the day clicked.
pub fn month(ui: &mut Ui, selected: Option<NaiveDate>, today: NaiveDate) -> Option<NaiveDate> {
    let p = pal(ui.ctx());
    let id = ui.id().with("month");
    let start = selected.unwrap_or(today).with_day(1)?;
    let mut shown: NaiveDate = ui.data(|d| d.get_temp(id)).unwrap_or(start);
    let mut picked = None;
    ui.horizontal(|ui| {
        if ui.button("‹").clicked() {
            shown = shown.checked_sub_months(Months::new(1)).unwrap_or(shown);
        }
        ui.add_sized(
            [150.0, 24.0],
            egui::Label::new(shown.format("%B %Y").to_string()),
        );
        if ui.button("›").clicked() {
            shown = shown.checked_add_months(Months::new(1)).unwrap_or(shown);
        }
    });
    let lead = shown.weekday().num_days_from_monday() as i64;
    let first = shown - chrono::Duration::days(lead);
    egui::Grid::new(id.with("grid"))
        .spacing(vec2(2.0, 2.0))
        .show(ui, |ui| {
            for d in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                ui.add_sized([28.0, 16.0], egui::Label::new(d));
            }
            ui.end_row();
            for k in 0..42 {
                let day = first + chrono::Duration::days(k);
                let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 24.0), Sense::click());
                let mine = selected == Some(day);
                if mine || resp.hovered() {
                    let fill = if mine { p.trace } else { p.faint };
                    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
                }
                let col = if mine {
                    p.sheet
                } else if day == today {
                    p.trace
                } else if day.month() == shown.month() {
                    p.ink
                } else {
                    p.grid
                };
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    day.day().to_string(),
                    theme::medium(13.0),
                    col,
                );
                if resp.clicked() {
                    picked = Some(day);
                }
                if k % 7 == 6 {
                    ui.end_row();
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(id, shown));
    picked
}

/// "Today", "Tomorrow", "Fri", "3 Feb" or "3 Feb 2028".
pub fn day(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        2..=6 => d.format("%a").to_string(),
        _ if d.year() == today.year() => d.format("%-d %b").to_string(),
        _ => d.format("%-d %b %Y").to_string(),
    }
}

/// How a deadline reads beside a to-do.
pub fn deadline(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "due today".into(),
        1 => "1 day left".into(),
        -1 => "1 day ago".into(),
        n @ 2..=14 => format!("{n} days left"),
        n if n < 0 => format!("{} days ago", -n),
        _ => day(d, today),
    }
}
