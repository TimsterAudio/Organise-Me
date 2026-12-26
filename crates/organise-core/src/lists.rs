//! Which to-dos belong on which list.

use chrono::NaiveDate;

use crate::model::{Todo, When};
use crate::store::Store;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum List {
    Inbox,
    Today,
    Upcoming,
    Anytime,
    Someday,
    Logbook,
    Trash,
    Project(String),
    Area(String),
}

impl List {
    pub fn name(&self, s: &Store) -> String {
        let named = |t: Option<&String>| match t {
            Some(t) if !t.trim().is_empty() => t.clone(),
            _ => "Untitled".into(),
        };
        match self {
            List::Inbox => "Inbox".into(),
            List::Today => "Today".into(),
            List::Upcoming => "Upcoming".into(),
            List::Anytime => "Anytime".into(),
            List::Someday => "Someday".into(),
            List::Logbook => "Logbook".into(),
            List::Trash => "Trash".into(),
            List::Project(id) => named(s.projects.get(id).map(|p| &p.title)),
            List::Area(id) => named(s.areas.get(id).map(|a| &a.title)),
        }
    }

    /// A to-do added while this list is showing starts here.
    pub fn place(&self, t: &mut Todo, today: NaiveDate) {
        match self {
            List::Today => t.when = When::On(today),
            List::Upcoming => t.when = When::On(today.succ_opt().unwrap_or(today)),
            List::Anytime => t.when = When::Anytime,
            List::Someday => t.when = When::Someday,
            List::Project(id) => {
                t.project = Some(id.clone());
                t.when = When::Anytime;
            }
            List::Area(id) => {
                t.area = Some(id.clone());
                t.when = When::Anytime;
            }
            List::Inbox | List::Logbook | List::Trash => {}
        }
    }
}

/// The date that brings a to-do to Today or Upcoming: its start, or its
/// deadline if that comes first.
pub fn due(t: &Todo) -> Option<NaiveDate> {
    let start = match t.when {
        When::On(d) => Some(d),
        _ => None,
    };
    [start, t.deadline].into_iter().flatten().min()
}

/// Not trashed, and not in a trashed or finished project.
fn live(s: &Store, t: &Todo) -> bool {
    !t.trashed
        && t.project
            .as_ref()
            .and_then(|p| s.projects.get(p))
            .is_none_or(|p| !p.trashed && p.done.is_none())
}

/// Whether `t` belongs on `list`, leaving aside whether it's been ticked.
fn belongs(list: &List, t: &Todo, today: NaiveDate) -> bool {
    let unfiled = t.project.is_none() && t.area.is_none();
    let future = matches!(t.when, When::On(d) if d > today);
    match list {
        List::Inbox => t.when == When::Inbox && unfiled,
        List::Today => due(t).is_some_and(|d| d <= today),
        List::Upcoming => due(t).is_some_and(|d| d > today),
        List::Anytime => !future && t.when != When::Someday && !(t.when == When::Inbox && unfiled),
        List::Someday => t.when == When::Someday,
        List::Project(id) => t.project.as_ref() == Some(id),
        List::Area(id) => t.area.as_ref() == Some(id) && t.project.is_none(),
        List::Logbook | List::Trash => false,
    }
}

/// The to-dos on a list, in order. Those in `linger` stay although ticked,
/// so they don't vanish from under the pointer.
pub fn todos<'a>(s: &'a Store, list: &List, today: NaiveDate, linger: &[String]) -> Vec<&'a Todo> {
    let mut out: Vec<&Todo> = s
        .todos
        .values()
        .filter(|t| match list {
            List::Trash => t.trashed,
            List::Logbook => !t.trashed && t.done.is_some(),
            _ => {
                live(s, t)
                    && (t.done.is_none() || linger.contains(&t.id))
                    && belongs(list, t, today)
            }
        })
        .collect();
    out.sort_by(|a, b| {
        let by_order = a.order.total_cmp(&b.order).then_with(|| a.id.cmp(&b.id));
        match list {
            List::Logbook => b.done.cmp(&a.done),
            List::Upcoming => due(a).cmp(&due(b)).then(by_order),
            List::Today => a.evening.cmp(&b.evening).then(by_order),
            _ => by_order,
        }
    });
    out
}

/// How many to-dos are still open on a list.
pub fn count(s: &Store, list: &List, today: NaiveDate) -> usize {
    todos(s, list, today, &[]).len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;

    #[test]
    fn where_things_show() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let tomorrow = today.succ_opt().unwrap();
        let mut add = |title: &str, f: &dyn Fn(&mut Todo)| {
            let mut t = s.new_todo();
            t.title = title.into();
            f(&mut t);
            s.put_todo(t);
        };
        add("new", &|_| {});
        add("now", &|t| t.when = When::On(today));
        add("later", &|t| t.when = When::On(tomorrow));
        add("overdue", &|t| {
            t.when = When::Someday;
            t.deadline = Some(today);
        });
        add("in project", &|t| {
            t.project = Some("p".into());
            t.when = When::Anytime;
        });
        s.put_project(Project {
            id: "p".into(),
            ..Default::default()
        });
        let titles = |s: &Store, l: List| {
            todos(s, &l, today, &[])
                .iter()
                .map(|t| t.title.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(&s, List::Inbox), ["new"]);
        assert_eq!(titles(&s, List::Today), ["now", "overdue"]);
        assert_eq!(titles(&s, List::Upcoming), ["later"]);
        assert_eq!(titles(&s, List::Anytime), ["now", "in project"]);
        assert_eq!(titles(&s, List::Someday), ["overdue"]);
        assert_eq!(titles(&s, List::Project("p".into())), ["in project"]);
        let mut p = s.projects["p"].clone();
        p.trashed = true;
        s.put_project(p);
        assert_eq!(titles(&s, List::Anytime), ["now"]);
    }
}
