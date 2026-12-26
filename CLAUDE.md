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
