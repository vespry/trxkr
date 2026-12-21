#![windows_subsystem = "windows"]
mod dashboard;
mod desktop;
mod game;
mod theme;
mod tray;
use rusqlite::{params, Connection};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

use labels::Labels;
use std::{collections::BTreeMap, sync::LazyLock};

mod labels;
mod process;
mod startup;
static LABELS: LazyLock<Mutex<Labels>> = LazyLock::new(|| Mutex::new(Labels::default()));
static LAST: Mutex<Option<(String, String)>> = Mutex::new(None);
static TOTALS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
static RUN: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
static SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn workers(db: Connection) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        if RUN.load(SeqCst) {
            if let Some((app, label)) = process::foreground() {
                if !RUN.load(SeqCst) {
                    continue;
                }
                let _ = db.execute(
                    "INSERT OR REPLACE INTO activity(stamp,app,label) VALUES(?1,?2,?3)",
                    params![now(), app.name.to_ascii_lowercase(), label],
                );
                SESSION.fetch_add(5, SeqCst);
                *TOTALS
                    .lock()
                    .unwrap()
                    .entry(app.instance.clone())
                    .or_default() += 5;
                *LAST.lock().unwrap() = Some((app.instance, label));
            } else {
                *LAST.lock().unwrap() = None;
            }
        }
    });
}

// Recheck PID and
// creation time in case the chosen window closed while its label was edited.
fn edit(
    db: &Connection,
    id: &str,
    label: &str,
    saved: bool,
    clear: bool,
) -> Result<(), &'static str> {
    let label = label.trim();
    if !clear && !labels::valid(label) {
        return Err("Use 1–64 characters without slashes or an .exe suffix");
    }

    let key = if let Some(name) = id.strip_prefix("saved:") {
        if !saved || !LABELS.lock().unwrap().saved.contains_key(name) {
            return Err("Select a saved label");
        }
        name.to_owned()
    } else {
        let app = id
            .split(':')
            .next()
            .and_then(|s| s.parse().ok())
            .and_then(process::inspect)
            .filter(|a| a.instance == id)
            .ok_or("Process closed. Refresh the list.")?;
        app.name.to_lowercase()
    };
    if saved {
        let result = if clear {
            db.execute("DELETE FROM labels WHERE name=?", [&key])
        } else {
            db.execute(
                "INSERT OR REPLACE INTO labels(name,label) VALUES(?,?)",
                params![key, label],
            )
        };
        result.map_err(|_| "Could not update local storage")?;
    }
    let mut state = LABELS.lock().unwrap();
    if saved {
        if clear {
            state.saved.remove(&key);
        } else {
            state.saved.insert(key, label.to_owned());
            state.runs.remove(id);
        }
    } else if clear {
        state.runs.remove(id);
    } else {
        state.runs.insert(id.to_owned(), label.to_owned());
    }
    Ok(())
}

fn start_tracking() {
    RUN.store(true, SeqCst);
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let name: Vec<_> = "Local\\RatcatTrxkr\0".encode_utf16().collect();
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        message(
            "TRXKR",
            "TRXKR is already running. Open it from the system tray.",
        );
        return Ok(());
    }
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing app data directory")?);
    let dir = base.join("TRXKR");
    let legacy = base.join("Persxnl");
    if !dir.exists() && legacy.exists() {
        let _ = std::fs::rename(&legacy, &dir);
    }
    let dir = if dir.exists() || !legacy.exists() {
        dir
    } else {
        legacy
    };
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("activity.db");
    let db = Connection::open(&path)?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL;
      CREATE TABLE IF NOT EXISTS labels(name TEXT PRIMARY KEY,label TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS activity(stamp INTEGER PRIMARY KEY,app TEXT NOT NULL,label TEXT NOT NULL);
      CREATE INDEX IF NOT EXISTS activity_stamp ON activity(stamp);
      CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    LABELS.lock().unwrap().saved = db
        .prepare("SELECT name,label FROM labels")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    workers(Connection::open(&path)?);
    let startup_launch = std::env::args().any(|arg| arg.eq_ignore_ascii_case("--startup"));
    if startup_launch {
        start_tracking();
    }
    desktop::show(db, startup_launch)
}

fn message(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            MB_OK,
        );
    }
}
fn main() {
    if let Err(e) = run() {
        message("TRXKR", &format!("Cannot start the tracker.\n{e}"));
    }
}
