# w11ui

Windows 11 style UI toolkit for egui/eframe apps on Linux (KDE Plasma first, Wayland).

![Title bar: tabs (`tabs`) and caption buttons that follow the KDE decoration (`chrome`)](docs/screenshots/title-bar.png)

| Windows 11 context menu (`ctxmenu`, `xdg` "Open with") | Apps built on w11ui |
|---|---|
| ![Context menu with the icon bar and the Open with submenu](docs/screenshots/context-menu.png) | ![fexplorer](docs/screenshots/fexplorer.png) ![Notepad](docs/screenshots/notepad.png) |

- `style`: Fluent-ish style, system fonts, KDE accent colour.
- `icons`: hand-drawn vector icons (no emoji font or icon theme needed).
- `chrome`: client-side window frame: title bar, caption buttons, edge resize, dialog windows.
- `tabs`: tab strip inside the title bar.
- `dbusmenu`, `appmenu`: Plasma global menu (DBusMenu + KWin appmenu).
- `ctxmenu`: Windows 11 context menus.
- `dnd`: Wayland drag and drop: files with other apps, tabs between windows.
- `tabdrag`: Chrome-style tab tear-off and merge between windows of the same app.
- `xdg`: MIME types, installed applications, "Open with", icon theme.
- `filechooser`: ask for files through xdg-desktop-portal, so apps use the desktop's own dialog (any desktop); without a portal it shows `filedialog` in the app.
- `filedialog`: Windows 11 style Open / Save / Select Folder dialog (used by the `wfiledialog` portal). Remembers the last folder per app and the view options; right-click a folder to pin it to Quick access (shared with fexplorer).
- `foreign`: parent/child windows across apps (xdg-foreign export and import, Wayland).
- `textinput`: input methods over text-input-v3 with surrounding text.
- `instance`: a later run hands its files to the window already open (Unix socket) and brings that window to the front; see [Opening apps and files](docs/design/5-open.md).
- `activation`: bring a window to the front on Wayland (xdg-activation tokens); `xdg::launch` and `xdg::open_detached` pass a fresh token to the app they start.
- `tile`: live tiles: an app (or its `--tile` command, run by the dock on a schedule) writes its tile as JSON frames from a few templates, and the Start screen of wdock draws them; see [Live tiles](docs/design/6-tiles.md).
- `i18n`: language selection on top of `rust-i18n`.

Used by [fexplorer](https://github.com/xhkzeroone/fexplorer) (File Explorer) and
[notepad](https://github.com/xhkzeroone/notepad) (Notepad).

## Design language

The rules every app on w11ui follows (spacing, frame, icons, controls, per-tab state) are in [`docs/design/`](docs/design/README.md) (Vietnamese), with a checklist in [`docs/design/rules-checklist.md`](docs/design/rules-checklist.md).

## Usage

```toml
[dependencies]
w11ui = { git = "https://github.com/xhkzeroone/w11ui" }
```

## Changing w11ui from an app

Every app has its own copy of w11ui (a submodule), so several copies of this repo sit side by side.

1. **Before editing, move the app's copy to the newest w11ui**: `origin`, or a commit not pushed yet in another app's copy (`git fetch <other app>/w11ui HEAD`). Editing an old base means rebasing and building every app twice.
2. Edit **one** copy and commit there; bring the other copies to that same commit (`git fetch <that copy> HEAD && git checkout --detach <commit>`). Never copy files by hand between copies or commit the same change in several.
3. In the app, commit its own changes with the new submodule pointer.
4. Build apps one at a time, and try a shared change on one app before building the rest.

## License

Copyright (C) 2026 hong.kim

This program is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. See [LICENSE](LICENSE).
