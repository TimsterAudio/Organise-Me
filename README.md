# Organise Me

A to-do list for Linux and Windows, working the way Things does: capture into an Inbox, decide *when*, and look at Today.

One program. No account, no server.

## What it does

- **Lists:** Inbox, Today (with This evening), Upcoming (a fortnight day by day, then Later), Anytime, Someday, Logbook, Trash.
- **Areas and projects.** Completed projects are listed in the Logbook, where you can reopen them; deleted ones in the Trash, where you can put them back.
- **To-dos:** notes, when, deadline, tags, checklist, and repeats every so many days, weeks, months or years, counted from the due date or from the day you tick it. Search covers titles, notes and tags.
- **Google Calendar:** events shown in Today and Upcoming (read only), refreshed every 15 minutes and kept for when you're offline.
- **Desktop widget:** a small window showing Today, to tick off and add to.
- **Sync:** a master folder on one computer, kept in step with the others over your network, using [One_Drive_Sync](https://github.com/TimsterAudio/One_Drive_Sync).
- **Light and dark**, or following the computer.

**Status: 0.1.0, first build.** Tried on Linux with made-up data and a folder standing in for the other computer. Windows builds but hasn't been run; nor has a real Windows share or a real Google calendar. Keep another copy of anything you can't lose.

## Getting it

Each push is built by GitHub: open **Actions**, pick the latest run of **Build**, and download `organise-me-windows-x64.exe` or `organise-me-linux-x64.tar.gz` from **Artifacts** (you need to be signed in; GitHub keeps them for a limited time). The program isn't code-signed, so Windows may warn about it.

## Running it

```bash
cargo run --release
```

`organise-me --widget` opens just the widget, as does **Open the desktop widget** in the sidebar. To run from source you need Rust. Building on Linux needs `libxkbcommon-dev libwayland-dev libgl1-mesa-dev`.

## Setting up

### The Windows PC (holds the master)

1. In **Settings**, set **Folder** to a new, empty folder, for example `OneDrive\Organise Me`. In Explorer, set that folder to **Always keep on this device**. Leave sync off.
2. Right-click the folder, **Properties → Sharing → Advanced Sharing**, share it, and give your Windows user **Change** and **Read**.

### A Linux computer

In **Settings → Sync with the master**, choose **A Windows share** and enter the PC's name, the share name, your Windows user and password. The password is kept in the system keyring. This needs `gio` (the `gvfs-backends` and `gvfs-fuse` packages; Mint has them).

It keeps its own full copy, so it works with the PC off and catches up later. Changes sync while the window or the widget is open.

If the same to-do changes on both before they sync, the newer change wins and the other goes to the Trash.

### Google Calendar

In Google Calendar on the web: the calendar's **Settings → Integrate calendar → Secret address in iCal format**. Paste it into Settings. Anyone with that address can read the calendar. Google can take a while to put changes into it.

## Keys

`Ctrl+N` new to-do · `Enter` or `Esc` close it.

## Widget notes

Drag it by its header, resize from the corner, **Pin** to keep it above other windows. Some Linux Wayland desktops don't let a program place its own window or pin it.

## Not there yet

See [ROADMAP.md](ROADMAP.md). The main gaps: drag to reorder, reminders, undo, starting the widget at login, and a tray icon.

## Where things are

| | Linux | Windows |
|---|---|---|
| Settings | `~/.config/organise-me/` | `%APPDATA%\organise-me\` |
| To-dos (unless changed) | `~/.local/share/organise-me/data/` | `%APPDATA%\organise-me\data\` |

The data folder holds `todos/`, `projects/` and `areas/`, one JSON file each, and `organise-me.json`, which marks the folder as Organise Me's.

## If something's wrong

- **"… has other files in it"**: a synced folder must be empty, or one Organise Me already uses. Both this computer's folder and the master are checked.
- **"Not connected"**: check the PC is on and the folder is shared, and the names in Settings. A refused password isn't retried, so it can't lock your Windows account: enter it again and save.
- **"Another Organise Me window is syncing"**: normal when the widget and the window are both open.
- **Calendar not updated**: use the address ending in `.ics`. The last copy fetched keeps showing.

## Checking the code

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`crates/organise-core` holds everything that doesn't need a window; `src/` is the window and the widget.
