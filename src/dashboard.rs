use eframe::egui::{self, *};
use rusqlite::{params, Connection};
use std::{
    collections::{BTreeMap, HashMap},
    time::{Duration, Instant},
};

fn green() -> Color32 {
    crate::theme::accent()
}
fn panel_fill() -> Color32 {
    crate::theme::panel_bg()
}
fn border_color() -> Color32 {
    crate::theme::border()
}
fn muted_color() -> Color32 {
    crate::theme::muted()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cat {
    Dev,
    Infra,
    Web,
    Comms,
    Media,
    Gaming,
    Other,
}

impl Cat {
    const ALL: [Cat; 7] = [
        Cat::Dev,
        Cat::Infra,
        Cat::Web,
        Cat::Comms,
        Cat::Media,
        Cat::Gaming,
        Cat::Other,
    ];
    fn idx(self) -> usize {
        match self {
            Cat::Dev => 0,
            Cat::Infra => 1,
            Cat::Web => 2,
            Cat::Comms => 3,
            Cat::Media => 4,
            Cat::Gaming => 5,
            Cat::Other => 6,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Cat::Dev => "Dev",
            Cat::Infra => "Infra / SSH",
            Cat::Web => "Web & Research",
            Cat::Comms => "Comms",
            Cat::Media => "Media & Audio",
            Cat::Gaming => "Gaming",
            Cat::Other => "Other",
        }
    }
    fn color(self) -> Color32 {
        match self {
            Cat::Dev => Color32::from_rgb(96, 165, 250),
            Cat::Infra => Color32::from_rgb(167, 139, 250),
            Cat::Web => Color32::from_rgb(45, 212, 191),
            Cat::Comms => Color32::from_rgb(244, 114, 182),
            Cat::Media => Color32::from_rgb(251, 146, 60),
            Cat::Gaming => green(),
            Cat::Other => Color32::from_rgb(160, 160, 160),
        }
    }
}

fn categorize(app: &str, display: &str) -> Cat {
    let a = app.to_ascii_lowercase();
    let l = display.to_ascii_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| a.contains(w) || l.contains(w));
    if any(&[
        "rlcraft",
        "minecraft",
        "dregora",
        "steam",
        "epicgames",
        "terraria",
        "roblox",
        "valorant",
        "skyrim",
        "witcher",
    ]) {
        Cat::Gaming
    } else if any(&[
        "spotify", "music", "vlc", "itunes", "mpv", "foobar", "tidal", "audio", "ytm",
    ]) {
        Cat::Media
    } else if any(&[
        "chrome", "firefox", "msedge", "edge", "vivaldi", "brave", "opera", "helium", "safari",
        "browser", "arc.exe",
    ]) {
        Cat::Web
    } else if any(&[
        "discord",
        "slack",
        "teams",
        "telegram",
        "whatsapp",
        "zoom",
        "skype",
        "signal",
        "messenger",
    ]) {
        Cat::Comms
    } else if any(&[
        "termius",
        "putty",
        "ssh",
        "mstsc",
        "powershell",
        "pwsh",
        "cmd",
        "terminal",
        "docker",
        "wsl",
        "wireshark",
        "tailscale",
        "vpn",
    ]) {
        Cat::Infra
    } else if any(&[
        "code",
        "cursor",
        "idea",
        "pycharm",
        "webstorm",
        "clion",
        "rider",
        "studio",
        "antigravity",
        "sublime",
        "neovim",
        "vim",
        "postman",
        "git",
    ]) {
        Cat::Dev
    } else {
        Cat::Other
    }
}

fn display_name(label: &str, app: &str) -> String {
    let s = if label.trim().is_empty() {
        app
    } else {
        label.trim()
    };
    if s.len() > 4 && s[s.len() - 4..].eq_ignore_ascii_case(".exe") {
        s[..s.len() - 4].to_owned()
    } else {
        s.to_owned()
    }
}

fn month_abbr(date: &str) -> &'static str {
    match date.get(5..7) {
        Some("01") => "Jan",
        Some("02") => "Feb",
        Some("03") => "Mar",
        Some("04") => "Apr",
        Some("05") => "May",
        Some("06") => "Jun",
        Some("07") => "Jul",
        Some("08") => "Aug",
        Some("09") => "Sep",
        Some("10") => "Oct",
        Some("11") => "Nov",
        Some("12") => "Dec",
        _ => "",
    }
}

fn human(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {}m", secs / 3600, secs % 3600 / 60)
    } else if secs >= 60 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}s", secs)
    }
}

fn clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn caption(s: impl Into<String>) -> RichText {
    RichText::new(s).monospace().size(10.).color(muted_color())
}

fn panel(ui: &mut Ui, title: &str, right: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(panel_fill())
        .stroke(Stroke::new(1.0_f32, border_color()))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .monospace()
                        .size(12.)
                        .strong()
                        .color(Color32::from_gray(230)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(caption(right));
                });
            });
            ui.add_space(6.);
            add(ui);
        });
}

#[derive(Clone)]
struct DayCell {
    date: String,
    weekday: u32,
    short: String,
    month: String,
    secs: u64,
}

#[derive(Clone)]
struct AppRow {
    display: String,
    secs: u64,
    sessions: u64,
    cat: Cat,
}

#[derive(Clone)]
struct WeekRow {
    display: String,
    last: u64,
    prior: u64,
}

#[derive(Clone, Default)]
struct Data {
    days: Vec<DayCell>,
    today_secs: u64,
    avg_prev7: u64,
    apps_today: u64,
    sessions_today: u64,
    longest: (String, u64),
    total_all: u64,
    total_today: u64,
    categories: Vec<(Cat, u64)>,
    swim: Vec<Vec<u32>>,
    bins: Vec<u32>,
    leaderboard: Vec<AppRow>,
    total_range: u64,
    weekly: Vec<WeekRow>,
    week_last: u64,
    week_prior: u64,
    current: Option<(String, u64)>,
}

pub struct Dashboard {
    data: Data,
    refreshed: Instant,
    query: String,
    range_days: u64,
    sort_sessions: bool,
    dirty: bool,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            data: Data::default(),
            refreshed: Instant::now() - Duration::from_secs(60),
            query: String::new(),
            range_days: 7,
            sort_sessions: false,
            dirty: true,
        }
    }
}

impl Dashboard {
    fn load(&mut self, db: &Connection) {
        self.data = load_data(db, self.range_days).unwrap_or_default();
        self.refreshed = Instant::now();
        self.dirty = false;
    }
}

fn load_data(db: &Connection, range_days: u64) -> rusqlite::Result<Data> {
    let mut data = Data::default();

    // 12 aligned Monday-Sunday weeks ending with the current week.
    {
        let mut stmt = db.prepare(
            "WITH RECURSIVE days(day) AS (
                SELECT date('now','localtime','weekday 1','-77 days')
                UNION ALL
                SELECT date(day,'+1 day') FROM days
                WHERE day < date('now','localtime','weekday 1','+6 days')
            ),
            d AS (
                SELECT date(stamp,'unixepoch','localtime') day, count(*) c
                FROM activity
                WHERE stamp >= strftime('%s','now') - 91*86400
                GROUP BY 1
            )
            SELECT days.day, CAST(strftime('%w',days.day) AS INTEGER), COALESCE(d.c,0)
            FROM days LEFT JOIN d ON d.day=days.day ORDER BY days.day",
        )?;
        data.days = stmt
            .query_map([], |r| {
                let date: String = r.get(0)?;
                let month = month_abbr(&date).to_owned();
                let short = format!("{} {}", month, date.get(8..10).unwrap_or(""));
                Ok(DayCell {
                    date,
                    weekday: r.get(1)?,
                    short,
                    month,
                    secs: r.get::<_, i64>(2)? as u64 * 5,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let today: String = db.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
    if let Some(cell) = data.days.iter().find(|d| d.date == today) {
        data.today_secs = cell.secs;
    }
    let prev: Vec<&DayCell> = data.days.iter().filter(|d| d.date < today).collect();
    let last7: Vec<&&DayCell> = prev.iter().rev().take(7).collect();
    if !last7.is_empty() {
        data.avg_prev7 = last7.iter().map(|d| d.secs).sum::<u64>() / last7.len() as u64;
    }
    data.total_all =
        db.query_row("SELECT count(*) FROM activity", [], |r| r.get::<_, i64>(0))? as u64 * 5;

    // Today's raw samples: sessions, category totals, swimlane bins, live session.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let mut samples: Vec<(i64, u32, String, String)> = Vec::new();
    {
        let mut stmt = db.prepare(
            "SELECT stamp,
                CAST(strftime('%H',stamp,'unixepoch','localtime') AS INTEGER)*3600
                + CAST(strftime('%M',stamp,'unixepoch','localtime') AS INTEGER)*60
                + CAST(strftime('%S',stamp,'unixepoch','localtime') AS INTEGER),
                app, label
             FROM activity
             WHERE date(stamp,'unixepoch','localtime') = date('now','localtime')
             ORDER BY stamp",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)? as u32,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            samples.push(row?);
        }
    }

    let mut categories = [0u64; 7];
    let mut swim = vec![vec![0u32; 48]; 7];
    let mut today_apps: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut longest = (String::new(), 0u64);
    let mut current_run: Option<(String, i64, u64)> = None; // key, last stamp, secs
    let mut sessions_today = 0u64;
    let mut last_run: Option<(String, u64)> = None;

    for (stamp, tod, app, label) in &samples {
        let name = display_name(label, app);
        today_apps.insert(name.to_lowercase());
        let cat = categorize(app, &name);
        categories[cat.idx()] += 5;
        let bin = (*tod / 1800).min(47) as usize;
        swim[cat.idx()][bin] += 1;

        let continues = current_run
            .as_ref()
            .map(|(k, last, _)| k == &name && stamp - *last <= 15)
            .unwrap_or(false);
        if continues {
            let run = current_run.as_mut().unwrap();
            run.1 = *stamp;
            run.2 += 5;
        } else {
            if let Some((k, _, secs)) = current_run.take() {
                sessions_today += 1;
                if secs > longest.1 {
                    longest = (k.clone(), secs);
                }
                last_run = Some((k, secs));
            }
            current_run = Some((name, *stamp, 5));
        }
    }
    if let Some((key, _, secs)) = current_run {
        sessions_today += 1;
        if secs > longest.1 {
            longest = (key.clone(), secs);
        }
        last_run = Some((key, secs));
    }

    let live = samples.last().filter(|(stamp, _, _, _)| now - *stamp <= 15);
    if live.is_some() {
        data.current = last_run;
    }

    data.apps_today = today_apps.len() as u64;
    data.sessions_today = sessions_today;
    data.longest = longest;
    data.total_today = samples.len() as u64 * 5;
    data.categories = Cat::ALL.iter().map(|c| (*c, categories[c.idx()])).collect();
    data.swim = swim;

    let mut bins = vec![0u32; 48];
    for cat in 0..7 {
        for (i, c) in data.swim[cat].iter().enumerate() {
            bins[i] += *c;
        }
    }
    data.bins = bins;

    // Leaderboard for selected range.
    #[derive(Clone)]
    struct Acc {
        display: String,
        app: String,
        best: u64,
        latest: i64,
        secs: u64,
    }
    let mut merged: BTreeMap<String, Acc> = BTreeMap::new();
    {
        let mut stmt = db.prepare(
            "SELECT app,label,count(*) c,MAX(stamp) m FROM activity
             WHERE stamp >= strftime('%s','now') - ?1*86400
             GROUP BY app,label",
        )?;
        let rows = stmt.query_map(params![range_days as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as u64,
                r.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (app, label, c, m) = row?;
            let name = display_name(&label, &app);
            let key = name.to_lowercase();
            let entry = merged.entry(key).or_insert_with(|| Acc {
                display: name.clone(),
                app: app.clone(),
                best: 0,
                latest: 0,
                secs: 0,
            });
            entry.secs += c * 5;
            if c > entry.best || (c == entry.best && m > entry.latest) {
                entry.best = c;
                entry.latest = m;
                entry.display = name;
                entry.app = app;
            }
        }
    }

    let mut sessions: HashMap<String, u64> = HashMap::new();
    {
        let mut stmt = db.prepare(
            "WITH s AS (
                SELECT app,label,stamp,
                    LAG(app) OVER (ORDER BY stamp) pa,
                    LAG(label) OVER (ORDER BY stamp) pl,
                    LAG(stamp) OVER (ORDER BY stamp) ps
                FROM activity WHERE stamp >= strftime('%s','now') - ?1*86400
             )
             SELECT app,label,count(*) FROM s
             WHERE pa IS NULL OR app != pa OR label != pl OR stamp - ps > 15
             GROUP BY app,label",
        )?;
        let rows = stmt.query_map(params![range_days as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as u64,
            ))
        })?;
        for row in rows {
            let (app, label, n) = row?;
            let key = display_name(&label, &app).to_lowercase();
            *sessions.entry(key).or_default() += n;
        }
    }

    data.total_range = 0;
    for (key, acc) in merged {
        let cat = categorize(&acc.app, &acc.display);
        let n = sessions.get(&key).copied().unwrap_or(0);
        data.total_range += acc.secs;
        data.leaderboard.push(AppRow {
            display: acc.display,
            secs: acc.secs,
            sessions: n,
            cat,
        });
    }
    data.leaderboard.sort_by(|a, b| b.secs.cmp(&a.secs));

    // Weekly comparison: last 7 days vs prior 7 days.
    {
        let mut stmt = db.prepare(
            "SELECT app,label,
                SUM(CASE WHEN stamp >= strftime('%s','now') - 7*86400 THEN 1 ELSE 0 END),
                SUM(CASE WHEN stamp >= strftime('%s','now') - 14*86400
                          AND stamp < strftime('%s','now') - 7*86400 THEN 1 ELSE 0 END)
             FROM activity WHERE stamp >= strftime('%s','now') - 14*86400
             GROUP BY app,label",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as u64,
                r.get::<_, i64>(3)? as u64,
            ))
        })?;
        let mut map: BTreeMap<String, WeekRow> = BTreeMap::new();
        for row in rows {
            let (app, label, last, prior) = row?;
            let name = display_name(&label, &app);
            let key = name.to_lowercase();
            let entry = map.entry(key).or_insert_with(|| WeekRow {
                display: name.clone(),
                last: 0,
                prior: 0,
            });
            entry.last += last * 5;
            entry.prior += prior * 5;
            if last > 0 {
                entry.display = name;
            }
        }
        data.weekly = map.into_values().collect();
        data.weekly
            .sort_by(|a, b| b.last.cmp(&a.last).then(b.prior.cmp(&a.prior)));
        for row in &data.weekly {
            data.week_last += row.last;
            data.week_prior += row.prior;
        }
    }

    Ok(data)
}

pub fn show(ui: &mut Ui, db: &Connection, state: &mut Dashboard, running: bool) {
    if state.refreshed.elapsed() >= Duration::from_secs(10) || state.dirty {
        state.load(db);
    }
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            stat_cards(ui, &state.data);
            ui.add_space(8.);
            category_strip(ui, &state.data);
            ui.add_space(10.);

            let avail = ui.available_width();
            let right_w = 340.0_f32.min(avail * 0.40);
            let gap = 12.0;
            let left_w = (avail - right_w - gap).max(360.0);
            let mut reload = false;
            {
                let data = &state.data;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        ui.set_min_width(left_w);
                        activity_chart(ui, data);
                        ui.add_space(10.);
                        swimlanes(ui, data);
                        ui.add_space(10.);
                        reload = leaderboard(
                            ui,
                            data,
                            &mut state.query,
                            &mut state.range_days,
                            &mut state.sort_sessions,
                        );
                    });
                    ui.add_space(gap);
                    ui.vertical(|ui| {
                        ui.set_width(right_w);
                        ui.set_min_width(right_w);
                        now_tracking(ui, data, running);
                        ui.add_space(10.);
                        weekly_comparison(ui, data);
                        ui.add_space(10.);
                        consistency(ui, data);
                    });
                });
            }
            if reload {
                state.load(db);
            }
        });
}

fn stat_cards(ui: &mut Ui, data: &Data) {
    let delta = if data.avg_prev7 > 0 {
        let pct = (data.today_secs as f64 - data.avg_prev7 as f64) / data.avg_prev7 as f64 * 100.;
        format!("{:+.0}% vs avg", pct)
    } else {
        "no prior average".into()
    };
    let longest_label = if data.longest.0.is_empty() {
        "—".into()
    } else {
        trunc(&data.longest.0, 20)
    };
    let cards: [(&str, String, String); 5] = [
        ("ACTIVE TIME", human(data.today_secs), delta),
        (
            "APPLICATIONS",
            data.apps_today.to_string(),
            "Foreground apps today".into(),
        ),
        (
            "SESSIONS",
            data.sessions_today.to_string(),
            "Foreground sessions".into(),
        ),
        ("LONGEST SESSION", human(data.longest.1), longest_label),
        (
            "TRACKED TOTAL",
            human(data.total_all),
            "5s samples · local".into(),
        ),
    ];
    ui.columns(5, |cols| {
        for (i, (title, value, sub)) in cards.iter().enumerate() {
            egui::Frame::new()
                .fill(panel_fill())
                .stroke(Stroke::new(1.0_f32, border_color()))
                .inner_margin(11.0)
                .show(&mut cols[i], |ui| {
                    ui.set_min_height(62.0);
                    ui.label(caption(*title));
                    ui.label(
                        RichText::new(value)
                            .monospace()
                            .size(19.)
                            .color(Color32::WHITE),
                    );
                    ui.label(caption(sub));
                });
        }
    });
}

fn category_strip(ui: &mut Ui, data: &Data) {
    egui::Frame::new()
        .fill(panel_fill())
        .stroke(Stroke::new(1.0_f32, border_color()))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if data.total_today == 0 {
                    ui.label(caption("No activity recorded today yet."));
                    return;
                }
                for (cat, secs) in &data.categories {
                    if *secs == 0 {
                        continue;
                    }
                    let pct = *secs as f32 / data.total_today as f32 * 100.;
                    ui.label(RichText::new("●").size(10.).color(cat.color()));
                    ui.label(
                        RichText::new(cat.name())
                            .size(11.)
                            .color(Color32::from_gray(215)),
                    );
                    ui.label(caption(format!("{} ({:.0}%)", human(*secs), pct)));
                    ui.add_space(8.);
                }
            });
        });
}

fn activity_chart(ui: &mut Ui, data: &Data) {
    panel(
        ui,
        "ACTIVITY // TELEMETRY",
        "12 weeks through today",
        |ui| {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 190.), Sense::hover());
            let painter = ui.painter_at(rect);
            let weeks: Vec<(String, u64)> = data
                .days
                .chunks(7)
                .map(|chunk| {
                    let secs = chunk.iter().map(|d| d.secs).sum();
                    let label = chunk.first().map(|d| d.short.clone()).unwrap_or_default();
                    (label, secs)
                })
                .collect();
            let max = weeks.iter().map(|w| w.1).max().unwrap_or(0).max(1);
            let pad_b = 20.0;
            let plot_h = (rect.height() - pad_b - 4.0).max(10.0);
            let bottom = rect.top() + plot_h;

            for i in 1..=4 {
                let y = rect.top() + plot_h * i as f32 / 4.0;
                painter.line_segment(
                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                    Stroke::new(1.0_f32, Color32::from_gray(20)),
                );
            }

            let n = weeks.len().max(1);
            let slot = rect.width() / n as f32;
            let bar_w = (slot * 0.44).max(6.0);
            let mut tops = Vec::new();
            for (i, (label, secs)) in weeks.iter().enumerate() {
                let cx = rect.left() + slot * (i as f32 + 0.5);
                let h = (*secs as f32 / max as f32) * (plot_h - 8.0);
                let bar = Rect::from_min_max(
                    pos2(cx - bar_w / 2.0, bottom - h),
                    pos2(cx + bar_w / 2.0, bottom),
                );
                let color = if i + 1 == n {
                    Color32::from_gray(180)
                } else if *secs > 0 {
                    Color32::from_gray(105)
                } else {
                    Color32::from_gray(35)
                };
                painter.rect_filled(bar, 2.0, color);
                tops.push(pos2(cx, bottom - h));
                if i % 1 == 0 {
                    painter.text(
                        pos2(cx, bottom + 6.0),
                        Align2::CENTER_TOP,
                        label,
                        FontId::monospace(8.5),
                        Color32::from_gray(150),
                    );
                }
            }
            if tops.len() > 1 {
                painter.add(Shape::line(
                    tops,
                    Stroke::new(1.2_f32, Color32::from_gray(190)),
                ));
            }
        },
    );
}

fn swimlanes(ui: &mut Ui, data: &Data) {
    panel(
        ui,
        "CATEGORY & MEDIA SWIMLANES",
        "Continuous timeline · Today",
        |ui| {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 148.), Sense::hover());
            let painter = ui.painter_at(rect);
            let label_w = 74.0;
            let pad_b = 18.0;
            let plot_left = rect.left() + label_w;
            let plot_w = (rect.width() - label_w).max(10.0);
            let plot_h = (rect.height() - pad_b).max(10.0);
            let row_h = plot_h / 7.0;

            for h in (0..=24).step_by(2) {
                let x = plot_left + plot_w * h as f32 / 24.0;
                painter.line_segment(
                    [pos2(x, rect.top()), pos2(x, rect.top() + plot_h)],
                    Stroke::new(1.0_f32, Color32::from_gray(20)),
                );
                if h < 24 {
                    painter.text(
                        pos2(x, rect.top() + plot_h + 4.0),
                        Align2::LEFT_TOP,
                        format!("{h:02}"),
                        FontId::monospace(8.5),
                        Color32::from_gray(130),
                    );
                }
            }
            for (ci, cat) in Cat::ALL.iter().enumerate() {
                let y = rect.top() + row_h * ci as f32;
                painter.text(
                    pos2(rect.left(), y + row_h / 2.0),
                    Align2::LEFT_CENTER,
                    cat.name(),
                    FontId::monospace(9.0),
                    Color32::from_gray(175),
                );
                let max = data.swim[ci].iter().copied().max().unwrap_or(1).max(1);
                let cell_w = plot_w / 48.0;
                for (bin, count) in data.swim[ci].iter().enumerate() {
                    if *count == 0 {
                        continue;
                    }
                    let t = (*count as f32 / max as f32).clamp(0.25, 1.0);
                    let x = plot_left + bin as f32 * cell_w;
                    let r = Rect::from_min_size(
                        pos2(x + 0.5, y + 2.0),
                        vec2((cell_w - 1.0).max(1.0), (row_h - 4.0).max(2.0)),
                    );
                    painter.rect_filled(
                        r,
                        1.0,
                        Color32::from_rgba_unmultiplied(
                            cat.color().r(),
                            cat.color().g(),
                            cat.color().b(),
                            (45.0 + 165.0 * t) as u8,
                        ),
                    );
                }
            }
        },
    );
}

fn leaderboard(
    ui: &mut Ui,
    data: &Data,
    query: &mut String,
    range_days: &mut u64,
    sort_sessions: &mut bool,
) -> bool {
    let mut reload = false;
    let count = data.leaderboard.len();
    panel(
        ui,
        "LEADERBOARD // TOP PROCESSES",
        &format!("{count} tracked"),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(query)
                        .hint_text("Search applications…")
                        .desired_width(220.)
                        .margin(vec2(7., 5.)),
                );
                ui.add_space(6.);
                for (days, label) in [(7u64, "7D"), (30u64, "30D")] {
                    if ui
                        .selectable_label(*range_days == days, caption(label))
                        .clicked()
                        && *range_days != days
                    {
                        *range_days = days;
                        reload = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(4.);
                    ui.label(caption("SORT"));
                    for (value, label) in [(true, "SESSIONS"), (false, "TIME")] {
                        if ui
                            .selectable_label(*sort_sessions == value, caption(label))
                            .clicked()
                        {
                            *sort_sessions = value;
                        }
                    }
                });
            });
            ui.add_space(4.);
            let q = query.to_lowercase();
            let mut rows: Vec<&AppRow> = data
                .leaderboard
                .iter()
                .filter(|r| {
                    q.is_empty()
                        || r.display.to_lowercase().contains(&q)
                        || r.cat.name().to_lowercase().contains(&q)
                })
                .collect();
            if *sort_sessions {
                rows.sort_by(|a, b| b.sessions.cmp(&a.sessions).then(b.secs.cmp(&a.secs)));
            } else {
                rows.sort_by(|a, b| b.secs.cmp(&a.secs));
            }

            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
            paint_leaderboard_header(ui, head);

            if rows.is_empty() {
                ui.add_space(14.);
                ui.label(caption("No matching tracked applications in this range."));
                ui.add_space(14.);
                return;
            }

            let max = rows.iter().map(|r| r.secs).max().unwrap_or(1).max(1);
            for (i, row) in rows.iter().take(40).enumerate() {
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
                let painter = ui.painter_at(rect);
                if resp.hovered() {
                    painter.rect_filled(rect, 3.0, Color32::from_gray(15));
                }
                painter.line_segment(
                    [
                        pos2(rect.left(), rect.bottom()),
                        pos2(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, Color32::from_gray(19)),
                );
                let y = rect.center().y;
                let w = rect.width();
                let cx = |f: f32| rect.left() + w * f;
                let app_chars = ((w * 0.30) / 7.5) as usize;
                painter.text(
                    pos2(rect.left() + 4.0, y),
                    Align2::LEFT_CENTER,
                    trunc(&row.display, app_chars.max(8)),
                    FontId::proportional(13.0),
                    Color32::WHITE,
                );
                painter.text(
                    pos2(cx(0.31), y),
                    Align2::LEFT_CENTER,
                    row.cat.name(),
                    FontId::monospace(10.0),
                    row.cat.color(),
                );
                painter.text(
                    pos2(cx(0.47), y),
                    Align2::LEFT_CENTER,
                    human(row.secs),
                    FontId::monospace(10.5),
                    Color32::from_gray(205),
                );
                painter.text(
                    pos2(cx(0.58), y),
                    Align2::LEFT_CENTER,
                    row.sessions.to_string(),
                    FontId::monospace(10.5),
                    Color32::from_gray(180),
                );
                let bar_x0 = cx(0.65);
                let bar_x1 = cx(0.88);
                let track = Rect::from_min_size(
                    pos2(bar_x0, y - 3.0),
                    vec2((bar_x1 - bar_x0).max(8.0), 6.0),
                );
                painter.rect_filled(track, 2.0, Color32::from_gray(24));
                let frac = (row.secs as f32 / max as f32).clamp(0.0, 1.0);
                let fill = Rect::from_min_size(
                    track.min,
                    vec2((track.width() * frac).max(2.0), track.height()),
                );
                painter.rect_filled(
                    fill,
                    2.0,
                    if i == 0 {
                        Color32::from_gray(235)
                    } else {
                        Color32::from_gray(125)
                    },
                );
                let pct = if data.total_range > 0 {
                    row.secs as f32 / data.total_range as f32 * 100.
                } else {
                    0.
                };
                painter.text(
                    pos2(rect.right() - 4.0, y),
                    Align2::RIGHT_CENTER,
                    format!("{pct:.1}%"),
                    FontId::monospace(10.0),
                    Color32::from_gray(185),
                );
            }
        },
    );
    reload
}

fn paint_leaderboard_header(ui: &Ui, rect: Rect) {
    let painter = ui.painter_at(rect);
    let y = rect.center().y;
    let w = rect.width();
    let cx = |f: f32| rect.left() + w * f;
    let label = |x: f32, align: Align2, text: &str| {
        painter.text(
            pos2(x, y),
            align,
            text,
            FontId::monospace(9.0),
            Color32::from_gray(135),
        );
    };
    label(rect.left() + 4.0, Align2::LEFT_CENTER, "APP");
    label(cx(0.31), Align2::LEFT_CENTER, "CATEGORY");
    label(cx(0.47), Align2::LEFT_CENTER, "ACTIVE TIME");
    label(cx(0.58), Align2::LEFT_CENTER, "SESSIONS");
    label(cx(0.65), Align2::LEFT_CENTER, "PROGRESS");
    label(rect.right() - 4.0, Align2::RIGHT_CENTER, "% TOTAL");
}

fn now_tracking(ui: &mut Ui, data: &Data, running: bool) {
    panel(ui, "NOW TRACKING // LIVE", "[ LOCAL · 5S SAMPLE ]", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.), Sense::hover());
        let painter = ui.painter_at(rect);
        let art = Rect::from_min_size(rect.left_top(), vec2(56.0, 56.0));
        painter.rect_filled(art, 4.0, Color32::from_gray(20));
        painter.rect_stroke(
            art,
            4.0,
            Stroke::new(1.0_f32, Color32::from_gray(45)),
            StrokeKind::Inside,
        );
        painter.text(
            art.center(),
            Align2::CENTER_CENTER,
            "TR",
            FontId::monospace(18.0),
            green(),
        );

        let text_x = art.right() + 12.0;
        let (title, sub) = match (&data.current, running) {
            (Some((name, _)), true) => (trunc(name, 24), "Foreground process · local telemetry"),
            (_, false) => (
                "Tracking paused".to_string(),
                "Press start to resume capture",
            ),
            _ => (
                "No active window".to_string(),
                "Idle or no foreground sample",
            ),
        };
        painter.text(
            pos2(text_x, rect.top() + 4.0),
            Align2::LEFT_TOP,
            title,
            FontId::proportional(16.0),
            Color32::WHITE,
        );
        painter.text(
            pos2(text_x, rect.top() + 27.0),
            Align2::LEFT_TOP,
            sub,
            FontId::monospace(9.5),
            muted_color(),
        );
        painter.text(
            pos2(rect.right(), rect.top() + 6.0),
            Align2::RIGHT_TOP,
            if running { "●  LIVE" } else { "○  PAUSED" },
            FontId::monospace(9.0),
            if running { green() } else { Color32::GRAY },
        );

        // Activity spectrum for today (30 minute bins).
        let wave_top = art.bottom() + 12.0;
        let wave_h = 34.0;
        let n = data.bins.len().max(1);
        let bar_w = rect.width() / n as f32;
        let max = data.bins.iter().copied().max().unwrap_or(1).max(1);
        for (i, count) in data.bins.iter().enumerate() {
            let t = *count as f32 / max as f32;
            let h = 2.0 + t * (wave_h - 2.0);
            let x = rect.left() + bar_w * i as f32 + bar_w * 0.2;
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(x, wave_top + wave_h - h),
                    pos2(x + (bar_w * 0.6).max(1.0), wave_top + wave_h),
                ),
                1.0,
                if t > 0.0 {
                    Color32::from_gray(120 + (t * 100.0) as u8)
                } else {
                    Color32::from_gray(28)
                },
            );
        }
        let footer = if let Some((_, secs)) = &data.current {
            format!(
                "SESSION {} · {} TODAY · {}",
                clock(*secs),
                human(data.total_today),
                if running { "CAPTURING" } else { "PAUSED" }
            )
        } else {
            format!(
                "{} TODAY · {}",
                human(data.total_today),
                if running { "CAPTURING" } else { "PAUSED" }
            )
        };
        painter.text(
            pos2(rect.left(), rect.bottom() - 6.0),
            Align2::LEFT_BOTTOM,
            footer,
            FontId::monospace(9.0),
            Color32::from_gray(145),
        );
    });
}

fn delta_text(last: u64, prior: u64) -> (String, Color32) {
    if prior == 0 {
        if last == 0 {
            ("—".into(), muted_color())
        } else {
            ("NEW".into(), green())
        }
    } else {
        let pct = (last as f64 - prior as f64) / prior as f64 * 100.;
        let shown = pct.clamp(-999.0, 999.0);
        (
            format!("{shown:+.0}%"),
            if pct > 0.5 {
                green()
            } else if pct < -0.5 {
                Color32::from_gray(190)
            } else {
                muted_color()
            },
        )
    }
}

fn weekly_comparison(ui: &mut Ui, data: &Data) {
    panel(
        ui,
        "WEEKLY COMPARISON // 7-DAY BENCHMARK",
        "Through today",
        |ui| {
            let w = ui.available_width();
            let header = |ui: &mut Ui, text: [&str; 4], color: Color32| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, 20.), Sense::hover());
                let p = ui.painter_at(rect);
                let cx = |f: f32| rect.left() + rect.width() * f;
                let y = rect.center().y;
                p.text(
                    pos2(rect.left(), y),
                    Align2::LEFT_CENTER,
                    text[0],
                    FontId::monospace(9.0),
                    color,
                );
                p.text(
                    pos2(cx(0.62), y),
                    Align2::RIGHT_CENTER,
                    text[1],
                    FontId::monospace(8.5),
                    color,
                );
                p.text(
                    pos2(cx(0.82), y),
                    Align2::RIGHT_CENTER,
                    text[2],
                    FontId::monospace(8.5),
                    color,
                );
                p.text(
                    pos2(rect.right(), y),
                    Align2::RIGHT_CENTER,
                    text[3],
                    FontId::monospace(8.5),
                    color,
                );
            };
            header(
                ui,
                ["App", "Last 7d", "Prior 7d", "Delta"],
                Color32::from_gray(135),
            );

            let row =
                |ui: &mut Ui, name: &str, last: u64, prior: u64, strong: bool, border: bool| {
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 22.), Sense::hover());
                    let p = ui.painter_at(rect);
                    let cx = |f: f32| rect.left() + rect.width() * f;
                    let y = rect.center().y;
                    let c = if strong {
                        Color32::WHITE
                    } else {
                        Color32::from_gray(205)
                    };
                    let font = FontId::monospace(10.0);
                    p.text(
                        pos2(rect.left(), y),
                        Align2::LEFT_CENTER,
                        trunc(name, 18),
                        FontId::proportional(if strong { 11.5 } else { 11.0 }),
                        c,
                    );
                    p.text(
                        pos2(cx(0.62), y),
                        Align2::RIGHT_CENTER,
                        human(last),
                        font.clone(),
                        c,
                    );
                    p.text(
                        pos2(cx(0.82), y),
                        Align2::RIGHT_CENTER,
                        if prior == 0 {
                            "—".into()
                        } else {
                            human(prior)
                        },
                        font,
                        Color32::from_gray(175),
                    );
                    let (d, dc) = delta_text(last, prior);
                    p.text(
                        pos2(rect.right(), y),
                        Align2::RIGHT_CENTER,
                        d,
                        FontId::monospace(9.5),
                        dc,
                    );
                    if border {
                        p.line_segment(
                            [
                                pos2(rect.left(), rect.bottom()),
                                pos2(rect.right(), rect.bottom()),
                            ],
                            Stroke::new(1.0_f32, Color32::from_gray(22)),
                        );
                    }
                };

            row(ui, "Total", data.week_last, data.week_prior, true, true);
            for app in data.weekly.iter().take(9) {
                row(ui, &app.display, app.last, app.prior, false, false);
            }
            if data.weekly.is_empty() {
                ui.add_space(8.);
                ui.label(caption("No samples in the last 14 days."));
            }
        },
    );
}

fn consistency(ui: &mut Ui, data: &Data) {
    let active = data.days.iter().filter(|d| d.secs > 0).count();
    let total: u64 = data.days.iter().map(|d| d.secs).sum();
    let avg = total / active.max(1) as u64;
    let right = format!("{active} active days · {avg} avg");
    panel(ui, "CONSISTENCY", &right, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.), Sense::hover());
        let painter = ui.painter_at(rect);
        // Week columns: 12. Day rows: Sun..Sat.
        let label_w = 16.0;
        let month_h = 14.0;
        let gap = 2.0;
        let cols = 12usize;
        let rows = 7usize;
        let grid_left = rect.left() + label_w;
        let grid_top = rect.top() + month_h;
        let cell_w = ((rect.right() - grid_left - gap * (cols - 1) as f32) / cols as f32).max(4.0);
        let cell_h = ((rect.bottom() - grid_top - gap * (rows - 1) as f32) / rows as f32).max(4.0);

        for (i, ch) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
            painter.text(
                pos2(
                    rect.left() + label_w - 4.0,
                    grid_top + i as f32 * (cell_h + gap) + cell_h / 2.0,
                ),
                Align2::RIGHT_CENTER,
                *ch,
                FontId::monospace(8.0),
                Color32::from_gray(120),
            );
        }

        let mut last_month = String::new();
        for (idx, day) in data.days.iter().enumerate() {
            let col = idx / 7;
            if col >= cols {
                break;
            }
            if idx % 7 == 0 && (col == 0 || day.month != last_month) {
                painter.text(
                    pos2(grid_left + col as f32 * (cell_w + gap), rect.top()),
                    Align2::LEFT_TOP,
                    &day.month,
                    FontId::monospace(8.0),
                    Color32::from_gray(135),
                );
                last_month = day.month.clone();
            }
            let row = (day.weekday as usize).min(rows - 1);
            let x = grid_left + col as f32 * (cell_w + gap);
            let y = grid_top + row as f32 * (cell_h + gap);
            let cell = Rect::from_min_size(pos2(x, y), vec2(cell_w, cell_h));
            let color = if day.secs == 0 {
                Color32::from_gray(18)
            } else {
                let t = (day.secs as f32 / (4.0 * 3600.0)).clamp(0.12, 1.0);
                let g = (55.0 + 185.0 * t) as u8;
                Color32::from_rgb((52.0 * t) as u8 + 8, g, (211.0 * t) as u8 + 20)
            };
            painter.rect_filled(cell, 1.0, color);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_queries_and_aggregates() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE activity(stamp INTEGER PRIMARY KEY,app TEXT NOT NULL,label TEXT NOT NULL);",
        )
        .unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        for i in 0..6 {
            db.execute(
                "INSERT INTO activity VALUES(?1,?2,?3)",
                params![now - 30 + i * 5, "javaw.exe", "RLCraft Dregora"],
            )
            .unwrap();
        }
        for i in 0..3 {
            db.execute(
                "INSERT INTO activity VALUES(?1,?2,?3)",
                params![now - 100 + i * 5, "spotify.exe", "Spotify.exe"],
            )
            .unwrap();
        }
        let data = load_data(&db, 7).unwrap();
        assert_eq!(data.days.len(), 84);
        assert!(data.total_all >= 45);
        assert!(!data.leaderboard.is_empty());
        assert!(data
            .leaderboard
            .iter()
            .any(|r| r.display == "RLCraft Dregora" && r.secs > 0));
        assert!(data
            .categories
            .iter()
            .any(|(c, s)| *c == Cat::Gaming && *s > 0));
        assert!(data
            .categories
            .iter()
            .any(|(c, s)| *c == Cat::Media && *s > 0));
        assert!(!data.weekly.is_empty());
    }
}
