use super::*;
use crate::dashboard;
use crate::startup;
use crate::tray::Tray;
use eframe::egui::{self, *};
use std::time::Instant;

fn accent() -> Color32 {
    theme::accent()
}
fn caption(s: impl Into<String>) -> RichText {
    RichText::new(s)
        .monospace()
        .size(11.)
        .color(Color32::from_gray(165))
}
fn action(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).strong().color(Color32::BLACK))
        .fill(accent())
        .min_size(vec2(120., 31.))
}
fn clock(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
#[derive(Default)]
struct Editor {
    id: String,
    name: String,
    label: String,
    always: bool,
    feedback: String,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Apps,
    Dashboard,
}
struct Tracker {
    db: Connection,
    tray: Option<Tray>,
    apps: Vec<process::App>,
    refreshed: Instant,
    view: View,
    theme: theme::Theme,
    dash: dashboard::Dashboard,
    query: String,
    saved: bool,
    editor: Editor,
    startup_enabled: bool,
    startup_error: String,
}
impl Tracker {
    fn refresh(&mut self) {
        self.apps = process::running();
        let totals = TOTALS.lock().unwrap();
        self.apps.sort_by_key(|app| {
            std::cmp::Reverse(totals.get(&app.instance).copied().unwrap_or_default())
        });
        self.refreshed = Instant::now();
    }
    fn topbar(&mut self, ui: &mut Ui) {
        let running = RUN.load(SeqCst);
        ui.horizontal(|ui| {
            let on_dashboard = self.view == View::Dashboard;
            let tab = Button::new(
                RichText::new("DASHBOARD")
                    .monospace()
                    .size(11.)
                    .strong()
                    .color(if on_dashboard {
                        Color32::BLACK
                    } else {
                        Color32::from_gray(175)
                    }),
            )
            .fill(if on_dashboard {
                accent()
            } else {
                Color32::from_gray(18)
            })
            .min_size(vec2(84., 23.));
            if ui.add(tab).clicked() {
                self.view = View::Dashboard;
            }
            let on_settings = self.view == View::Apps;
            let gear = ui
                .add(
                    Button::new(RichText::new("⚙").size(15.).color(if on_settings {
                        Color32::BLACK
                    } else {
                        Color32::from_gray(185)
                    }))
                    .fill(if on_settings {
                        accent()
                    } else {
                        Color32::from_gray(18)
                    })
                    .min_size(vec2(30., 23.)),
                )
                .on_hover_text("Settings · app labels");
            if gear.clicked() {
                self.view = if on_settings {
                    View::Dashboard
                } else {
                    View::Apps
                };
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(tray) = self
                    .tray
                    .as_ref()
                    .filter(|_| ui.button("To tray").clicked())
                {
                    tray.hide();
                }
                if ui.button("Exit").clicked() {
                    QUIT.store(true, SeqCst);
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
                ui.label(
                    caption(if running {
                        "●  TRACKING"
                    } else {
                        "○  PAUSED"
                    })
                    .color(if running { accent() } else { Color32::GRAY }),
                );
            });
        });
        ui.separator();
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.label(caption("SETTINGS // APPEARANCE"));
        ui.horizontal_wrapped(|ui| {
            ui.label(caption("THEME"));
            for option in theme::Theme::ALL {
                let selected = self.theme == option;
                let button = Button::new(RichText::new(option.name()).size(11.5).strong().color(
                    if selected {
                        Color32::BLACK
                    } else {
                        Color32::from_gray(205)
                    },
                ))
                .fill(if selected {
                    option.accent()
                } else {
                    theme::panel_bg()
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if selected {
                        option.accent()
                    } else {
                        theme::border()
                    },
                ))
                .min_size(vec2(86., 27.));
                if ui.add(button).clicked() && self.theme != option {
                    self.theme = option;
                    theme::select(ui.ctx(), option);
                    let _ = self.db.execute(
                        "INSERT OR REPLACE INTO settings(key,value) VALUES('theme',?1)",
                        [option.id()],
                    );
                }
            }
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label(caption("STARTUP"));
            let mut enabled = self.startup_enabled;
            if ui
                .checkbox(
                    &mut enabled,
                    RichText::new("Launch at Windows startup").size(12.),
                )
                .changed()
            {
                match if enabled {
                    startup::enable()
                } else {
                    startup::disable()
                } {
                    Ok(()) => {
                        self.startup_enabled = enabled;
                        self.startup_error.clear();
                    }
                    Err(err) => self.startup_error = err,
                }
            }
            ui.label(caption("Starts hidden in the tray with tracking active"));
        });
        if !self.startup_error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.startup_error);
        }
        ui.add_space(6.);
        ui.separator();
    }
    fn list(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (saved, text) in [(false, "Running"), (true, "Saved")] {
                if ui.selectable_label(self.saved == saved, text).clicked() && self.saved != saved {
                    self.saved = saved;
                    self.query.clear();
                    self.editor = Editor::default();
                }
            }
            if ui.small_button("Refresh").clicked() {
                self.refresh();
            }
        });
        ui.add(
            TextEdit::singleline(&mut self.query)
                .desired_width(f32::INFINITY)
                .hint_text("Find process, label or PID"),
        );
        let q = self.query.to_lowercase();
        let labels = LABELS.lock().unwrap();
        let totals = TOTALS.lock().unwrap();
        let mut rows: Vec<_> = if self.saved {
            labels
                .saved
                .iter()
                .map(|(name, label)| {
                    (
                        format!("saved:{name}"),
                        name.clone(),
                        label.clone(),
                        "Always".to_string(),
                    )
                })
                .collect()
        } else {
            self.apps
                .iter()
                .map(|a| {
                    (
                        a.instance.clone(),
                        a.name.clone(),
                        labels.lookup(&a.instance, &a.name).unwrap_or_default(),
                        format!(
                            "PID {}   {}",
                            a.pid,
                            clock(*totals.get(&a.instance).unwrap_or(&0))
                        ),
                    )
                })
                .collect()
        };
        rows.retain(|(_, name, label, info)| {
            format!("{name} {label} {info}").to_lowercase().contains(&q)
        });
        if rows.is_empty() {
            ui.label(if self.saved && q.is_empty() {
                "No permanent labels yet."
            } else {
                "No matching processes."
            });
        }
        ScrollArea::vertical()
            .id_salt(self.saved)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (id, name, label, info) in rows {
                    let display = if label.is_empty() {
                        name.clone()
                    } else {
                        format!("{label}  /  {name}")
                    };
                    let response = ui
                        .push_id(&id, |ui| {
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 51.),
                                Sense::click(),
                            );
                            let selected = self.editor.id == id;
                            let bg = if selected {
                                theme::selection()
                            } else if response.hovered() {
                                Color32::from_gray(25)
                            } else {
                                Color32::from_gray(12)
                            };
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(rect, 5., bg);
                            let origin = rect.left_top() + vec2(12., 7.);
                            painter.text(
                                origin,
                                Align2::LEFT_TOP,
                                &display,
                                FontId::proportional(14.),
                                Color32::WHITE,
                            );
                            painter.text(
                                origin + vec2(0., 21.),
                                Align2::LEFT_TOP,
                                info,
                                FontId::monospace(11.),
                                if selected {
                                    accent()
                                } else {
                                    Color32::from_gray(157)
                                },
                            );
                            response
                        })
                        .inner;
                    if response.on_hover_text(&display).clicked() {
                        self.editor = Editor {
                            id,
                            name,
                            label,
                            always: self.saved,
                            ..Default::default()
                        };
                    }
                }
            });
    }
    fn detail(&mut self, ui: &mut Ui) {
        ui.label(caption("PROCESS LABEL"));
        let e = &mut self.editor;
        if e.id.is_empty() {
            ui.add_space(14.);
            ui.heading("Select an app");
            ui.label("Choose a process on the left to change how it appears in your dashboard.");
            ui.add_space(12.);
            ui.label(caption("EXAMPLE"));
            ui.label("javaw.exe   /   RLCraft Dregora");
            return;
        }
        ui.heading(&e.name);
        if !self.saved {
            ui.label(caption(format!(
                "PID {}",
                e.id.split(':').next().unwrap_or("")
            )));
            ui.horizontal(|ui| {
                for (scope, s) in [(false, "This run"), (true, "Always")] {
                    if ui.selectable_value(&mut e.always, scope, s).changed() {
                        e.feedback.clear();
                    }
                }
            });
        }
        ui.label(if e.always {
            "Applies to every process with this executable name."
        } else {
            "Applies until this process closes."
        });
        ui.add_space(8.);
        ui.add(
            TextEdit::singleline(&mut e.label)
                .desired_width(f32::INFINITY)
                .hint_text("Dashboard name")
                .margin(vec2(9., 8.)),
        );
        let exists = {
            let l = LABELS.lock().unwrap();
            if e.always {
                l.saved.contains_key(&e.name.to_lowercase())
            } else {
                l.runs.contains_key(&e.id)
            }
        };
        ui.horizontal(|ui| {
            let apply = ui.add(action("Apply label")).clicked();
            let clear = ui.add_enabled(exists, Button::new("Clear")).clicked();
            if apply || clear {
                match edit(&self.db, &e.id, &e.label, e.always, clear) {
                    Ok(()) if clear && self.saved => *e = Editor::default(),
                    Ok(()) => {
                        e.label = LABELS
                            .lock()
                            .unwrap()
                            .lookup(&e.id, &e.name)
                            .unwrap_or_default();
                        e.feedback = if clear {
                            "Label cleared"
                        } else {
                            "Saved for future samples"
                        }
                        .into();
                    }
                    Err(err) => e.feedback = err.into(),
                }
            }
        });
        ui.label(&e.feedback);
    }
}
impl eframe::App for Tracker {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !QUIT.load(SeqCst) {
            if let Some(tray) = &self.tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                tray.hide();
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.refreshed.elapsed() >= Duration::from_secs(5) {
            self.refresh();
        }
        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::background())
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                self.topbar(ui);
                match self.view {
                    View::Apps => {
                        self.settings(ui);
                        ui.columns(2, |cols| {
                            self.list(&mut cols[0]);
                            ScrollArea::vertical()
                                .id_salt("detail")
                                .show(&mut cols[1], |ui| {
                                    self.detail(ui);
                                });
                        });
                    }
                    View::Dashboard => {
                        let running = RUN.load(SeqCst);
                        ui.horizontal(|ui| {
                            if ui
                                .add(action(if running { "Pause" } else { "Start tracking" }))
                                .clicked()
                            {
                                if running {
                                    RUN.store(false, SeqCst);
                                } else {
                                    start_tracking();
                                }
                                if let Some(tray) = &self.tray {
                                    tray.update();
                                }
                            }
                        });
                        ui.add_space(4.);
                        dashboard::show(ui, &self.db, &mut self.dash, running);
                    }
                }
            });
    }
}
fn style_title_bar(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{Foundation::HWND, Graphics::Dwm::*};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let hwnd = window.hwnd.get() as HWND;
    let dark: i32 = 1;
    let black: u32 = 0x0000_0000; // COLORREF 0x00BBGGRR
    let white: u32 = 0x00FF_FFFF;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            &black as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR as u32,
            &white as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn show(db: Connection, start_hidden: bool) -> Result<(), Box<dyn std::error::Error>> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("assets/logo.ico"))?;
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_visible(!start_hidden)
            .with_inner_size([1200., 780.])
            .with_min_inner_size([900., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "TRXKR",
        options,
        Box::new(move |cc| {
            style_title_bar(cc);
            let ctx = cc.egui_ctx.clone();
            let saved = db
                .query_row("SELECT value FROM settings WHERE key='theme'", [], |r| {
                    r.get::<_, String>(0)
                })
                .ok();
            let initial = saved
                .as_deref()
                .and_then(theme::Theme::from_id)
                .unwrap_or(theme::Theme::Emerald);
            theme::select(&ctx, initial);
            let tray = Tray::new(cc);
            if start_hidden && tray.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            }
            let mut app = Tracker {
                db,
                tray,
                apps: vec![],
                refreshed: Instant::now(),
                view: View::Dashboard,
                theme: initial,
                dash: dashboard::Dashboard::default(),
                query: String::new(),
                saved: false,
                editor: Editor::default(),
                startup_enabled: startup::is_enabled(),
                startup_error: String::new(),
            };
            app.refresh();
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}
