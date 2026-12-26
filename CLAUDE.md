# Organise Me: context for Claude Code

A to-do list modelled on Things (its way of working, not its name or artwork), started 2026-12-26. The README covers what it does; read it too.

## What the owner asked for

- Linux and Windows, one program.
- Modelled on Things.
- Links to Google Calendar. Chosen: **show events only**, from the private iCal address (no Google sign-in).
- A desktop widget. Chosen: **a small floating panel**.
- **The master copy lives on the Windows PC**, synced using their One_Drive_Sync crate.

## How it's built

- Rust, eframe/egui 0.36. `crates/organise-core` has everything without a window and is unit tested.
- Look: Isobar's and Waypoint's (palette, Barlow fonts), with a Things-style layout.
- One JSON file per to-do, project and area, written by rename; unknown fields are kept.
- Sync conflicts: the engine keeps both files; `store.rs` keeps the newer and trashes the other, with an id made from its date so two computers agree.
- `one_drive_sync` is pinned to a commit, without its `onedrive` feature. `src/shares.rs` is copied from its Folder Sync app.
- The widget is a second process (`--widget`), so it outlives the window. A lock per role; whichever holds `sync.lock` syncs.
- A folder is only synced if it's empty or has `organise-me.json`.
- The calendar address is a secret: never put it in a message or log.

## Where to look

| File | What's in it |
|---|---|
| `crates/organise-core/src/model.rs` | To-do, project, area, repeats |
| `crates/organise-core/src/store.rs` | The data folder, saving, conflicts, the Trash |
| `crates/organise-core/src/lists.rs` | What shows on each list |
| `crates/organise-core/src/calendar.rs` | Reading iCal, repeating events, time zones |
| `src/app.rs`, `src/row.rs` | Sidebar, lists, the to-do card |
| `src/widget.rs` | The floating Today window |
| `src/state.rs` | What window and widget share; saving after typing; reloading |
| `src/sync.rs`, `src/shares.rs` | Sync and the Windows share |
| `src/feed.rs` | Fetching calendars |

## Conventions

- Copy: sentence case, plain words, day-first dates.
- Every stored struct has `#[serde(default)]` and keeps unknown fields; add fields, don't rename them.
- Losing a to-do is the worst outcome: trash rather than delete, and keep both when unsure.
- Update the README, CHANGELOG.md and ROADMAP.md with any change someone would notice.
- Build only roadmap items the owner has said yes to.

## Checks before pushing

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
```

For anything visible, run it under Xvfb and look, in light and dark. `ORGANISE_ME_HOME=dir` keeps settings and data in `dir`, away from real ones.

## Not verified

Windows at run time; a real SMB share through `gio`; the keyring; a real Google calendar.

## State

0.1.0, 2026-12-26, merged into `main` at the owner's request. Built in a Linux cloud session: tests pass (including a two-computer conflict run through the sync engine), clippy is clean for Linux and Windows, and GitHub Actions built both programs. Looked at under Xvfb: Today, the to-do card, the date menu, Upcoming, Settings (dark) and the widget, with made-up data.

The owner's other apps: Isobar (weather), Waypoint (holidays; its D1 is a before-you-go to-do list) and One_Drive_Sync.
