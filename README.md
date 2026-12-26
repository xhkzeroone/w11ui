# w11ui

Windows 11 style UI toolkit for egui/eframe apps on Linux (KDE Plasma first, Wayland).

- `style`: Fluent-ish style, system fonts, KDE accent colour.
- `icons`: hand-drawn vector icons (no emoji font or icon theme needed).
- `chrome`: client-side window frame: title bar, caption buttons, edge resize, dialog windows.
- `tabs`: tab strip inside the title bar.
- `dbusmenu`, `appmenu`: Plasma global menu (DBusMenu + KWin appmenu).
- `ctxmenu`: Windows 11 context menus.
- `dnd`: Wayland drag and drop: files with other apps, tabs between windows.
- `tabdrag`: Chrome-style tab tear-off and merge between windows of the same app.
- `xdg`: MIME types, installed applications, "Open with", icon theme.
- `textinput`: input methods over text-input-v3 with surrounding text.
- `i18n`: language selection on top of `rust-i18n`.

Used by [fexplorer](https://github.com/xhkzeroone/fexplorer) (File Explorer and Notepad).

## Usage

```toml
[dependencies]
w11ui = { git = "https://github.com/xhkzeroone/w11ui" }
```

## License

Copyright (C) 2026 hong.kim

This program is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. See [LICENSE](LICENSE).
