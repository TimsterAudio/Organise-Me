//! The Settings page.

use eframe::egui::{self, Ui};

use crate::settings::Settings;
use crate::shares::Share;
use crate::state::State;
use crate::theme::{self, pal};

#[derive(Clone, Copy, PartialEq)]
enum SyncKind {
    Off,
    Folder,
    Share,
}

pub struct SettingsView {
    draft: Settings,
    kind: SyncKind,
    share: Share,
    password: String,
    calendars: String,
}

fn section(ui: &mut Ui, title: &str, help: &str) {
    let p = pal(ui.ctx());
    ui.add_space(16.0);
    ui.label(egui::RichText::new(title).font(theme::semi(16.0)));
    if !help.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(help)
                    .font(theme::body(13.0))
                    .color(p.ink2),
            )
            .wrap(),
        );
    }
}

fn input(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([130.0, 24.0], egui::Label::new(label));
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(380.0),
        );
    });
}

fn folder(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([130.0, 24.0], egui::Label::new(label));
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(300.0),
        );
        if ui.button("Choose").clicked() {
            if let Some(f) = rfd::FileDialog::new().pick_folder() {
                *value = f.display().to_string();
            }
        }
    });
}

impl SettingsView {
    pub fn new(s: &Settings) -> SettingsView {
        let kind = if s.share.is_some() {
            SyncKind::Share
        } else if s.sync_folder.trim().is_empty() {
            SyncKind::Off
        } else {
            SyncKind::Folder
        };
        SettingsView {
            draft: s.clone(),
            kind,
            share: s.share.clone().unwrap_or_default(),
            password: String::new(),
            calendars: s.calendars.join("\n"),
        }
    }

    /// Returns `true` once saved or cancelled.
    pub fn show(&mut self, ui: &mut Ui, st: &mut State) -> bool {
        ui.heading("Settings");

        section(
            ui,
            "Where this computer keeps your to-dos",
            "On the computer that holds the master, choose its folder here (inside OneDrive for a cloud copy) and leave syncing off. Choosing an empty folder copies your to-dos into it.",
        );
        folder(ui, "Folder", &mut self.draft.data_dir, "The usual place");

        section(
            ui,
            "Sync with the master",
            "On your other computers. The master folder must be empty, or the one Organise Me already uses.",
        );
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.kind, SyncKind::Off, "Off");
            ui.radio_value(&mut self.kind, SyncKind::Folder, "A folder");
            if !cfg!(windows) {
                ui.radio_value(&mut self.kind, SyncKind::Share, "A Windows share");
            }
        });
        match self.kind {
            SyncKind::Off => {}
            SyncKind::Folder => folder(
                ui,
                "Master folder",
                &mut self.draft.sync_folder,
                "A folder on the other computer",
            ),
            SyncKind::Share => {
                input(
                    ui,
                    "Computer",
                    &mut self.share.server,
                    "Its name or IP address",
                );
                input(
                    ui,
                    "Share name",
                    &mut self.share.name,
                    "As shared in Windows",
                );
                input(
                    ui,
                    "Folder inside it",
                    &mut self.draft.share_subfolder,
                    "Blank for the share itself",
                );
                input(
                    ui,
                    "Windows user",
                    &mut self.share.user,
                    "Or Microsoft account email",
                );
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 24.0], egui::Label::new("Password"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.password)
                            .password(true)
                            .hint_text("Only needed once")
                            .desired_width(380.0),
                    );
                });
            }
        }
        if !st.sync.status.is_empty() {
            ui.label(&st.sync.status);
        }

        section(
            ui,
            "Google Calendar",
            "In Google Calendar on the web, open a calendar's settings and copy \"Secret address in iCal format\". One per line. Events show in Today and Upcoming; they can't be changed here. Treat the address like a password.",
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.calendars)
                .password(false)
                .hint_text("https://calendar.google.com/calendar/ical/…/basic.ics")
                .desired_rows(3)
                .desired_width(520.0),
        );
        if let Some(p) = &st.calendar_problem {
            ui.colored_label(pal(ui.ctx()).heat, p);
        }
        if ui.button("Fetch calendars now").clicked() {
            st.feed.refresh();
        }

        section(ui, "Appearance", "");
        ui.horizontal(|ui| {
            for (value, label) in [
                ("", "Follow the computer"),
                ("light", "Light"),
                ("dark", "Dark"),
            ] {
                if ui.radio(self.draft.theme == value, label).clicked() {
                    self.draft.theme = value.into();
                    theme::set_theme(ui.ctx(), value);
                }
            }
        });

        ui.add_space(20.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                let mut s = self.draft.clone();
                s.calendars = self
                    .calendars
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect();
                s.share = None;
                if self.kind == SyncKind::Share
                    && !self.share.server.trim().is_empty()
                    && !self.share.name.trim().is_empty()
                {
                    s.share = Some(self.share.clone());
                }
                if self.kind != SyncKind::Folder {
                    s.sync_folder.clear();
                }
                let key = s.share.as_ref().map(Share::key);
                let ctx = ui.ctx().clone();
                if st.apply(s, &ctx) {
                    if let Some(key) = key {
                        st.sync.connect(&key, std::mem::take(&mut self.password));
                    }
                    close = true;
                }
            }
            if ui.button("Cancel").clicked() {
                theme::set_theme(ui.ctx(), &st.settings.theme);
                close = true;
            }
        });
        ui.add_space(40.0);
        close
    }
}
