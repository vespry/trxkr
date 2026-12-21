# TRXKR

**Version:** 0.2.0  
**Platform:** Windows x64

TRXKR is a privacy-focused, lightweight local activity tracker for Windows. It samples the foreground application every five seconds and turns that history into a local telemetry dashboard. No network connection or account is required.

---

## Features

- Tracks foreground application activity every 5 seconds
- Local dashboard with activity history:
  - Today's stats, category breakdown, 12-week activity chart
  - Category swimlanes and consistency heatmap
  - Searchable/sortable app leaderboard (7-day or 30-day range)
  - Live foreground session and weekly comparison
- Custom process labels (current run or always)
- Automatic detection for Minecraft / RLCraft variants
- Tray icon: close minimizes to tray, right-click for Open / Exit
- Optional launch at Windows startup (starts hidden in the tray, tracking active)
- Four built-in themes: Emerald, Ocean, Amethyst, Ember
- All history stays local in SQLite; no keystrokes, arguments, or window captions are stored
- No WebView2 or companion DLL dependencies
- Built with Rust using egui and OpenGL

---

## Usage

1. Run `TRXKR.exe`.
2. On the Dashboard, press **Start tracking** (or enable **Launch at Windows startup** in Settings to start tracking automatically at login).
3. Open the gear icon (Settings) to:
   - Choose a theme.
   - Enable/disable launch at Windows startup.
   - Manage process labels in the Running / Saved lists.
4. Use the top bar to switch between Dashboard and Settings, send the app to the system tray, or fully exit.

### Labeling

- **This run** applies a label only to the current process instance.
- **Always** applies the label to every future process with that executable name.
- Labels are saved in the local SQLite database.
- Manual labels take priority over automatic game detection.
- Search processes by name, label, or PID.

### Tray & Exit

- Clicking the window close button (`X`) minimizes TRXKR to the system tray.
- Left-click the tray icon (or choose **Open**) to restore the window.
- Right-click the tray icon and choose **Exit**, or use the **Exit** button in the app, to fully quit.
- Pausing stops new samples; existing history remains.

---

## Data & Privacy

- All data is stored locally in SQLite at `%LOCALAPPDATA%\TRXKR\activity.db` (WAL mode).
- Only executable names, timestamps, and user labels are stored.
- Nothing is uploaded; there is no account or server sync.
- To clear history, exit TRXKR and delete `activity.db` (plus `-wal` / `-shm`) from `%LOCALAPPDATA%\TRXKR`.
- Saved settings (theme) live in the same database.
- The app is single-instance per user session.

---

## Building from Source

1. Install [Rust (stable)](https://www.rust-lang.org/tools/install) with the MSVC C++ build tools.
2. Clone this repository and open a terminal in the project directory.
3. Build the release executable:

   ```sh
   cargo build --locked --release
   ```

   The binary will be at `target/release/TRXKR.exe`.
4. Run tests:

   ```sh
   cargo test --locked
   ```

---

## License

MIT
