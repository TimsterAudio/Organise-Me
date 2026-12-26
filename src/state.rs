//! What the window and the widget share: the to-dos, the calendar, the sync
//! and the draft being edited.

use std::time::{Duration, Instant};

use chrono::{Days, Local, NaiveDate};
use eframe::egui;
use organise_core::calendar::{Calendar, Occurrence};
use organise_core::{Store, Todo};

use crate::feed::Feed;
use crate::settings::Settings;
use crate::sync::Sync;

/// How long typing rests before it's saved.
const SAVE_AFTER: Duration = Duration::from_millis(800);
/// How often to look for changes made elsewhere.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The to-do open for editing.
pub struct Draft {
    pub todo: Todo,
    pub changed: Option<Instant>,
    /// Put the cursor in the title on the next frame.
    pub focus: bool,
}

pub struct State {
    pub settings: Settings,
    pub store: Store,
    pub sync: Sync,
    pub feed: Feed,
    calendars: Vec<Calendar>,
    pub calendar_problem: Option<String>,
    /// The next year of events.
    pub events: Vec<Occurrence>,
    events_from: NaiveDate,
    stamp: u64,
    looked: Instant,
    turn: Instant,
    ctx: egui::Context,
    pub draft: Option<Draft>,
    /// Ticked a moment ago: still shown where they were.
    pub linger: Vec<String>,
    pub message: Option<String>,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn blank(t: &Todo) -> bool {
    t.title.trim().is_empty() && t.notes.trim().is_empty() && t.checklist.is_empty()
}

impl State {
    pub fn new(ctx: &egui::Context) -> State {
        let (settings, problem) = Settings::load();
        let mut message = problem;
        let store = Store::open(&settings.data_dir()).unwrap_or_else(|e| {
            let fallback = crate::settings::home().join("data");
            message = Some(format!(
                "Couldn't use {}: {e}. Using {} for now.",
                settings.data_dir().display(),
                fallback.display()
            ));
            Store::open(&fallback).expect("the settings folder is writable")
        });
        let (sync, feed) = services(&settings, ctx);
        State {
            stamp: store.stamp(),
            settings,
            store,
            sync,
            feed,
            calendars: Vec::new(),
            calendar_problem: None,
            events: Vec::new(),
            events_from: today(),
            looked: Instant::now(),
            turn: Instant::now(),
            ctx: ctx.clone(),
            draft: None,
            linger: Vec::new(),
            message,
        }
    }

    /// Take up new settings. `false` if the data folder can't be used.
    pub fn apply(&mut self, settings: Settings, ctx: &egui::Context) -> bool {
        self.close();
        match Store::open(&settings.data_dir()) {
            Ok(mut s) => {
                // A folder new to Organise Me gets a copy of what we have.
                if s.root != self.store.root && s.is_empty() {
                    s.copy_from(&self.store);
                }
                self.store = s;
            }
            Err(e) => {
                self.message = Some(format!("Couldn't use that folder: {e}"));
                return false;
            }
        }
        self.settings = settings;
        self.message = self.settings.save().err();
        // Drop the old sync first, so its lock is free for the new one.
        let off = Settings::default();
        self.sync = Sync::start(&off, || {});
        let (sync, feed) = services(&self.settings, ctx);
        (self.sync, self.feed) = (sync, feed);
        self.calendars.clear();
        self.events.clear();
        self.calendar_problem = None;
        self.stamp = self.store.stamp();
        true
    }

    /// Call each frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(LOOK_EVERY);
        self.sync.poll();
        // Take over syncing if whoever had it has closed.
        if self.sync.waiting_for_turn() && self.turn.elapsed() >= Duration::from_secs(5) {
            self.turn = Instant::now();
            let wake = self.ctx.clone();
            self.sync = Sync::start(&self.settings, move || wake.request_repaint());
        }
        let mut redo = self.events_from != today();
        if let Some(n) = self.feed.latest() {
            self.calendars = n.calendars;
            self.calendar_problem = n.problem;
            redo = true;
        }
        if redo {
            self.events_from = today();
            let to = today() + Days::new(366);
            self.events = self
                .calendars
                .iter()
                .flat_map(|c| c.occurrences(today(), to))
                .collect();
            self.events
                .sort_by(|a, b| (a.date, a.time, &a.title).cmp(&(b.date, b.time, &b.title)));
        }
        if self
            .draft
            .as_ref()
            .and_then(|d| d.changed)
            .is_some_and(|t| t.elapsed() >= SAVE_AFTER)
        {
            self.flush();
        }
        if self.looked.elapsed() >= LOOK_EVERY {
            self.looked = Instant::now();
            let stamp = self.store.stamp();
            if stamp != self.stamp {
                self.stamp = stamp;
                self.store.load();
                // Show what arrived, unless there's typing not yet saved.
                if let Some(d) = self.draft.as_mut().filter(|d| d.changed.is_none()) {
                    match self.store.todos.get(&d.todo.id) {
                        Some(t) => d.todo = t.clone(),
                        None => self.draft = None,
                    }
                }
            }
        }
    }

    pub fn flush(&mut self) {
        if let Some(d) = self.draft.as_mut() {
            if d.changed.take().is_some() {
                self.store.put_todo(d.todo.clone());
            }
        }
    }

    /// Finish editing. A to-do left empty is thrown away.
    pub fn close(&mut self) {
        self.flush();
        if let Some(d) = self.draft.take() {
            if blank(&d.todo) {
                self.store.remove_todo(&d.todo.id);
            }
        }
    }

    pub fn open(&mut self, id: &str) {
        self.close();
        self.draft = self.store.todos.get(id).map(|t| Draft {
            todo: t.clone(),
            changed: None,
            focus: true,
        });
    }

    /// Start a new to-do and open it.
    pub fn add(&mut self, fill: impl FnOnce(&mut Todo)) {
        self.close();
        let mut t = self.store.new_todo();
        fill(&mut t);
        let id = t.id.clone();
        self.store.put_todo(t);
        self.linger.push(id.clone());
        self.open(&id);
    }

    pub fn set_done(&mut self, id: &str, done: bool) {
        self.flush();
        self.store.set_done(id, done, today());
        self.linger.push(id.to_string());
        if let Some(d) = self.draft.as_mut().filter(|d| d.todo.id == id) {
            d.todo = self.store.todos[id].clone();
        }
    }
}

fn services(settings: &Settings, ctx: &egui::Context) -> (Sync, Feed) {
    let (a, b) = (ctx.clone(), ctx.clone());
    (
        Sync::start(settings, move || a.request_repaint()),
        Feed::start(settings.calendars.clone(), move || b.request_repaint()),
    )
}
