//! Fetching the calendars, off the window's thread. The last good copy of
//! each is kept, for when there's no internet.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use organise_core::calendar::Calendar;

use crate::settings;

const EVERY: Duration = Duration::from_secs(15 * 60);

pub struct News {
    pub calendars: Vec<Calendar>,
    pub problem: Option<String>,
}

pub struct Feed {
    now: Sender<()>,
    news: Receiver<News>,
}

fn fetch(url: &str) -> Result<String, String> {
    let url = url.trim();
    let url = match url.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    };
    // Errors never repeat the address: it's as good as a password.
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("a calendar address should start with https://".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut reply = agent.get(&url).call().map_err(|e| match e {
        ureq::Error::StatusCode(c) => format!("the calendar's address answered with error {c}"),
        _ => "couldn't reach the calendar".to_string(),
    })?;
    let text = reply
        .body_mut()
        .with_config()
        .limit(20 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| "couldn't read the calendar".to_string())?;
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("that address didn't give a calendar (use the iCal address)".into());
    }
    Ok(text)
}

impl Feed {
    pub fn start(urls: Vec<String>, wake: impl Fn() + Send + 'static) -> Feed {
        let (now, asked) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        std::thread::spawn(move || {
            let cache = |url: &str| {
                let mut h = DefaultHasher::new();
                url.hash(&mut h);
                settings::home().join(format!("calendar-{:016x}.ics", h.finish()))
            };
            let kept: Vec<Calendar> = urls
                .iter()
                .filter_map(|u| std::fs::read_to_string(cache(u)).ok())
                .map(|t| Calendar::parse(&t))
                .collect();
            let _ = tell.send(News {
                calendars: kept,
                problem: None,
            });
            loop {
                let mut calendars = Vec::new();
                let mut problem = None;
                for url in &urls {
                    let text = match fetch(url) {
                        Ok(t) => {
                            let _ = settings::write_private(&cache(url), t.as_bytes());
                            Some(t)
                        }
                        Err(e) => {
                            problem = Some(format!("Calendar not updated: {e}"));
                            std::fs::read_to_string(cache(url)).ok()
                        }
                    };
                    calendars.extend(text.map(|t| Calendar::parse(&t)));
                }
                if tell.send(News { calendars, problem }).is_err() {
                    return;
                }
                wake();
                match asked.recv_timeout(EVERY) {
                    Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Feed { now, news }
    }

    pub fn refresh(&self) {
        let _ = self.now.send(());
    }

    pub fn latest(&self) -> Option<News> {
        self.news.try_iter().last()
    }
}
