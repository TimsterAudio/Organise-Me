//! Keeping this computer's data folder in step with the master, using the
//! One_Drive_Sync engine. Only one of the window and the widget does it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use one_drive_sync::{Event, Mode, PairConfig, PairStatus, Rules, SyncOptions, SyncService};
use organise_core::store::MARKER;

use crate::settings::{self, Settings};
use crate::shares::{MountState, Mounter};

pub struct Sync {
    /// `None` when another Organise Me process is syncing.
    service: Option<SyncService>,
    _lock: Option<fs::File>,
    mounter: Option<Mounter>,
    local: PathBuf,
    subfolder: String,
    /// The master folder, once it's reachable.
    target: Option<PathBuf>,
    /// What to say in Settings and the sidebar.
    pub status: String,
    pub failed: bool,
    started: bool,
    /// When the master was last looked for.
    looked: Option<Instant>,
    wanted: bool,
}

fn pair(local: &Path, master: &Path) -> PairConfig {
    let mut pair = PairConfig::folders(local, master, Mode::TwoWay);
    // Keep both copies of anything changed twice; the app settles them.
    pair.rules = Rules {
        rules: Vec::new(),
        ..Rules::default()
    };
    pair
}

/// A folder to be synced must be empty or already Organise Me's, so that
/// pointing at the wrong one can't pour its contents into the other.
fn check_master(folder: &Path) -> Result<(), String> {
    let entries =
        fs::read_dir(folder).map_err(|e| format!("Can't open {}: {e}", folder.display()))?;
    if folder.join(MARKER).exists() {
        return Ok(());
    }
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !["desktop.ini", "Thumbs.db", ".odsync-trash"].contains(&name.as_str()) {
            return Err(format!(
                "{} has other files in it. Choose an empty folder, or the one Organise Me uses on the other computer.",
                folder.display()
            ));
        }
    }
    Ok(())
}

impl Sync {
    pub fn start(s: &Settings, wake: impl Fn() + Send + Clone + 'static) -> Sync {
        let wanted = s.share.is_some() || !s.sync_folder.trim().is_empty();
        let lock = wanted.then(|| settings::lock("sync")).flatten();
        let mut sync = Sync {
            service: None,
            mounter: None,
            local: s.data_dir(),
            subfolder: s
                .share_subfolder
                .trim()
                .trim_matches(['/', '\\'])
                .to_string(),
            target: None,
            status: if wanted { "Waiting to sync" } else { "" }.into(),
            failed: false,
            started: false,
            looked: None,
            wanted,
            _lock: None,
        };
        if lock.is_none() {
            if wanted {
                sync.status = "Another Organise Me window is syncing".into();
            }
            return sync;
        }
        sync._lock = lock;
        sync.service = Some(SyncService::start_folders(
            settings::home().join("sync"),
            SyncOptions::default(),
            Box::new(wake.clone()),
        ));
        match &s.share {
            Some(share) => {
                if crate::shares::available() {
                    let m = Mounter::start(settings::home().join("passwords.json"), Box::new(wake));
                    m.set_shares(vec![share.clone()]);
                    sync.mounter = Some(m);
                } else {
                    sync.fail("Connecting to a share needs gio (the gvfs-backends package)".into());
                }
            }
            None => sync.target = Some(PathBuf::from(s.sync_folder.trim())),
        }
        sync
    }

    /// Syncing is set up, but another process has the job.
    pub fn waiting_for_turn(&self) -> bool {
        self.wanted && self.service.is_none()
    }

    pub fn connect(&self, key: &str, password: String) {
        if let Some(m) = &self.mounter {
            m.mount(key, (!password.is_empty()).then_some(password));
        }
    }

    fn fail(&mut self, message: String) {
        self.status = message;
        self.failed = true;
    }

    fn begin(&mut self) {
        let (Some(service), Some(target)) = (&self.service, &self.target) else {
            return;
        };
        if self.started {
            return;
        }
        if target.starts_with(&self.local) || self.local.starts_with(target) {
            self.fail(
                "The master folder and this computer's folder can't be inside each other".into(),
            );
            return;
        }
        // Nothing but Organise Me's files on this side either, or they
        // would all be copied to the master.
        if let Err(e) = check_master(&self.local).and_then(|()| check_master(target)) {
            self.fail(e);
            return;
        }
        service.set_pairs(vec![pair(&self.local, target)]);
        self.started = true;
    }

    /// Call each frame.
    pub fn poll(&mut self) {
        let events = self.mounter.as_ref().map_or_else(Vec::new, Mounter::events);
        for e in events {
            match e.state {
                MountState::Mounted(path) => {
                    let folder = path.join(&self.subfolder);
                    // The share is there, so its folder can be made.
                    if let Err(e) = fs::create_dir_all(&folder) {
                        self.fail(format!("Can't make the folder on the share: {e}"));
                        continue;
                    }
                    self.target = Some(folder);
                }
                MountState::Failed { message, .. } => {
                    self.fail(format!("Not connected: {message}"));
                }
                MountState::Mounting => self.status = "Connecting to the share".into(),
                MountState::Unknown => {}
            }
        }
        // A folder that isn't there yet is looked for again, now and then:
        // asking a share can be slow.
        let due = self
            .looked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(10));
        if !self.started && due && self.target.is_some() {
            self.looked = Some(Instant::now());
            if self.target.as_ref().is_some_and(|t| t.is_dir()) {
                self.begin();
            } else {
                self.fail("The master folder isn't reachable".into());
            }
        }
        let events = self
            .service
            .as_ref()
            .map_or_else(Vec::new, SyncService::events);
        for e in events {
            if let Event::Status { status, .. } = e {
                match status {
                    PairStatus::Done { at_ms, .. } => {
                        let at = chrono::DateTime::from_timestamp_millis(at_ms)
                            .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
                            .unwrap_or_default();
                        self.status = format!("Synced at {at}");
                        self.failed = false;
                    }
                    PairStatus::Failed(m) => self.fail(format!("Not synced: {m}")),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use one_drive_sync::FolderDrive;
    use organise_core::Store;

    /// Two computers change the same to-do between syncs: the newer change
    /// wins and the other is in the Trash, on both.
    #[test]
    fn both_computers_edit_one_todo() {
        let dir = std::env::temp_dir().join(format!("om-sync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (here, there) = (dir.join("linux"), dir.join("pc"));
        let mut master = Store::open(&there).unwrap();
        let mut t = master.new_todo();
        t.title = "Milk".into();
        let id = t.id.clone();
        master.put_todo(t);
        let mut mine = Store::open(&here).unwrap();
        let options = SyncOptions {
            settle_ms: 0,
            to_trash: false,
            ..SyncOptions::default()
        };
        let pair = pair(&here, &there);
        let mut drive = FolderDrive::new(&there);
        let mut run = || {
            let state = dir.join("state.json");
            one_drive_sync::sync(&pair, &options, &state, &mut drive, &mut |_| {}).unwrap()
        };
        run();
        mine.load();
        assert_eq!(mine.todos[&id].title, "Milk");

        master.edit(&id, |t| t.title = "Oat milk".into());
        std::thread::sleep(Duration::from_millis(20));
        mine.edit(&id, |t| t.title = "Soy milk".into());
        run();
        mine.load();
        run();
        master.load();
        for s in [&mine, &master] {
            assert!(s.problems.is_empty(), "{:?}", s.problems);
            assert_eq!(s.todos[&id].title, "Soy milk");
            let other = s.todos.values().find(|t| t.title == "Oat milk").unwrap();
            assert!(other.trashed);
            assert_eq!(s.todos.len(), 2);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_a_folder_with_other_things_in_it() {
        let dir = std::env::temp_dir().join(format!("om-master-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(check_master(&dir).is_ok());
        fs::write(dir.join("tax.pdf"), b"x").unwrap();
        assert!(check_master(&dir).is_err());
        fs::write(dir.join(MARKER), b"{}").unwrap();
        assert!(check_master(&dir).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }
}
