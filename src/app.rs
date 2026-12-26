//! The main window: the sidebar and the chosen list.

use chrono::{Days, NaiveDate, Utc};
use eframe::egui::{self, vec2, Margin, Ui};
use organise_core::lists::{self, List};
use organise_core::model::new_id;
use organise_core::{Area, Project, When};

use crate::draw::{self, Icon};
use crate::row::row;
use crate::settings_view::SettingsView;
use crate::state::{today, State};
use crate::theme::{self, pal};

pub struct App {
    pub st: State,
    list: List,
    search: String,
    settings: Option<SettingsView>,
}

fn icon_of(l: &List) -> Icon {
    match l {
        List::Inbox => Icon::Inbox,
        List::Today => Icon::Today,
        List::Upcoming => Icon::Upcoming,
        List::Anytime => Icon::Anytime,
        List::Someday => Icon::Someday,
        List::Logbook => Icon::Logbook,
        List::Trash => Icon::Trash,
        List::Project(_) => Icon::Project,
        List::Area(_) => Icon::Area,
    }
}

fn heading(ui: &mut Ui, text: &str) {
    let p = pal(ui.ctx());
    ui.add_space(14.0);
    ui.label(
        egui::RichText::new(text)
            .font(theme::semi(15.0))
            .color(p.ink),
    );
    ui.separator();
}

/// Calendar events for one day.
pub fn events(ui: &mut Ui, st: &State, day: NaiveDate) {
    let p = pal(ui.ctx());
    for e in st.events.iter().filter(|e| e.date == day) {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let (bar, _) = ui.allocate_exact_size(vec2(3.0, 14.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, 1.0, p.cold);
            if let Some(t) = e.time {
                ui.label(
                    egui::RichText::new(t.format("%H:%M").to_string())
                        .font(theme::semi(13.0))
                        .color(p.cold),
                );
            }
            let mut text = e.title.clone();
            if !e.location.is_empty() {
                text = format!("{text}  ·  {}", e.location);
            }
            ui.add(egui::Label::new(egui::RichText::new(text).font(theme::body(13.0))).truncate());
        });
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        let st = State::new(&cc.egui_ctx);
        theme::install(&cc.egui_ctx, &st.settings.theme);
        App {
            st,
            list: List::Today,
            search: String::new(),
            settings: None,
        }
    }

    fn go(&mut self, list: List) {
        self.st.close();
        self.st.linger.clear();
        self.search.clear();
        self.settings = None;
        self.list = list;
    }

    fn new_todo(&mut self) {
        if matches!(self.list, List::Logbook | List::Trash) {
            self.go(List::Inbox);
        }
        self.settings = None;
        self.search.clear();
        let list = self.list.clone();
        self.st.add(|t| list.place(t, today()));
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = pal(ui.ctx());
        let now = today();
        let mut go = None;
        ui.add_space(10.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        egui::Panel::bottom("tools")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(0, 10)))
            .show(ui, |ui| {
                if !self.st.sync.status.is_empty() {
                    let c = if self.st.sync.failed { p.heat } else { p.ink2 };
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&self.st.sync.status)
                                .font(theme::body(12.0))
                                .color(c),
                        )
                        .wrap(),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ Project").clicked() {
                        let area = match &self.list {
                            List::Area(a) => Some(a.clone()),
                            _ => None,
                        };
                        let project = Project {
                            id: new_id(),
                            title: "New project".into(),
                            area,
                            order: self.st.store.next_order(),
                            ..Default::default()
                        };
                        go = Some(List::Project(project.id.clone()));
                        self.st.store.put_project(project);
                    }
                    if ui.button("+ Area").clicked() {
                        let area = Area {
                            id: new_id(),
                            title: "New area".into(),
                            order: self.st.store.next_order(),
                            ..Default::default()
                        };
                        go = Some(List::Area(area.id.clone()));
                        self.st.store.put_area(area);
                    }
                });
                if draw::nav(
                    ui,
                    Icon::Settings,
                    "Settings",
                    0,
                    self.settings.is_some(),
                    0.0,
                )
                .clicked()
                {
                    self.st.close();
                    self.settings = Some(SettingsView::new(&self.st.settings));
                }
                if ui.button("Open the desktop widget").clicked() {
                    self.st.message = crate::widget::spawn().err();
                }
            });
        egui::ScrollArea::vertical().show(ui, |ui| {
            let st = &self.st;
            let on =
                |l: &List| self.settings.is_none() && self.search.is_empty() && self.list == *l;
            let mut line = |ui: &mut Ui, l: List, count: bool, indent: f32| {
                let n = if count {
                    lists::count(&st.store, &l, now)
                } else {
                    0
                };
                if draw::nav(ui, icon_of(&l), &l.name(&st.store), n, on(&l), indent).clicked() {
                    go = Some(l);
                }
            };
            line(ui, List::Inbox, true, 0.0);
            ui.add_space(10.0);
            line(ui, List::Today, true, 0.0);
            line(ui, List::Upcoming, false, 0.0);
            line(ui, List::Anytime, false, 0.0);
            line(ui, List::Someday, false, 0.0);
            ui.add_space(10.0);
            line(ui, List::Logbook, false, 0.0);
            line(ui, List::Trash, false, 0.0);
            ui.add_space(10.0);

            let mut projects: Vec<&Project> = st
                .store
                .projects
                .values()
                .filter(|p| !p.trashed && p.done.is_none())
                .collect();
            projects.sort_by(|a, b| a.order.total_cmp(&b.order));
            let mut areas: Vec<&Area> = st.store.areas.values().filter(|a| !a.trashed).collect();
            areas.sort_by(|a, b| a.order.total_cmp(&b.order));
            let in_area = |p: &Project| areas.iter().any(|a| p.area.as_ref() == Some(&a.id));
            for p in projects.iter().filter(|p| !in_area(p)) {
                line(ui, List::Project(p.id.clone()), true, 0.0);
            }
            for a in &areas {
                ui.add_space(6.0);
                line(ui, List::Area(a.id.clone()), false, 0.0);
                for p in projects.iter().filter(|p| p.area.as_ref() == Some(&a.id)) {
                    line(ui, List::Project(p.id.clone()), true, 14.0);
                }
            }
        });
        if let Some(l) = go {
            self.go(l);
        }
    }

    fn page(&mut self, ui: &mut Ui) {
        let p = pal(ui.ctx());
        if let Some(m) = self.st.message.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(p.heat, m);
                if ui.small_button("Dismiss").clicked() {
                    self.st.message = None;
                }
            });
        }
        if let Some(problem) = self.st.store.problems.first() {
            ui.colored_label(p.heat, problem);
        }
        if let Some(view) = self.settings.as_mut() {
            if view.show(ui, &mut self.st) {
                self.settings = None;
            }
            return;
        }
        if !self.search.trim().is_empty() {
            self.results(ui);
            return;
        }
        let list = self.list.clone();
        // A project or area deleted elsewhere.
        let gone = match &list {
            List::Project(id) => self.st.store.projects.get(id).is_none_or(|p| p.trashed),
            List::Area(id) => self.st.store.areas.get(id).is_none_or(|a| a.trashed),
            _ => false,
        };
        if gone {
            self.go(List::Today);
            return;
        }
        self.title(ui, &list);
        let now = today();
        match &list {
            List::Today => self.today(ui, now),
            List::Upcoming => self.upcoming(ui, now),
            _ => self.plain(ui, &list, now),
        }
        ui.add_space(16.0);
        if !matches!(list, List::Logbook | List::Trash) && ui.button("+ New to-do").clicked() {
            self.new_todo();
        }
        // Room to click below the last one.
        ui.add_space(120.0);
    }

    fn ids(&self, list: &List, now: NaiveDate) -> Vec<String> {
        lists::todos(&self.st.store, list, now, &self.st.linger)
            .iter()
            .map(|t| t.id.clone())
            .collect()
    }

    fn title(&mut self, ui: &mut Ui, list: &List) {
        let icon = icon_of(list);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 32.0), egui::Sense::hover());
            draw::icon(ui.painter(), r.center(), icon, draw::colour(ui.ctx(), icon));
            let edit = |ui: &mut Ui, title: &mut String| {
                ui.add(
                    egui::TextEdit::singleline(title)
                        .font(theme::display(30.0))
                        .frame(egui::Frame::NONE)
                        .hint_text("Name")
                        .desired_width(ui.available_width()),
                )
                .changed()
            };
            match list {
                List::Project(id) => {
                    if let Some(mut pr) = self.st.store.projects.get(id).cloned() {
                        if edit(ui, &mut pr.title) {
                            self.st.store.put_project(pr);
                        }
                    }
                }
                List::Area(id) => {
                    if let Some(mut a) = self.st.store.areas.get(id).cloned() {
                        if edit(ui, &mut a.title) {
                            self.st.store.put_area(a);
                        }
                    }
                }
                _ => {
                    ui.heading(list.name(&self.st.store));
                }
            }
        });
        match list {
            List::Project(id) => self.project_head(ui, id),
            List::Area(id) => self.area_head(ui, id),
            List::Trash => {
                let any = self.st.store.todos.values().any(|t| t.trashed)
                    || self.st.store.projects.values().any(|t| t.trashed)
                    || self.st.store.areas.values().any(|t| t.trashed);
                if any && ui.button("Empty the Trash for good").clicked() {
                    self.st.close();
                    self.st.store.empty_trash();
                }
            }
            _ => {}
        }
        match list {
            List::Trash => self.deleted_projects(ui),
            List::Logbook => self.completed_projects(ui),
            _ => {}
        }
        ui.add_space(8.0);
    }

    fn deleted_projects(&mut self, ui: &mut Ui) {
        let projects = self.st.store.projects.values();
        let gone: Vec<Project> = projects.filter(|p| p.trashed).cloned().collect();
        for mut pr in gone {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                let colour = draw::colour(ui.ctx(), Icon::Project);
                draw::icon(ui.painter(), r.center(), Icon::Project, colour);
                ui.label(format!("Project: {}", pr.title));
                if ui.button("Put back").clicked() {
                    pr.trashed = false;
                    self.st.store.put_project(pr.clone());
                }
            });
        }
    }

    fn completed_projects(&mut self, ui: &mut Ui) {
        let mut go = None;
        let projects = self.st.store.projects.values();
        for pr in projects.filter(|p| !p.trashed && p.done.is_some()) {
            let name = format!("Project: {}", pr.title);
            if draw::nav(ui, Icon::Project, &name, 0, false, 0.0).clicked() {
                go = Some(List::Project(pr.id.clone()));
            }
        }
        if let Some(l) = go {
            self.go(l);
        }
    }

    fn project_head(&mut self, ui: &mut Ui, id: &str) {
        let Some(mut pr) = self.st.store.projects.get(id).cloned() else {
            return;
        };
        let before = pr.clone();
        ui.add(
            egui::TextEdit::multiline(&mut pr.notes)
                .hint_text("Notes")
                .desired_rows(1)
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui| {
            let label = if pr.done.is_some() {
                "Reopen project"
            } else {
                "Complete project"
            };
            if ui.button(label).clicked() {
                pr.done = match pr.done {
                    Some(_) => None,
                    None => Some(Utc::now()),
                };
            }
            let areas = &self.st.store.areas;
            let area = pr.area.as_ref().and_then(|a| areas.get(a));
            ui.menu_button(area.map_or("Area", |a| &a.title), |ui| {
                if ui.button("No area").clicked() {
                    pr.area = None;
                }
                for a in areas.values().filter(|a| !a.trashed) {
                    if ui.button(&a.title).clicked() {
                        pr.area = Some(a.id.clone());
                    }
                }
            });
            if ui.button("Delete project").clicked() {
                pr.trashed = true;
            }
        });
        if pr != before {
            self.st.store.put_project(pr);
        }
    }

    fn area_head(&mut self, ui: &mut Ui, id: &str) {
        let mut go = None;
        for pr in self.st.store.projects.values() {
            if pr.area.as_deref() == Some(id)
                && !pr.trashed
                && pr.done.is_none()
                && draw::nav(ui, Icon::Project, &pr.title, 0, false, 0.0).clicked()
            {
                go = Some(List::Project(pr.id.clone()));
            }
        }
        if ui.button("Delete area").clicked() {
            if let Some(mut a) = self.st.store.areas.get(id).cloned() {
                a.trashed = true;
                // Its to-dos and projects stay, without an area.
                let todos: Vec<String> = self
                    .st
                    .store
                    .todos
                    .values()
                    .filter(|t| t.area.as_deref() == Some(id))
                    .map(|t| t.id.clone())
                    .collect();
                for t in todos {
                    self.st.store.edit(&t, |t| t.area = None);
                }
                self.st.store.put_area(a);
            }
        }
        if let Some(l) = go {
            self.go(l);
        }
    }

    fn today(&mut self, ui: &mut Ui, now: NaiveDate) {
        events(ui, &self.st, now);
        ui.add_space(8.0);
        let ids = self.ids(&List::Today, now);
        let evening = |id: &String| self.st.store.todos.get(id).is_some_and(|t| t.evening);
        let (late, day): (Vec<String>, Vec<String>) = ids.into_iter().partition(evening);
        for id in &day {
            row(ui, &mut self.st, id, true, false);
        }
        if !late.is_empty() {
            heading(ui, "This evening");
            for id in &late {
                row(ui, &mut self.st, id, true, false);
            }
        }
    }

    fn upcoming(&mut self, ui: &mut Ui, now: NaiveDate) {
        let ids = self.ids(&List::Upcoming, now);
        let date = |st: &State, id: &str| st.store.todos.get(id).and_then(lists::due);
        // The next fortnight day by day, then whatever's further off.
        for n in 1..=14 {
            let day = now + Days::new(n);
            let here: Vec<&String> = ids
                .iter()
                .filter(|i| date(&self.st, i) == Some(day))
                .collect();
            if here.is_empty() && !self.st.events.iter().any(|e| e.date == day) {
                continue;
            }
            heading(ui, &day.format("%A %-d %B").to_string());
            events(ui, &self.st, day);
            for id in here {
                row(ui, &mut self.st, id, true, false);
            }
        }
        let end = now + Days::new(14);
        let later: Vec<&String> = ids
            .iter()
            .filter(|i| date(&self.st, i).is_some_and(|d| d > end))
            .collect();
        if !later.is_empty() {
            heading(ui, "Later");
            for id in later {
                row(ui, &mut self.st, id, true, true);
            }
        }
    }

    fn plain(&mut self, ui: &mut Ui, list: &List, now: NaiveDate) {
        let filed = !matches!(list, List::Project(_));
        let mut ids = self.ids(list, now);
        // A completed project keeps showing what was left open in it.
        if let List::Project(pid) = list {
            let done = |p: &Project| p.done.is_some();
            if self.st.store.projects.get(pid).is_some_and(done) {
                let todos = self.st.store.todos.values();
                ids = todos
                    .filter(|t| t.project.as_ref() == Some(pid) && !t.trashed && t.done.is_none())
                    .map(|t| t.id.clone())
                    .collect();
            }
        }
        let projects = self.st.store.projects.values();
        let listed = match list {
            List::Trash => projects.filter(|p| p.trashed).count(),
            List::Logbook => projects.filter(|p| !p.trashed && p.done.is_some()).count(),
            _ => 0,
        };
        if ids.is_empty() && listed == 0 {
            ui.colored_label(pal(ui.ctx()).ink2, "Nothing here.");
        }
        let someday = |st: &State, id: &str| {
            matches!(list, List::Project(_) | List::Area(_))
                && st
                    .store
                    .todos
                    .get(id)
                    .is_some_and(|t| t.when == When::Someday)
        };
        let (later, first): (Vec<String>, Vec<String>) =
            ids.into_iter().partition(|i| someday(&self.st, i));
        for id in &first {
            row(ui, &mut self.st, id, filed, true);
        }
        if !later.is_empty() {
            heading(ui, "Someday");
            for id in &later {
                row(ui, &mut self.st, id, filed, false);
            }
        }
        // What's already been done in this project.
        if let List::Project(pid) = list {
            let done: Vec<String> = self
                .st
                .store
                .todos
                .values()
                .filter(|t| {
                    t.project.as_ref() == Some(pid)
                        && !t.trashed
                        && t.done.is_some()
                        && !first.contains(&t.id)
                        && !later.contains(&t.id)
                })
                .map(|t| t.id.clone())
                .collect();
            if !done.is_empty() {
                heading(ui, "Done");
                for id in &done {
                    row(ui, &mut self.st, id, false, false);
                }
            }
        }
    }

    fn results(&mut self, ui: &mut Ui) {
        ui.heading("Search");
        let q = self.search.trim().to_lowercase();
        let found: Vec<String> = self
            .st
            .store
            .todos
            .values()
            .filter(|t| !t.trashed)
            .filter(|t| {
                t.title.to_lowercase().contains(&q)
                    || t.notes.to_lowercase().contains(&q)
                    || t.tags.iter().any(|g| g.to_lowercase().contains(&q))
            })
            .map(|t| t.id.clone())
            .collect();
        if found.is_empty() {
            ui.label("No to-dos match.");
        }
        for id in &found {
            row(ui, &mut self.st, id, true, true);
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.st.close();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = pal(&ctx);
        self.st.tick(&ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
            self.new_todo();
        }
        egui::Panel::left("sidebar")
            .exact_size(240.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.paper)
                    .inner_margin(Margin::symmetric(10, 0)),
            )
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(p.sheet))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = (ui.available_width() - 64.0).min(720.0);
                        ui.horizontal(|ui| {
                            ui.add_space(((ui.available_width() - width) / 2.0).max(16.0));
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                ui.add_space(16.0);
                                self.page(ui);
                            });
                        });
                    });
            });
    }
}
