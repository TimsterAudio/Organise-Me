//! Events from an iCalendar file, such as the private address Google Calendar
//! gives for each calendar. Read only.

use std::collections::HashSet;
use std::str::FromStr;

use chrono::{DateTime, Days, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use rrule::RRuleSet;

/// The zone a time was written in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Zone {
    Utc,
    Named(Tz),
    /// Whatever zone the computer is in.
    Floating,
}

#[derive(Clone, Copy, Debug)]
struct Stamp {
    at: NaiveDateTime,
    all_day: bool,
    zone: Zone,
}

#[derive(Clone, Debug)]
struct Event {
    uid: String,
    title: String,
    location: String,
    start: Stamp,
    length: Duration,
    rrule: Option<String>,
    except: Vec<NaiveDateTime>,
    /// For a changed instance of a repeating event: which one it replaces.
    replaces: Option<NaiveDateTime>,
    cancelled: bool,
}

/// An event on one day, in the computer's own time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    pub date: NaiveDate,
    /// `None` for all day, or a later day of a long event.
    pub time: Option<NaiveTime>,
    pub title: String,
    pub location: String,
}

/// A calendar's events, ready to be asked about any stretch of days.
#[derive(Clone, Debug, Default)]
pub struct Calendar {
    events: Vec<Event>,
}

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        match (line.strip_prefix([' ', '\t']), out.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => out.push(line.trim_end().to_string()),
        }
    }
    out
}

/// `NAME;PARAM=x:value` to its parts. A colon inside quotes is part of a
/// parameter.
fn split(line: &str) -> Option<(&str, &str, &str)> {
    let mut quoted = false;
    let colon = line.char_indices().find_map(|(i, c)| {
        quoted ^= c == '"';
        (c == ':' && !quoted).then_some(i)
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some((name, params, value))
}

fn text(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn stamp(params: &str, value: &str) -> Option<Stamp> {
    let value = value.trim();
    if value.len() == 8 {
        let d = NaiveDate::parse_from_str(value, "%Y%m%d").ok()?;
        return Some(Stamp {
            at: d.and_time(NaiveTime::MIN),
            all_day: true,
            zone: Zone::Floating,
        });
    }
    let (value, utc) = match value.strip_suffix('Z') {
        Some(v) => (v, true),
        None => (value, false),
    };
    let at = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok()?;
    let zone = if utc {
        Zone::Utc
    } else {
        params
            .split(';')
            .find_map(|p| p.strip_prefix("TZID="))
            .and_then(|z| Tz::from_str(z.trim_matches('"')).ok())
            .map_or(Zone::Floating, Zone::Named)
    };
    Some(Stamp {
        at,
        all_day: false,
        zone,
    })
}

/// `P1DT2H30M` and the like.
fn duration(v: &str) -> Option<Duration> {
    let mut total = Duration::zero();
    let mut n = 0i64;
    for c in v.trim().trim_start_matches(['+', 'P']).chars() {
        match c {
            '0'..='9' => n = n.checked_mul(10)? + i64::from(c as u8 - b'0'),
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let part = match c {
                    'W' => Duration::try_weeks(n),
                    'D' => Duration::try_days(n),
                    'H' => Duration::try_hours(n),
                    'M' => Duration::try_minutes(n),
                    _ => Duration::try_seconds(n),
                }?;
                total = total.checked_add(&part)?;
                n = 0;
            }
            'T' => {}
            _ => return None,
        }
    }
    Some(total)
}

/// `wall` in `zone` to the moment it names, then to the clock in `to`.
fn convert<Z: TimeZone>(wall: NaiveDateTime, zone: Zone, to: &Z) -> NaiveDateTime {
    fn from<Y: TimeZone>(wall: NaiveDateTime, y: &Y) -> Option<DateTime<Utc>> {
        // A time skipped by daylight saving moves on an hour.
        y.from_local_datetime(&wall)
            .earliest()
            .or_else(|| {
                y.from_local_datetime(&(wall + Duration::hours(1)))
                    .earliest()
            })
            .map(|d| d.with_timezone(&Utc))
    }
    let moment = match zone {
        Zone::Utc => Some(wall.and_utc()),
        Zone::Named(tz) => from(wall, &tz),
        Zone::Floating => return wall,
    };
    moment.map_or(wall, |m| m.with_timezone(to).naive_local())
}

impl Calendar {
    pub fn parse(ics: &str) -> Calendar {
        let mut events = Vec::new();
        let mut current: Option<Vec<String>> = None;
        // Alarms and the like inside an event have their own fields.
        let mut inner = 0;
        for line in unfold(ics) {
            match line.as_str() {
                "BEGIN:VEVENT" => current = Some(Vec::new()),
                "END:VEVENT" => events.extend(current.take().and_then(|l| event(&l))),
                l if current.is_some() && l.starts_with("BEGIN:") => inner += 1,
                l if current.is_some() && l.starts_with("END:") => inner -= 1,
                _ => {
                    if let (Some(c), 0) = (&mut current, inner) {
                        c.push(line);
                    }
                }
            }
        }
        Calendar { events }
    }

    /// Every event on the days `from..=to`, by day and time, as seen on a
    /// clock in `zone`.
    pub fn occurrences_in<Z: TimeZone>(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        zone: &Z,
    ) -> Vec<Occurrence> {
        let replaced: HashSet<(&str, NaiveDateTime)> = self
            .events
            .iter()
            .filter_map(|e| Some((e.uid.as_str(), e.replaces?)))
            .collect();
        let mut out = Vec::new();
        for e in self.events.iter().filter(|e| !e.cancelled) {
            for start in starts(e, from, to) {
                if e.replaces.is_none() && replaced.contains(&(e.uid.as_str(), start)) {
                    continue;
                }
                spread(e, start, from, to, zone, &mut out);
            }
        }
        out.sort_by(|a, b| (a.date, a.time, &a.title).cmp(&(b.date, b.time, &b.title)));
        out
    }

    pub fn occurrences(&self, from: NaiveDate, to: NaiveDate) -> Vec<Occurrence> {
        self.occurrences_in(from, to, &Local)
    }
}

fn event(lines: &[String]) -> Option<Event> {
    let (mut start, mut end, mut long) = (None, None, None);
    let (mut uid, mut title, mut location) = (String::new(), String::new(), String::new());
    let (mut rrule, mut except, mut replaces, mut cancelled) = (None, Vec::new(), None, false);
    for line in lines {
        let Some((name, params, value)) = split(line) else {
            continue;
        };
        match name {
            "UID" => uid = value.to_string(),
            "SUMMARY" => title = text(value),
            "LOCATION" => location = text(value),
            "DTSTART" => start = stamp(params, value),
            "DTEND" => end = stamp(params, value),
            "DURATION" => long = duration(value),
            "RRULE" => rrule = Some(value.to_string()),
            "EXDATE" => except.extend(
                value
                    .split(',')
                    .filter_map(|v| stamp(params, v))
                    .map(|s| s.at),
            ),
            "RECURRENCE-ID" => replaces = stamp(params, value).map(|s| s.at),
            "STATUS" => cancelled = value == "CANCELLED",
            _ => {}
        }
    }
    let start = start?;
    let length = end
        .map(|e| {
            // An end written in another zone, put on the start's clock.
            let at = match (e.zone, start.zone) {
                (a, b) if a == b => e.at,
                (Zone::Utc, Zone::Named(tz)) => e.at.and_utc().with_timezone(&tz).naive_local(),
                _ => e.at,
            };
            at - start.at
        })
        .or(long)
        .unwrap_or_else(|| Duration::days(i64::from(start.all_day)))
        .max(Duration::zero());
    Some(Event {
        uid,
        title,
        location,
        start,
        length,
        rrule,
        except,
        replaces,
        cancelled,
    })
}

/// The wall-clock starts, in the event's own zone, that could touch the days.
fn starts(e: &Event, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDateTime> {
    let Some(rule) = &e.rrule else {
        return vec![e.start.at];
    };
    // Expand on the wall clock (as if UTC), so 9 am stays 9 am across
    // daylight saving.
    let rule: Vec<String> = rule
        .split(';')
        .map(|part| match part.strip_prefix("UNTIL=") {
            Some(v) => {
                let until = stamp("", v).map(|s| match (s.zone, e.start.zone) {
                    (Zone::Utc, Zone::Named(tz)) => s.at.and_utc().with_timezone(&tz).naive_local(),
                    _ if s.all_day => s.at + Duration::seconds(86_399),
                    _ => s.at,
                });
                match until {
                    Some(u) => format!("UNTIL={}Z", u.format("%Y%m%dT%H%M%S")),
                    None => part.to_string(),
                }
            }
            None => part.to_string(),
        })
        .collect();
    let set = format!(
        "DTSTART:{}Z\nRRULE:{}",
        e.start.at.format("%Y%m%dT%H%M%S"),
        rule.join(";")
    );
    let Ok(set) = RRuleSet::from_str(&set) else {
        // A rule we can't follow still shows its first day.
        return vec![e.start.at];
    };
    // A day or two either side covers zone differences.
    let slack = e.length + Duration::days(2);
    let lo = (from.and_time(NaiveTime::MIN) - slack).and_utc();
    let hi = (to.and_time(NaiveTime::MIN) + Duration::days(3)).and_utc();
    set.after(lo.with_timezone(&rrule::Tz::UTC))
        .before(hi.with_timezone(&rrule::Tz::UTC))
        .all(2000)
        .dates
        .into_iter()
        .map(|d| d.naive_utc())
        .filter(|d| !e.except.contains(d))
        .collect()
}

fn spread<Z: TimeZone>(
    e: &Event,
    start: NaiveDateTime,
    from: NaiveDate,
    to: NaiveDate,
    zone: &Z,
    out: &mut Vec<Occurrence>,
) {
    let end = start + e.length;
    let (begin, end) = if e.start.all_day {
        (start, end)
    } else {
        (
            convert(start, e.start.zone, zone),
            convert(end, e.start.zone, zone),
        )
    };
    let first = begin.date();
    // Ending at midnight doesn't reach into that day.
    let last = if end > begin {
        (end - Duration::seconds(1)).date()
    } else {
        first
    };
    let mut day = first.max(from);
    while day <= last.min(to) {
        out.push(Occurrence {
            date: day,
            time: (!e.start.all_day && day == first).then(|| begin.time()),
            title: e.title.clone(),
            location: e.location.clone(),
        });
        let Some(next) = day.checked_add_days(Days::new(1)) else {
            break;
        };
        day = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn show(ics: &str, from: NaiveDate, to: NaiveDate) -> Vec<(u32, String, String)> {
        let zone = chrono_tz::Australia::Melbourne;
        Calendar::parse(ics)
            .occurrences_in(from, to, &zone)
            .into_iter()
            .map(|o| {
                let time = o.time.map(|t| t.format("%H:%M").to_string());
                (
                    chrono::Datelike::day(&o.date),
                    time.unwrap_or_default(),
                    o.title,
                )
            })
            .collect()
    }

    fn vevent(body: &str) -> String {
        format!("BEGIN:VEVENT\r\n{body}\r\nEND:VEVENT\r\n")
    }

    #[test]
    fn single_all_day_and_utc() {
        let ics = vevent("UID:1\r\nSUMMARY:Camp\\, Otways\r\nDTSTART;VALUE=DATE:20261226\r\nDTEND;VALUE=DATE:20261228")
            + &vevent("UID:2\r\nSUMMARY:Call\r\nDTSTART:20261225T230000Z\r\nDURATION:PT1H");
        assert_eq!(
            show(&ics, day(12, 26), day(12, 31)),
            [
                (26, "".into(), "Camp, Otways".into()),
                (26, "10:00".into(), "Call".into()),
                (27, "".into(), "Camp, Otways".into()),
            ]
        );
    }

    #[test]
    fn weekly_with_an_exception_and_a_move() {
        let ics = vevent("UID:1\r\nSUMMARY:Choir\r\nDTSTART;TZID=Australia/Melbourne:20260902T193000\r\nDTEND;TZID=Australia/Melbourne:20260902T210000\r\nRRULE:FREQ=WEEKLY;UNTIL=20261021T083000Z\r\nEXDATE;TZID=Australia/Melbourne:20261007T193000\r\nBEGIN:VALARM\r\nSUMMARY:no\r\nEND:VALARM")
            + &vevent("UID:1\r\nSUMMARY:Choir (hall)\r\nRECURRENCE-ID;TZID=Australia/Melbourne:20261014T193000\r\nDTSTART;TZID=Australia/Melbourne:20261015T180000");
        // Daylight saving starts on 4 October; 7:30 stays 7:30.
        assert_eq!(
            show(&ics, day(10, 1), day(10, 31)),
            [
                (15, "18:00".into(), "Choir (hall)".into()),
                (21, "19:30".into(), "Choir".into()),
            ]
        );
        assert_eq!(show(&ics, day(9, 30), day(9, 30)).len(), 1);
    }

    #[test]
    fn yearly_all_day_and_cancelled() {
        let ics =
            vevent("UID:1\r\nSUMMARY:Birthday\r\nDTSTART;VALUE=DATE:20001231\r\nRRULE:FREQ=YEARLY")
                + &vevent(
                    "UID:2\r\nSUMMARY:Off\r\nSTATUS:CANCELLED\r\nDTSTART;VALUE=DATE:20261231",
                );
        assert_eq!(
            show(&ics, day(12, 31), day(12, 31)),
            [(31, "".into(), "Birthday".into())]
        );
    }
}
