//! A to-do in a list, and the card it opens into.

use std::time::Instant;

use chrono::{Days, NaiveDate};
use eframe::egui::{self, pos2, vec2, Align, Align2, CornerRadius, Layout, Sense, Stroke, Ui};
use organise_core::{Check, Repeat, Todo, Unit, When};

use crate::draw::{self, Icon};
use crate::state::{today, State};
use crate::theme::{self, pal};

fn filed_under(st: &State, t: &Todo) -> Option<String> {
    t.project
        .as_ref()
        .and_then(|p| st.store.projects.get(p))
        .map(|p| p.title.clone())
        .or_else(|| {
            t.area
                .as_ref()
                .and_then(|a| st.store.areas.get(a))
                .map(|a| a.title.clone())
        })
}

/// A closed to-do. `filed` shows its project; `date` its start date.
pub fn row(ui: &mut Ui, st: &mut State, id: &str, filed: bool, date: bool) {
    if st.draft.as_ref().is_some_and(|d| d.todo.id == id) {
        card(ui, st);
        return;
    }
    let Some(t) = st.store.todos.get(id).cloned() else {
        return;
    };
    let p = pal(ui.ctx());
    let today = today();
    let under = if filed { filed_under(st, &t) } else { None };
    let height = if under.is_some() { 44.0 } else { 30.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), p.faint);
    }
    let mut tick = false;
    let box_at =
        egui::Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 4.0), vec2(22.0, 22.0));
    // A child of its own, so it doesn't move the next row up.
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(box_at));
    tick |= draw::check(&mut inner, t.done.is_some()).clicked();

    // What goes on the right.
    let mut right = rect.right() - 8.0;
    let y = rect.top() + 15.0;
    let painter = ui.painter().clone();
    let put = |right: &mut f32, text: String, colour: egui::Color32| {
        let r = painter.text(
            pos2(*right, y),
            Align2::RIGHT_CENTER,
            text,
            theme::medium(13.0),
            colour,
        );
        *right = r.left() - 10.0;
    };
    if let Some(d) = t.deadline {
        let colour = if d <= today { p.heat } else { p.ink2 };
        put(&mut right, draw::deadline(d, today), colour);
        draw::icon(ui.painter(), pos2(right, y), Icon::Flag, colour);
        right -= 16.0;
    }
    for tag in &t.tags {
        put(&mut right, format!("#{tag}"), p.trace);
    }
    let mut x = rect.left() + 34.0;
    if date {
        if let When::On(d) = t.when {
            let r = ui.painter().text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                draw::day(d, today),
                theme::semi(13.0),
                p.ink2,
            );
            x = r.right() + 8.0;
        }
    }
    let title = if t.title.trim().is_empty() {
        "New to-do".to_string()
    } else {
        t.title.clone()
    };
    let colour = if t.done.is_some() || t.title.trim().is_empty() {
        p.ink2
    } else {
        p.ink
    };
    let clip = egui::Rect::from_min_max(rect.min, pos2(right.max(x), rect.bottom()));
    let r = ui.painter().with_clip_rect(clip).text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        title,
        theme::body(15.0),
        colour,
    );
    if !t.notes.is_empty() || !t.checklist.is_empty() {
        // A few lines of writing: there's more inside.
        for (dy, w) in [(-4.0, 9.0), (0.0, 9.0), (4.0, 6.0)] {
            let at = pos2(r.right() + 9.0, y + dy);
            ui.painter()
                .with_clip_rect(clip)
                .line_segment([at, at + vec2(w, 0.0)], Stroke::new(1.0, p.ink2));
        }
    }
    if let Some(u) = under {
        ui.painter().with_clip_rect(clip).text(
            pos2(rect.left() + 34.0, rect.top() + 32.0),
            Align2::LEFT_CENTER,
            u,
            theme::body(12.0),
            p.ink2,
        );
    }
    if tick {
        st.set_done(id, t.done.is_none());
    } else if resp.clicked() {
        st.open(id);
    }
}

fn card(ui: &mut Ui, st: &mut State) {
    let p = pal(ui.ctx());
    let Some(draft) = st.draft.as_mut() else {
        return;
    };
    let before = draft.todo.clone();
    let focus = std::mem::take(&mut draft.focus);
    let t = &mut draft.todo;
    let mut tick = false;
    let mut close = false;
    let mut trash = false;
    let areas = &st.store.areas;
    let projects = &st.store.projects;
    let frame = egui::Frame::new()
        .fill(p.sheet)
        .stroke(Stroke::new(1.0, p.grid))
        .corner_radius(CornerRadius::same(8))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 14,
            spread: 0,
            color: egui::Color32::from_black_alpha(if p.dark { 90 } else { 28 }),
        })
        .inner_margin(egui::Margin::symmetric(4, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                tick = draw::check(ui, t.done.is_some()).clicked();
                let title = ui.add(
                    egui::TextEdit::singleline(&mut t.title)
                        .hint_text("New to-do")
                        .font(theme::medium(16.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY),
                );
                if focus {
                    title.request_focus();
                }
                close |= title.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
            ui.horizontal(|ui| {
                ui.add_space(30.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut t.notes)
                            .hint_text("Notes")
                            .desired_rows(2)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width() - 8.0),
                    );
                    checklist(ui, t);
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        when_menu(ui, t);
                        deadline_menu(ui, t);
                        repeat_menu(ui, t);
                        move_menu(ui, t, areas, projects);
                        tags(ui, t);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(8.0);
                            let label = if t.trashed { "Put back" } else { "Delete" };
                            trash = ui.button(label).clicked();
                        });
                    });
                });
            });
        });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
        close = true;
    }
    // A click anywhere else in the window finishes with it, but not one on a
    // menu floating above (a date being picked).
    let elsewhere = ui
        .input(|i| {
            i.pointer
                .interact_pos()
                .filter(|_| i.pointer.primary_clicked())
        })
        .is_some_and(|q| {
            !frame.response.rect.contains(q) && ui.ctx().layer_id_at(q) == Some(ui.layer_id())
        });
    if draft.todo != before {
        draft.changed = Some(Instant::now());
    }
    let id = draft.todo.id.clone();
    let done = draft.todo.done.is_some();
    if trash {
        draft.todo.trashed = !draft.todo.trashed;
        draft.changed = Some(Instant::now());
        st.close();
    } else if tick {
        st.set_done(&id, !done);
    } else if close || elsewhere {
        st.close();
    }
}

fn checklist(ui: &mut Ui, t: &mut Todo) {
    let mut remove = None;
    let mut add = false;
    let focus_id = ui.id().with("new-check");
    let focus: bool = ui.data_mut(|d| d.remove_temp(focus_id)).unwrap_or(false);
    let last = t.checklist.len().saturating_sub(1);
    for (i, c) in t.checklist.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.done, "");
            let r = ui.add(
                egui::TextEdit::singleline(&mut c.title)
                    .id_salt(("check", i))
                    .hint_text("Item")
                    .frame(egui::Frame::NONE)
                    .desired_width((ui.available_width() - 40.0).max(60.0)),
            );
            if focus && i == last {
                r.request_focus();
            }
            add |= r.lost_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter));
            if ui.small_button("×").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        t.checklist.remove(i);
    }
    if ui.small_button("+ Checklist item").clicked() || add {
        t.checklist.push(Check::default());
        ui.data_mut(|d| d.insert_temp(focus_id, true));
    }
}

/// A button that opens a panel which stays open while it's used.
fn popup(ui: &mut Ui, label: String, add: impl FnOnce(&mut Ui)) {
    let b = ui.button(label);
    egui::Popup::menu(&b)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(add);
}

fn when_menu(ui: &mut Ui, t: &mut Todo) {
    let now = today();
    let label = match t.when {
        When::Inbox => "When".to_string(),
        When::Anytime => "Anytime".into(),
        When::Someday => "Someday".into(),
        When::On(d) if d <= now && t.evening => "This evening".into(),
        When::On(d) if d <= now => "Today".into(),
        When::On(d) => draw::day(d, now),
    };
    popup(ui, label, |ui| {
        let chosen: Option<NaiveDate> = match t.when {
            When::On(d) => Some(d),
            _ => None,
        };
        let mut set = |ui: &mut Ui, when: When, evening: bool| {
            t.when = when;
            t.evening = evening;
            ui.close();
        };
        if ui.button("Today").clicked() {
            set(ui, When::On(now), false);
        }
        if ui.button("This evening").clicked() {
            set(ui, When::On(now), true);
        }
        if ui.button("Tomorrow").clicked() {
            set(ui, When::On(now + Days::new(1)), false);
        }
        if let Some(d) = draw::month(ui, chosen, now) {
            set(ui, When::On(d), false);
        }
        ui.horizontal(|ui| {
            if ui.button("Anytime").clicked() {
                t.when = When::Anytime;
                ui.close();
            }
            if ui.button("Someday").clicked() {
                t.when = When::Someday;
                ui.close();
            }
            if ui.button("Clear").clicked() {
                t.when = if t.project.is_some() || t.area.is_some() {
                    When::Anytime
                } else {
                    When::Inbox
                };
                ui.close();
            }
        });
    });
}

fn deadline_menu(ui: &mut Ui, t: &mut Todo) {
    let now = today();
    let label = match t.deadline {
        Some(d) => format!("Due {}", draw::day(d, now)),
        None => "Deadline".into(),
    };
    popup(ui, label, |ui| {
        if let Some(d) = draw::month(ui, t.deadline, now) {
            t.deadline = Some(d);
            ui.close();
        }
        if ui.button("No deadline").clicked() {
            t.deadline = None;
            ui.close();
        }
    });
}

fn repeat_menu(ui: &mut Ui, t: &mut Todo) {
    let label = match t.repeat {
        Some(r) if r.every == 1 => format!("Every {}", r.unit.name()),
        Some(r) => format!("Every {} {}s", r.every, r.unit.name()),
        None => "Repeat".into(),
    };
    popup(ui, label, |ui| {
        let mut on = t.repeat.is_some();
        ui.checkbox(&mut on, "Repeat");
        let mut r = t.repeat.unwrap_or(Repeat {
            every: 1,
            unit: Unit::Week,
            after_done: false,
        });
        ui.add_enabled_ui(on, |ui| {
            ui.horizontal(|ui| {
                ui.label("Every");
                ui.add(egui::DragValue::new(&mut r.every).range(1..=365));
                for u in Unit::ALL {
                    ui.selectable_value(&mut r.unit, u, u.name());
                }
            });
            ui.checkbox(&mut r.after_done, "Count from the day it's ticked off");
        });
        t.repeat = on.then_some(r);
    });
}

fn move_menu(
    ui: &mut Ui,
    t: &mut Todo,
    areas: &std::collections::BTreeMap<String, organise_core::Area>,
    projects: &std::collections::BTreeMap<String, organise_core::Project>,
) {
    let name = t
        .project
        .as_ref()
        .and_then(|p| projects.get(p))
        .map(|p| p.title.clone())
        .or_else(|| {
            t.area
                .as_ref()
                .and_then(|a| areas.get(a))
                .map(|a| a.title.clone())
        });
    popup(ui, name.unwrap_or_else(|| "Move".into()), |ui| {
        let mut to: Option<(Option<String>, Option<String>)> = None;
        if ui.button("No project or area").clicked() {
            to = Some((None, None));
        }
        for p in projects.values().filter(|p| !p.trashed && p.done.is_none()) {
            if ui.button(&p.title).clicked() {
                to = Some((Some(p.id.clone()), None));
            }
        }
        for a in areas.values().filter(|a| !a.trashed) {
            if ui.button(format!("Area: {}", a.title)).clicked() {
                to = Some((None, Some(a.id.clone())));
            }
        }
        if let Some((project, area)) = to {
            // Filing something takes it out of the Inbox.
            if t.when == When::Inbox && (project.is_some() || area.is_some()) {
                t.when = When::Anytime;
            }
            (t.project, t.area) = (project, area);
            ui.close();
        }
    });
}

fn tags(ui: &mut Ui, t: &mut Todo) {
    let id = ui.id().with(("tags", &t.id));
    let mut text: String = ui
        .data(|d| d.get_temp(id))
        .unwrap_or_else(|| t.tags.join(", "));
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text("Tags")
            .desired_width(110.0),
    );
    if r.changed() {
        t.tags = text
            .split(',')
            .map(|s| s.trim().trim_start_matches('#').to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove_temp::<String>(id));
    }
}
