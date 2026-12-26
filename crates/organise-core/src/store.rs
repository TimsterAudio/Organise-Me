//! The data folder: `todos/`, `projects/` and `areas/`, one JSON file each,
//! so two computers rarely change the same file. When they do, the sync keeps
//! both copies (`name (conflict from HOST).json`), and `load` keeps the newer
//! one and puts the other in the Trash, so nothing is lost.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{de::DeserializeOwned, Serialize};

use crate::model::{new_id, Area, Project, Todo, When};

/// Marks a folder as holding Organise Me's data.
pub const MARKER: &str = "organise-me.json";

pub trait Record: Serialize + DeserializeOwned + Clone + PartialEq {
    const DIR: &'static str;
    fn id(&self) -> &str;
    fn set_id(&mut self, id: String);
    fn modified(&self) -> DateTime<Utc>;
    fn set_modified(&mut self, t: DateTime<Utc>);
    /// Put this losing version of a conflict in the Trash.
    fn set_aside(&mut self);
}

macro_rules! record {
    ($t:ty, $dir:literal) => {
        impl Record for $t {
            const DIR: &'static str = $dir;
            fn id(&self) -> &str {
                &self.id
            }
            fn set_id(&mut self, id: String) {
                self.id = id;
            }
            fn modified(&self) -> DateTime<Utc> {
                self.modified
            }
            fn set_modified(&mut self, t: DateTime<Utc>) {
                self.modified = t;
            }
            fn set_aside(&mut self) {
                self.trashed = true;
            }
        }
    };
}
record!(Todo, "todos");
record!(Project, "projects");
record!(Area, "areas");

pub struct Store {
    pub root: PathBuf,
    pub todos: BTreeMap<String, Todo>,
    pub projects: BTreeMap<String, Project>,
    pub areas: BTreeMap<String, Area>,
    /// Files that couldn't be read or written, in plain words.
    pub problems: Vec<String>,
}

/// Write beside, then rename, so nobody sees half a file. The sync leaves
/// `.odsync-tmp` files alone.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("json.odsync-tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

fn write_record<T: Record>(root: &Path, r: &T) -> io::Result<()> {
    let dir = root.join(T::DIR);
    fs::create_dir_all(&dir)?;
    let bytes = serde_json::to_vec_pretty(r).map_err(io::Error::other)?;
    write_atomic(&dir.join(format!("{}.json", r.id())), &bytes)
}

fn read_dir<T: Record>(root: &Path, problems: &mut Vec<String>) -> BTreeMap<String, T> {
    let mut out: BTreeMap<String, T> = BTreeMap::new();
    let mut conflicts = Vec::new();
    let Ok(entries) = fs::read_dir(root.join(T::DIR)) else {
        return out;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let read = fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<T>(&b).map_err(|e| e.to_string()));
        match read {
            Ok(mut r) => {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                if let Some((id, _)) = name.split_once(" (conflict from ") {
                    r.set_id(id.to_string());
                    conflicts.push((path.clone(), r));
                } else {
                    r.set_id(name.into_owned());
                    out.insert(r.id().to_string(), r);
                }
            }
            // Perhaps half copied: leave it and try again next time.
            Err(e) => problems.push(format!("Couldn't read {}: {e}", path.display())),
        }
    }
    conflicts.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, other) in conflicts {
        if let Err(e) = settle(root, &mut out, other) {
            problems.push(format!("Couldn't sort out {}: {e}", path.display()));
        } else if let Err(e) = fs::remove_file(&path) {
            problems.push(format!("Couldn't remove {}: {e}", path.display()));
        }
    }
    out
}

/// Keep the newer of two versions; the older goes to the Trash. Its id comes
/// from its own date, so two computers settling the same clash agree.
fn settle<T: Record>(root: &Path, out: &mut BTreeMap<String, T>, other: T) -> io::Result<()> {
    let id = other.id().to_string();
    let Some(mine) = out.get(&id).cloned() else {
        write_record(root, &other)?;
        out.insert(id, other);
        return Ok(());
    };
    let mut same = other.clone();
    same.set_modified(mine.modified());
    if same == mine {
        return Ok(());
    }
    let (keep, mut lose) = if other.modified() > mine.modified() {
        (other, mine)
    } else {
        (mine, other)
    };
    lose.set_id(format!("{id}-other-{}", lose.modified().timestamp_millis()));
    lose.set_aside();
    write_record(root, &lose)?;
    write_record(root, &keep)?;
    out.insert(lose.id().to_string(), lose);
    out.insert(id, keep);
    Ok(())
}

impl Store {
    pub fn open(root: &Path) -> io::Result<Store> {
        fs::create_dir_all(root)?;
        let marker = root.join(MARKER);
        if !marker.exists() {
            write_atomic(&marker, b"{ \"format\": 1 }\n")?;
        }
        let mut s = Store {
            root: root.into(),
            todos: BTreeMap::new(),
            projects: BTreeMap::new(),
            areas: BTreeMap::new(),
            problems: Vec::new(),
        };
        s.load();
        Ok(s)
    }

    pub fn is_empty(&self) -> bool {
        self.todos.is_empty() && self.projects.is_empty() && self.areas.is_empty()
    }

    /// Copy everything in `other` into this folder.
    pub fn copy_from(&mut self, other: &Store) {
        other.todos.values().for_each(|t| self.put_todo(t.clone()));
        let projects = other.projects.values();
        projects.for_each(|p| self.put_project(p.clone()));
        other.areas.values().for_each(|a| self.put_area(a.clone()));
    }

    pub fn load(&mut self) {
        self.problems.clear();
        self.todos = read_dir(&self.root, &mut self.problems);
        self.projects = read_dir(&self.root, &mut self.problems);
        self.areas = read_dir(&self.root, &mut self.problems);
    }

    /// Changes when any data file does, to notice another computer's edits.
    pub fn stamp(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut all = 0u64;
        for dir in [Todo::DIR, Project::DIR, Area::DIR] {
            let Ok(entries) = fs::read_dir(self.root.join(dir)) else {
                continue;
            };
            for e in entries.flatten() {
                let mut h = DefaultHasher::new();
                e.file_name().hash(&mut h);
                if let Ok(m) = e.metadata() {
                    m.len().hash(&mut h);
                    m.modified().ok().hash(&mut h);
                }
                all = all.wrapping_add(h.finish());
            }
        }
        all
    }

    fn save<T: Record>(root: &Path, map: &mut BTreeMap<String, T>, mut r: T) -> Option<String> {
        r.set_modified(Utc::now());
        let failed = write_record(root, &r)
            .err()
            .map(|e| format!("Couldn't save: {e}"));
        map.insert(r.id().to_string(), r);
        failed
    }

    pub fn put_todo(&mut self, t: Todo) {
        let p = Self::save(&self.root, &mut self.todos, t);
        self.problems.extend(p);
    }

    pub fn put_project(&mut self, p: Project) {
        let e = Self::save(&self.root, &mut self.projects, p);
        self.problems.extend(e);
    }

    pub fn put_area(&mut self, a: Area) {
        let e = Self::save(&self.root, &mut self.areas, a);
        self.problems.extend(e);
    }

    /// Change one to-do and save it, if it's there.
    pub fn edit(&mut self, id: &str, f: impl FnOnce(&mut Todo)) {
        if let Some(mut t) = self.todos.get(id).cloned() {
            f(&mut t);
            self.put_todo(t);
        }
    }

    /// Tick a to-do off, or back on. Ticking a repeating one makes the next.
    pub fn set_done(&mut self, id: &str, done: bool, today: NaiveDate) {
        let Some(mut t) = self.todos.get(id).cloned() else {
            return;
        };
        if done == t.done.is_some() {
            return;
        }
        t.done = done.then(Utc::now);
        if let (true, Some(repeat)) = (done, t.repeat) {
            let due = match t.when {
                When::On(d) => d,
                _ => t.deadline.unwrap_or(today),
            };
            if let Some(next) = repeat.next(due, today) {
                let mut n = t.clone();
                // The same id on every computer, so two ticks make one copy.
                let base = t.id.split("-r").next().unwrap_or(&t.id);
                n.id = format!("{base}-r{}", next.format("%Y%m%d"));
                n.done = None;
                n.when = When::On(next);
                n.deadline = t.deadline.map(|d| d + (next - due));
                n.checklist.iter_mut().for_each(|c| c.done = false);
                if !self.todos.contains_key(&n.id) {
                    self.put_todo(n);
                }
                t.repeat = None;
            }
        }
        self.put_todo(t);
    }

    /// Delete one to-do's file, for one that was never filled in.
    pub fn remove_todo(&mut self, id: &str) {
        let path = self.root.join(Todo::DIR).join(format!("{id}.json"));
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                self.problems.push(format!("Couldn't delete: {e}"))
            }
            _ => {
                self.todos.remove(id);
            }
        }
    }

    /// Delete the trashed things for good.
    pub fn empty_trash(&mut self) {
        fn purge<T: Record>(
            root: &Path,
            map: &mut BTreeMap<String, T>,
            gone: Vec<String>,
            problems: &mut Vec<String>,
        ) {
            for id in gone {
                match fs::remove_file(root.join(T::DIR).join(format!("{id}.json"))) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => {
                        problems.push(format!("Couldn't delete: {e}"))
                    }
                    _ => {
                        map.remove(&id);
                    }
                }
            }
        }
        // A deleted project takes its to-dos with it.
        let binned = |t: &Todo| {
            let project = t.project.as_ref().and_then(|p| self.projects.get(p));
            t.trashed || project.is_some_and(|p| p.trashed)
        };
        let todos = self.todos.values().filter(|t| binned(t));
        let todos = todos.map(|t| t.id.clone()).collect();
        purge(&self.root, &mut self.todos, todos, &mut self.problems);
        let projects = self.projects.values().filter(|t| t.trashed);
        let projects = projects.map(|t| t.id.clone()).collect();
        purge(&self.root, &mut self.projects, projects, &mut self.problems);
        let areas = self.areas.values().filter(|t| t.trashed);
        let areas = areas.map(|t| t.id.clone()).collect();
        purge(&self.root, &mut self.areas, areas, &mut self.problems);
    }

    /// The order for something added at the bottom.
    pub fn next_order(&self) -> f64 {
        let t = self.todos.values().map(|t| t.order);
        let p = self.projects.values().map(|p| p.order);
        let a = self.areas.values().map(|a| a.order);
        t.chain(p).chain(a).fold(0.0, f64::max) + 1.0
    }

    pub fn new_todo(&self) -> Todo {
        Todo {
            id: new_id(),
            order: self.next_order(),
            ..Todo::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Repeat, Unit};

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn round_trip_keeps_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("todos")).unwrap();
        fs::write(
            dir.path().join("todos/a.json"),
            r#"{"title":"Milk","when":{"on":"2026-12-26"},"colour":"red"}"#,
        )
        .unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        assert_eq!(s.todos["a"].when, When::On(day(2026, 12, 26)));
        s.edit("a", |t| t.title = "Oat milk".into());
        s.load();
        assert_eq!(s.todos["a"].title, "Oat milk");
        assert_eq!(s.todos["a"].extra["colour"], "red");
        assert!(s.problems.is_empty());
    }

    #[test]
    fn a_conflict_keeps_the_newer_and_trashes_the_older() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("todos")).unwrap();
        let write = |name: &str, title: &str, at: &str| {
            let json = format!(r#"{{"title":"{title}","modified":"{at}"}}"#);
            fs::write(dir.path().join("todos").join(name), json).unwrap();
        };
        write("a.json", "Old", "2026-01-01T00:00:00Z");
        write("a (conflict from PC).json", "New", "2026-01-02T00:00:00Z");
        let s = Store::open(dir.path()).unwrap();
        assert_eq!(s.todos["a"].title, "New");
        let other = s.todos.values().find(|t| t.title == "Old").unwrap();
        assert!(other.trashed);
        assert!(!dir.path().join("todos/a (conflict from PC).json").exists());
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.todos.len(), 2);
    }

    #[test]
    fn ticking_a_repeating_todo_makes_the_next_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        let mut t = s.new_todo();
        t.when = When::On(day(2026, 1, 31));
        t.repeat = Some(Repeat {
            every: 1,
            unit: Unit::Month,
            after_done: false,
        });
        let id = t.id.clone();
        s.put_todo(t);
        s.set_done(&id, true, day(2026, 2, 1));
        s.set_done(&id, false, day(2026, 2, 1));
        s.set_done(&id, true, day(2026, 2, 1));
        assert_eq!(s.todos.len(), 2);
        let next = s.todos.values().find(|t| t.done.is_none()).unwrap();
        assert_eq!(next.when, When::On(day(2026, 2, 28)));
        let r = next.repeat.unwrap();
        assert_eq!(
            r.next(day(2026, 1, 31), day(2026, 3, 1)),
            Some(day(2026, 3, 31))
        );
    }

    #[test]
    fn emptying_a_deleted_project_takes_its_todos() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        s.put_project(Project {
            id: "p".into(),
            trashed: true,
            ..Default::default()
        });
        let mut t = s.new_todo();
        t.project = Some("p".into());
        s.put_todo(t);
        s.empty_trash();
        s.load();
        assert!(s.is_empty());
    }

    #[test]
    fn empty_trash_deletes_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        let mut t = s.new_todo();
        t.trashed = true;
        let id = t.id.clone();
        s.put_todo(t);
        s.empty_trash();
        s.load();
        assert!(!s.todos.contains_key(&id));
        assert!(dir.path().join(MARKER).exists());
    }
}
