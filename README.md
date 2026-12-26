# Organise Me

A to-do list for Linux and Windows, working the way Things does: capture into an Inbox, decide *when*, and look at Today.

One program. No account, no server.

## What it does

- **Lists:** Inbox, Today (with This evening), Upcoming, Anytime, Someday, Logbook, Trash.
- **Areas and projects.**
- **To-dos:** notes, when, deadline, repeat, tags, checklist. Search.
- **Google Calendar:** events shown in Today and Upcoming (read only).
- **Desktop widget:** a small window showing Today, to tick off and add to.
- **Sync:** a master folder on one computer, kept in step with the others over your network, using [One_Drive_Sync](https://github.com/TimsterAudio/One_Drive_Sync).

**Status: 0.1.0, first build.** Tried on Linux with made-up data and a folder standing in for the other computer. Not yet tried on Windows, against a real Windows share, or with a real Google calendar. Keep another copy of anything you can't lose.

## Running it

```bash
cargo run --release
```

`organise-me --widget` opens just the widget. Building on Linux needs `libxkbcommon-dev libwayland-dev libgl1-mesa-dev`.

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

Drag to reorder · reminders and notifications · starting the widget at login · undo · a tray icon.

## Where things are

| | Linux | Windows |
|---|---|---|
| Settings | `~/.config/organise-me/` | `%APPDATA%\organise-me\` |
| To-dos (unless changed) | `~/.local/share/organise-me/data/` | `%APPDATA%\organise-me\data\` |
