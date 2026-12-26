//! Settings view with its tabs, the save bar and saving.

use super::widgets::{
    card, color_swatch, icon_button, indented, input, reveal, section, section_heading,
    settings_grid,
};
use super::*;

impl App {
    pub(super) fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let dark = ui.visuals().dark_mode;
        // One row with the way back and the sub-tabs; tight padding so the longest (German)
        // labels fit at the default width.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::CHIP_GAP;
            ui.spacing_mut().button_padding.x = theme::CHIP_PAD.x;
            if icon_button(ui, icon::ARROW_LEFT, t.messages).clicked() {
                self.tab = Tab::Messages;
            }
            ui.separator();
            for (tab, label) in [
                (SettingsTab::Server, t.tab_server),
                (SettingsTab::Notifications, t.notifications),
                (SettingsTab::Appearance, t.tab_appearance),
                (SettingsTab::General, t.tab_general),
            ] {
                ui.selectable_value(
                    &mut self.settings_tab,
                    tab,
                    RichText::new(label).size(theme::TITLE_SIZE),
                );
            }
        });
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| match self.settings_tab {
                SettingsTab::Server => {
                    section_heading(ui, t.servers);
                    let mut remove = None;
                    let mut forget = None;
                    let d = &mut self.draft;
                    for (i, ((server, topics), secret)) in d
                        .cfg
                        .servers
                        .iter_mut()
                        .zip(d.topics.iter_mut())
                        .zip(d.secrets.iter_mut())
                        .enumerate()
                    {
                        let has_secret = d.has_secret.get(i).copied().unwrap_or(false);
                        let open = &mut self.server_open[i];
                        let (color, state) = server_state(t, server, self.status.get(i));
                        card(ui, dark, None, |ui| {
                            // Own header row: caret, status dot and name; a click toggles the card.
                            let name = server.display_name();
                            // Placeholder so the hover highlight is painted behind the row.
                            let highlight = ui.painter().add(egui::Shape::Noop);
                            let head = ui.scope_builder(
                                egui::UiBuilder::new().sense(egui::Sense::click()),
                                |ui| {
                                    // The whole row width is the click target, not just the content.
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let caret = if *open {
                                            icon::CHEVRON_DOWN
                                        } else {
                                            icon::CHEVRON_RIGHT
                                        };
                                        // Not selectable: selectable labels take the click.
                                        ui.add(egui::Label::new(caret).selectable(false));
                                        let (dot, _) = ui.allocate_exact_size(
                                            egui::Vec2::splat(theme::STATUS_DOT),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dot.center(),
                                            theme::STATUS_DOT / 2.0,
                                            color,
                                        );
                                        ui.add(
                                            egui::Label::new(RichText::new(&name).strong())
                                                .selectable(false),
                                        );
                                    });
                                },
                            );
                            if head.response.hovered() {
                                ui.painter().set(
                                    highlight,
                                    egui::epaint::RectShape::filled(
                                        head.response.rect.expand(theme::ROW_GAP),
                                        theme::CONTROL_RADIUS,
                                        ui.visuals().widgets.hovered.weak_bg_fill,
                                    ),
                                );
                            }
                            // The dot's meaning for screen readers, not only on hover.
                            let name = format!("{name}, {state}");
                            let head = head
                                .response
                                .on_hover_text(state)
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            head.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, &name)
                            });
                            if head.clicked() {
                                *open = !*open;
                            }
                            reveal(ui, ("server_card", i), *open, |ui| {
                                let label = ui.label(t.server_name).id;
                                ui.add(
                                    input(&mut server.name)
                                        .hint_text(t.server_name_hint)
                                        .desired_width(f32::INFINITY),
                                )
                                .labelled_by(label);
                                let label = ui.label(t.server_url).id;
                                ui.add(input(&mut server.url).desired_width(f32::INFINITY))
                                    .labelled_by(label);
                                let label = ui.label(t.topics_hint).id;
                                ui.add(
                                    input(topics)
                                        .hint_text("alerts, backups")
                                        .desired_width(f32::INFINITY),
                                )
                                .labelled_by(label);
                                let label = ui.label(t.username).id;
                                ui.add(
                                    input(&mut server.username)
                                        .hint_text(t.username_hint)
                                        .desired_width(f32::INFINITY),
                                )
                                .labelled_by(label);
                                let label = ui.label(t.secret).id;
                                ui.add(
                                    input(secret)
                                        .password(true)
                                        .hint_text(if has_secret { t.secret_saved } else { "" })
                                        .desired_width(f32::INFINITY),
                                )
                                .labelled_by(label);
                                if let Some((false, Some(err))) = self.status.get(i) {
                                    ui.label(
                                        RichText::new(err).color(theme::bad_text(dark)).small(),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    if ui.button(t.remove).clicked() {
                                        remove = Some(i);
                                    }
                                    if has_secret && ui.button(t.forget_secret).clicked() {
                                        forget = Some(i);
                                    }
                                });
                            });
                        });
                    }
                    if let Some(i) = forget {
                        match secret::delete(&d.cfg.servers[i].url) {
                            Ok(()) => d.has_secret[i] = false,
                            Err(e) => self.notice = Some(format!("{}: {e}", t.secret_failed)),
                        }
                    }
                    if let Some(i) = remove {
                        // The stored secret stays until the user removes it; servers may come back.
                        d.cfg.servers.remove(i);
                        d.topics.remove(i);
                        d.secrets.remove(i);
                        d.has_secret.remove(i);
                        self.server_open.remove(i);
                    }
                    if ui.button(t.add_server).clicked() {
                        d.cfg.servers.push(Server::default());
                        d.topics.push(String::new());
                        d.secrets.push(String::new());
                        d.has_secret.push(false);
                        self.server_open.push(true);
                    }
                }
                SettingsTab::Notifications => {
                    let d = &mut self.draft;
                    section(ui, dark, t.sec_rules, |ui| {
                        let n = &mut d.cfg.notify;
                        ui.checkbox(&mut n.dnd, t.dnd);
                        ui.checkbox(&mut n.urgent_bypass, t.urgent_bypass)
                            .on_hover_text(t.urgent_bypass_hint);
                        settings_grid("rules").show(ui, |ui| {
                            ui.label(t.min_priority);
                            let name =
                                |p: u8| format!("{p} ({})", t.priorities[usize::from(p - 1)]);
                            egui::ComboBox::from_id_salt("min_priority")
                                .selected_text(name(n.min_priority))
                                .show_ui(ui, |ui| {
                                    for p in 1..=5 {
                                        ui.selectable_value(&mut n.min_priority, p, name(p));
                                    }
                                });
                            ui.end_row();
                            let mut on = n.quiet_hours.is_some();
                            ui.checkbox(&mut on, t.quiet_hours);
                            if on {
                                let (mut a, mut b) = n.quiet_hours.unwrap_or((22 * 60, 7 * 60));
                                ui.horizontal(|ui| {
                                    ui.label(t.from);
                                    time_edit(ui, &mut a);
                                    ui.label(t.to);
                                    time_edit(ui, &mut b);
                                });
                                n.quiet_hours = Some((a, b));
                            } else {
                                n.quiet_hours = None;
                                ui.label("");
                            }
                            ui.end_row();
                        });
                    });
                    section(ui, dark, t.sounds, |ui| {
                        let windows = cfg!(windows);
                        let label = |s: &str| {
                            match s {
                                sound::DEFAULT => t.sound_default,
                                sound::SILENT => t.sound_silent,
                                other => other,
                            }
                            .to_string()
                        };
                        settings_grid("sounds").show(ui, |ui| {
                            for p in (1u8..=5).rev() {
                                let i = usize::from(p - 1);
                                let n = &mut d.cfg.notify;
                                let raw = n.sounds.get(i).cloned().unwrap_or_default();
                                let custom = sound::custom_path(&raw).map(str::to_string);
                                let mut chosen = sound::sound_for(&n.sounds, p, windows);
                                if custom.is_some() {
                                    chosen = raw.trim().to_string(); // keep it even if unusable
                                }
                                ui.label(t.priorities[i]);
                                let mut pick = None;
                                egui::ComboBox::from_id_salt(("sound", p))
                                    .width(theme::SOUND_COMBO_WIDTH)
                                    .selected_text(if custom.is_some() {
                                        t.sound_custom.to_string()
                                    } else {
                                        label(&chosen)
                                    })
                                    .show_ui(ui, |ui| {
                                        for &o in sound::options(windows) {
                                            if ui
                                                .selectable_label(
                                                    custom.is_none() && chosen == o,
                                                    label(o),
                                                )
                                                .clicked()
                                            {
                                                pick = Some(o.to_string());
                                            }
                                        }
                                        if ui
                                            .selectable_label(custom.is_some(), t.sound_custom)
                                            .clicked()
                                            && custom.is_none()
                                        {
                                            pick = Some(sound::FILE_PREFIX.to_string());
                                        }
                                    });
                                if icon_button(ui, icon::PLAY, t.sound_test).clicked() {
                                    let _ = self.worker.send(UiCommand::TestSound {
                                        priority: p,
                                        sound: chosen.clone(),
                                    });
                                }
                                ui.end_row();
                                if let Some(path) = &custom {
                                    ui.label("");
                                    let mut text = path.clone();
                                    let bad = !sound::file_usable(path);
                                    let mut edit = input(&mut text).hint_text(t.sound_file_hint);
                                    if bad && !path.is_empty() {
                                        edit = edit.text_color(theme::bad_text(dark));
                                    }
                                    let resp = ui.add_sized(
                                        [theme::SOUND_PATH_WIDTH, theme::CONTROL_HEIGHT],
                                        edit,
                                    );
                                    if bad && !path.is_empty() {
                                        resp.on_hover_text(t.sound_file_bad);
                                    }
                                    if text != *path {
                                        pick = Some(format!("{}{text}", sound::FILE_PREFIX));
                                    }
                                    ui.end_row();
                                }
                                if let Some(v) = pick {
                                    n.sounds.resize(5, String::new());
                                    n.sounds[i] = v.clone();
                                    chosen = v;
                                }
                            }
                        });
                        ui.label(
                            RichText::new(t.sound_file_note)
                                .size(theme::META_SIZE)
                                .color(theme::muted(dark)),
                        );
                    });
                }
                SettingsTab::Appearance => {
                    let d = &mut self.draft;
                    let mut reset_size = false;
                    let mut restart = false;
                    section(ui, dark, t.sec_window, |ui| {
                        settings_grid("window").show(ui, |ui| {
                            ui.label(t.window_style).on_hover_text(t.window_style_hint);
                            let mut mode = d.cfg.mode();
                            let name = |m| match m {
                                WindowMode::Normal => t.style_normal,
                                WindowMode::Popup => t.style_popup,
                                WindowMode::Docked => t.style_docked,
                            };
                            egui::ComboBox::from_id_salt("window_style")
                                .selected_text(name(mode))
                                .show_ui(ui, |ui| {
                                    for m in
                                        [WindowMode::Normal, WindowMode::Popup, WindowMode::Docked]
                                    {
                                        ui.selectable_value(&mut mode, m, name(m));
                                    }
                                });
                            if mode != d.cfg.mode() {
                                d.cfg.set_mode(mode);
                            }
                            ui.end_row();
                            if d.cfg.mode() != self.mode {
                                ui.label("");
                                restart |= restart_hint(ui, t, dark);
                                ui.end_row();
                            }
                            ui.label("");
                            ui.checkbox(&mut d.cfg.resize_handle, t.resize_handle)
                                .on_hover_text(t.resize_handle_hint);
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(&mut d.cfg.tray_white, t.tray_white)
                                .on_hover_text(t.tray_white_hint);
                            ui.end_row();
                            ui.label("");
                            if ui.button(t.reset_size).clicked() {
                                reset_size = true;
                            }
                            ui.end_row();
                        });
                    });
                    ui.horizontal(|ui| {
                        section_heading(ui, t.priority_colors);
                        if !d.cfg.priority_colors.is_empty()
                            && icon_button(ui, icon::RESTORE, t.default_colors).clicked()
                        {
                            d.cfg.priority_colors.clear();
                        }
                    });
                    indented(ui, |ui| {
                        // One row per priority: on/off, then a swatch with presets and a picker.
                        settings_grid("priority_colors").show(ui, |ui| {
                            for p in (1u8..=5).rev() {
                                let i = usize::from(p - 1);
                                let current = theme::priority_color(p, &d.cfg.priority_colors);
                                let mut on = current.is_some();
                                let mut c = current.unwrap_or(theme::PRIORITY_COLORS[i]);
                                let mut changed = ui.checkbox(&mut on, t.priorities[i]).changed();
                                if on {
                                    changed |= color_swatch(ui, &mut c, t.priorities[i]);
                                }
                                ui.end_row();
                                if changed {
                                    d.cfg.priority_colors.resize(5, String::new());
                                    d.cfg.priority_colors[i] = if on {
                                        ntfy_desktop_native::config::to_hex([c.r(), c.g(), c.b()])
                                    } else {
                                        "off".into()
                                    };
                                }
                            }
                        });
                    });
                    ui.add_space(theme::GAP * 2.0);
                    section(ui, dark, t.sec_images, |ui| {
                        ui.checkbox(&mut d.cfg.auto_images, t.auto_images)
                            .on_hover_text(t.auto_images_hint);
                        ui.checkbox(&mut d.cfg.show_server, t.show_server);
                        settings_grid("history").show(ui, |ui| {
                            ui.label(t.history_limit)
                                .on_hover_text(t.history_limit_hint);
                            egui::ComboBox::from_id_salt("history_limit")
                                .selected_text(d.cfg.history_limit.to_string())
                                .show_ui(ui, |ui| {
                                    for n in cache::LIMITS {
                                        ui.selectable_value(
                                            &mut d.cfg.history_limit,
                                            n,
                                            n.to_string(),
                                        );
                                    }
                                });
                            ui.end_row();
                        });
                    });
                    if reset_size {
                        self.reset_size(ui.ctx());
                    }
                    if restart {
                        self.restart(ui.ctx());
                    }
                }
                SettingsTab::General => {
                    let d = &mut self.draft;
                    let mut restart = false;
                    section(ui, dark, t.sec_language, |ui| {
                        settings_grid("language").show(ui, |ui| {
                            ui.label(t.language);
                            egui::ComboBox::from_id_salt("language")
                                .selected_text(match d.cfg.language.as_str() {
                                    "en" => "English",
                                    "de" => "Deutsch",
                                    _ => "Auto",
                                })
                                .show_ui(ui, |ui| {
                                    for (v, label) in
                                        [("auto", "Auto"), ("en", "English"), ("de", "Deutsch")]
                                    {
                                        ui.selectable_value(
                                            &mut d.cfg.language,
                                            v.to_string(),
                                            label,
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label(t.app_name);
                            ui.add(
                                input(&mut d.cfg.app_name).desired_width(theme::SOUND_PATH_WIDTH),
                            );
                            ui.end_row();
                            if d.cfg.app_name != self.app_name {
                                ui.label("");
                                restart |= restart_hint(ui, t, dark);
                                ui.end_row();
                            }
                        });
                    });
                    section(ui, dark, t.sec_startup, |ui| {
                        ui.checkbox(&mut d.cfg.autostart, t.autostart);
                    });
                    section(ui, dark, t.sec_updates, |ui| {
                        ui.checkbox(&mut d.cfg.update_check, t.update_check)
                            .on_hover_text(t.update_check_hint);
                    });
                    if restart {
                        self.restart(ui.ctx());
                    }
                }
            });
    }

    /// Stores the draft (secrets, config file, autostart) and applies it; true if all of it worked.
    fn save(&mut self) -> bool {
        let t = self.t;
        let cfg = self.draft.to_config();
        // Store secrets first: the worker reads them when it restarts on apply.
        let mut errors = Vec::new();
        for (server, secret) in cfg.servers.iter().zip(&self.draft.secrets) {
            if !secret.is_empty()
                && let Err(e) = secret::store(&server.url, secret)
            {
                errors.push(e);
            }
        }
        // Also on unchanged settings: repairs the entry if the exe was moved.
        let autostart = autostart::set(cfg.autostart);
        self.apply_config(cfg);
        if let Err(e) = autostart {
            self.notice = Some(format!("{}: {e}", t.autostart_failed));
        } else if errors.is_empty() {
            self.notice = Some(t.saved.to_string());
        } else {
            self.notice = Some(format!("{}: {}", t.secret_failed, errors.join("; ")));
        }
        self.notice.as_deref() == Some(t.saved)
    }

    /// Saves, starts a new instance of this exe (visible, flagged `--restarted`) and quits.
    /// The new one waits for the single-instance port, which this process frees when it exits.
    fn restart(&mut self, ctx: &egui::Context) {
        let t = self.t;
        if !self.save() {
            return; // the notice says what failed; never restart on unsaved settings
        }
        let started = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .args(restart::args(std::env::args().skip(1)))
                .spawn()
        });
        match started {
            Ok(_) => {
                self.save_geometry();
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.notice = Some(format!("{}: {e}", t.restart_failed)),
        }
    }

    /// Version, copyright and license, above the save bar's separator.
    pub(super) fn about_line(ui: &mut egui::Ui) {
        // One line, never wrapped: the link is the app name (not the configurable one).
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.hyperlink_to(
                "ntfy-desktop-native",
                "https://github.com/JamDevLab/ntfy-desktop-native",
            );
            ui.label(
                RichText::new(format!(
                    " {} · © 2026 JamDevLab · Apache-2.0",
                    env!("CARGO_PKG_VERSION")
                ))
                .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
    }

    /// Save button and notice, pinned below the settings so every sub-tab shows them.
    pub(super) fn save_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.add_space(theme::GAP / 2.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(t.save).strong().color(theme::ON_ACCENT))
                        .fill(theme::ACCENT)
                        .min_size(egui::vec2(120.0, 32.0)),
                )
                .clicked()
            {
                self.save();
            }
            if let Some(n) = &self.notice {
                ui.label(RichText::new(n).color(theme::muted(ui.visuals().dark_mode)));
            }
        });
        ui.add_space(theme::GAP / 2.0);
    }
}

/// "Takes effect after restart" hint with a restart button; true if the button was clicked.
fn restart_hint(ui: &mut egui::Ui, t: &Strings, dark: bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t.restart_needed)
                .small()
                .color(theme::muted(dark)),
        );
        ui.button(t.restart_now).clicked()
    })
    .inner
}

/// Status dot color and hover text of one server card, same rules as `App::status_summary`.
fn server_state(
    t: &Strings,
    server: &Server,
    status: Option<&(bool, Option<String>)>,
) -> (egui::Color32, String) {
    match status {
        _ if server.stream_url(None).is_none() => (theme::WARN, t.idle.to_string()),
        Some((false, Some(e))) => (theme::BAD, format!("{}: {e}", t.offline)),
        Some((true, _)) => (theme::OK, t.connected_one.to_string()),
        _ => (theme::WARN, t.connecting.to_string()),
    }
}

/// Hour and minute pickers for minutes since midnight.
fn time_edit(ui: &mut egui::Ui, minutes: &mut u16) {
    let (mut h, mut m) = (*minutes / 60, *minutes % 60);
    ui.add(
        egui::DragValue::new(&mut h)
            .range(0..=23)
            .custom_formatter(|v, _| format!("{v:02}")),
    );
    ui.label(":");
    ui.add(
        egui::DragValue::new(&mut m)
            .range(0..=59)
            .speed(0.5)
            .custom_formatter(|v, _| format!("{v:02}")),
    );
    *minutes = h * 60 + m;
}
