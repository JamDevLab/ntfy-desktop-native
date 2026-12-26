//! Message list: topic chips, message cards, the clear button and its animation.

use super::widgets::{card, icon_button, input};
use super::*;

impl App {
    pub(super) fn messages_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let mut topics: Vec<&str> = self
            .cfg
            .servers
            .iter()
            .flat_map(|s| &s.topics)
            .map(String::as_str)
            .collect();
        topics.sort_unstable();
        topics.dedup();
        let no_topics = topics.is_empty();
        let mut toggle_mute = None;
        let (shown, more) = split_pinned(&topics, self.cfg.pinned.as_deref());
        let mut pin_change: Option<Vec<String>> = None;
        let pinned = self.cfg.pinned.as_deref();
        let mut edit = |op: PinOp| pin_change = Some(apply_pin_op(&topics, pinned, op));
        let muted_topics = &self.cfg.notify.muted_topics;
        let cfg = &self.cfg;
        let unread = &self.unread;
        let mut rename = None;
        // Marker as text so mute state is not carried by color alone.
        let label_of = |topic: &str| {
            let name = cfg.display_topic(topic);
            if muted_topics.iter().any(|m| m == topic) {
                format!("{} {name}", icon::BELL_OFF)
            } else {
                name.to_string()
            }
        };
        let (problem, status_text) = self.status_summary();
        let mut open_settings = false;
        // The gear sits at the right edge of the first row; the chips wrap in the space left of it.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            open_settings = gear_button(ui, t, problem, &status_text);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let sp = ui.spacing_mut();
                    sp.button_padding = theme::CHIP_PAD;
                    sp.interact_size.y = theme::CHIP_HEIGHT;
                    sp.item_spacing = egui::vec2(theme::CHIP_GAP, theme::CHIP_GAP);
                    let chip = |text: String| RichText::new(text).size(theme::CHIP_SIZE);
                    // Hover is painted by `hover_fade` so it can fade; the menu inside keeps egui's.
                    let menu_hover = ui.visuals().widgets.hovered;
                    let accent = ui.visuals().hyperlink_color;
                    let hover_fill = theme::hover_fill(ui.visuals().dark_mode);
                    let hovered = &mut ui.visuals_mut().widgets.hovered;
                    hovered.weak_bg_fill = egui::Color32::TRANSPARENT;
                    hovered.bg_stroke = egui::Stroke::NONE;
                    hovered.expansion = 0.0;
                    if !topics.is_empty() {
                        hover_fade(ui, hover_fill, |ui| {
                            let selected = self.topic_filter.is_none();
                            let resp = ui.add(chip_button(
                                selected,
                                chip(t.all_topics.into()),
                                unread.total(),
                                accent,
                            ));
                            if resp.clicked() {
                                self.topic_filter = None;
                            }
                            resp
                        });
                        for (i, topic) in shown.iter().enumerate() {
                            let muted = muted_topics.iter().any(|m| m == topic);
                            let selected = self.topic_filter.as_deref() == Some(topic);
                            let resp = hover_fade(ui, hover_fill, |ui| {
                                ui.add(
                                    chip_button(
                                        selected,
                                        chip(label_of(topic)),
                                        unread.count(topic),
                                        accent,
                                    )
                                    .sense(egui::Sense::click_and_drag()),
                                )
                            });
                            if resp.clicked() {
                                self.topic_filter = Some(topic.clone());
                            }
                            resp.dnd_set_drag_payload(topic.clone());
                            if let Some(from) = resp.dnd_hover_payload::<String>()
                                && *from != *topic
                            {
                                ui.painter().rect_stroke(
                                    resp.rect,
                                    egui::CornerRadius::same(theme::CONTROL_RADIUS),
                                    egui::Stroke::new(theme::DROP_STROKE, theme::ACCENT),
                                    egui::StrokeKind::Outside,
                                );
                            }
                            if let Some(from) = resp.dnd_release_payload::<String>() {
                                edit(PinOp::MoveTo(&from, i));
                            }
                            resp.context_menu(|ui| {
                                if ui.button(if muted { t.unmute } else { t.mute }).clicked() {
                                    toggle_mute = Some(topic.clone());
                                    ui.close();
                                }
                                if ui
                                    .button(format!("{} {}", icon::PIN_OFF, t.unpin))
                                    .clicked()
                                {
                                    edit(PinOp::Unpin(topic));
                                    ui.close();
                                }
                                if ui.button(t.rename).clicked() {
                                    rename = Some(topic.clone());
                                    ui.close();
                                }
                                if i > 0 && ui.button(t.move_left).clicked() {
                                    edit(PinOp::MoveTo(topic, i - 1));
                                    ui.close();
                                }
                                if i + 1 < shown.len() && ui.button(t.move_right).clicked() {
                                    edit(PinOp::MoveTo(topic, i + 1));
                                    ui.close();
                                }
                            });
                        }
                        if !more.is_empty() {
                            // Name the selected topic on the button when it is hidden in the menu.
                            let hidden = self.topic_filter.as_ref().filter(|f| more.contains(f));
                            let mut text = chip(match hidden {
                                Some(f) => {
                                    format!("{} {}", cfg.display_topic(f), icon::CHEVRON_DOWN)
                                }
                                None => {
                                    format!("{} ({}) {}", t.more, more.len(), icon::CHEVRON_DOWN)
                                }
                            });
                            // Unread in the menu: the button gets the accent color like a selection.
                            if hidden.is_some() || unread.sum(more.iter().map(String::as_str)) > 0 {
                                text = text.color(ui.visuals().hyperlink_color).strong();
                            }
                            let more_resp = hover_fade(ui, hover_fill, |ui| {
                                ui.menu_button(text, |ui| {
                                    ui.visuals_mut().widgets.hovered = menu_hover;
                                    ui.spacing_mut().item_spacing =
                                        egui::vec2(theme::GAP / 2.0, 2.0);
                                    ui.spacing_mut().button_padding = theme::BUTTON_PAD;
                                    ui.spacing_mut().interact_size.y = theme::CONTROL_HEIGHT;
                                    egui::ScrollArea::vertical()
                                        .max_height(theme::MENU_MAX_HEIGHT)
                                        .show(ui, |ui| {
                                            for topic in &more {
                                                ui.horizontal(|ui| {
                                                    let selected =
                                                        self.topic_filter.as_ref() == Some(topic);
                                                    let size = egui::vec2(
                                                        theme::MENU_WIDTH
                                                            - theme::CONTROL_HEIGHT
                                                            - ui.spacing().item_spacing.x,
                                                        theme::CONTROL_HEIGHT,
                                                    );
                                                    if ui
                                                        .add(
                                                            chip_button(
                                                                selected,
                                                                RichText::new(label_of(topic)),
                                                                unread.count(topic),
                                                                accent,
                                                            )
                                                            .min_size(size),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.topic_filter = Some(topic.clone());
                                                        ui.close();
                                                    }
                                                    if icon_button(ui, icon::PIN, t.pin).clicked() {
                                                        edit(PinOp::Pin(topic));
                                                        ui.close();
                                                    }
                                                });
                                            }
                                        });
                                })
                                .response
                            });
                            // Wheel over the closed button steps through its topics.
                            if more_resp.hovered() {
                                let dy = ui.input(|i| {
                                    i.events
                                        .iter()
                                        .find_map(|e| match e {
                                            egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                            _ => None,
                                        })
                                        .unwrap_or(0.0)
                                });
                                if dy != 0.0 {
                                    let pos = self
                                        .topic_filter
                                        .as_ref()
                                        .and_then(|f| more.iter().position(|m| m == f));
                                    let next = match (pos, dy < 0.0) {
                                        (None, _) => 0,
                                        (Some(i), true) => (i + 1).min(more.len() - 1),
                                        (Some(i), false) => i.saturating_sub(1),
                                    };
                                    self.topic_filter = Some(more[next].clone());
                                }
                            }
                        }
                    }
                });
            });
        });
        if open_settings {
            self.tab = Tab::Settings;
        }
        if let Some(topic) = rename {
            let text = self
                .cfg
                .topic_labels
                .get(&topic)
                .cloned()
                .unwrap_or_default();
            self.renaming = Some((topic, text));
        }
        let mut label_change = None;
        if let Some((topic, text)) = &mut self.renaming {
            let resp = ui
                .add(
                    input(text)
                        .hint_text(format!("{topic}: {}", t.rename_hint))
                        .desired_width(f32::INFINITY),
                )
                .on_hover_text(t.rename_help);
            let (esc, enter) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                )
            });
            if enter {
                label_change = Some((topic.clone(), text.trim().to_string()));
            }
            if esc || enter || resp.lost_focus() {
                self.renaming = None;
            } else if !resp.has_focus() {
                resp.request_focus();
            }
        }
        // Clear sits beside the search box: in the wrapping chip row it was squeezed by the chips.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Always visible so the bar does not jump; clears only the selected topic.
                if icon_button(ui, icon::BROOM, t.clear).clicked() && self.clearing.is_none() {
                    let ids = self
                        .messages
                        .iter()
                        .filter(|e| self.topic_filter.as_ref().is_none_or(|f| *f == e.msg.topic))
                        .map(|e| e.msg.id.clone())
                        .collect();
                    self.clearing = Some((ui.input(|i| i.time), ids));
                }
                ui.add(
                    input(&mut self.search)
                        .hint_text(format!("{} {}", icon::MAGNIFY, t.search_hint))
                        .desired_width(f32::INFINITY),
                );
            });
        });
        if let Some((topic, label)) = label_change {
            // View-only like pins: no worker restart, and the settings draft stays in sync.
            for c in [&mut self.cfg, &mut self.draft.cfg] {
                if label.is_empty() {
                    c.topic_labels.remove(&topic);
                } else {
                    c.topic_labels.insert(topic.clone(), label.clone());
                }
            }
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        if let Some(list) = pin_change {
            // View-only setting: save without restarting the subscriptions or resetting the draft.
            self.draft.cfg.pinned = Some(list.clone());
            self.cfg.pinned = Some(list);
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        if let Some(topic) = toggle_mute {
            let mute = !self.cfg.notify.muted_topics.contains(&topic);
            self.apply_notify(|n| {
                n.muted_topics.retain(|m| *m != topic);
                if mute {
                    n.muted_topics.push(topic.clone());
                }
            });
        }
        let now = ui.input(|i| i.time);
        if let Some((t0, ids)) = &self.clearing
            && now - t0 >= f64::from(theme::ANIM_FADE + theme::ANIM_PANEL)
        {
            self.messages.retain(|e| !ids.contains(&e.msg.id));
            self.clearing = None;
            self.rewrite_cache();
        }
        if self.clearing.is_some() {
            ui.ctx().request_repaint(); // only while the animation runs
        }
        let dark = ui.visuals().dark_mode;
        let mut dismissed = None;
        if let Some((version, url)) = &self.update
            && self.cfg.update_check
            && *version != self.cfg.dismissed_update
        {
            card(ui, dark, Some((theme::ACCENT, 0.12)), |ui| {
                ui.horizontal(|ui| {
                    ui.hyperlink_to(t.update_available.replace("{}", version), url);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t.update_dismiss).clicked() {
                            dismissed = Some(version.clone());
                        }
                        if self.can_install {
                            let label = if self.update_busy {
                                t.update_installing
                            } else {
                                t.update_install
                            };
                            if ui
                                .add_enabled(!self.update_busy, egui::Button::new(label))
                                .clicked()
                            {
                                self.update_busy = true;
                                self.update_error = None;
                                #[cfg(windows)]
                                let _ = self.worker.send(UiCommand::InstallUpdate(version.clone()));
                            }
                        }
                    });
                });
                if let Some(e) = &self.update_error {
                    ui.colored_label(theme::bad_text(dark), format!("{}: {e}", t.update_failed));
                }
            });
        }
        let mut answer = None;
        if let Some(a) = &self.pending_action {
            card(ui, dark, Some((theme::WARN, 0.12)), |ui| {
                ui.label(RichText::new(t.confirm_local_request).strong());
                ui.label(&a.label);
                ui.label(RichText::new(a.request_line()).monospace());
                ui.horizontal(|ui| {
                    if ui.button(t.send).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t.cancel).clicked() {
                        answer = Some(false);
                    }
                });
            });
        }
        if let Some(yes) = answer
            && let Some(a) = self.pending_action.take()
            && yes
        {
            self.action_result = None;
            let _ = self.worker.send(UiCommand::Http(a));
        }
        let mut close_download = false;
        if let Some(d) = &self.download {
            card(ui, dark, None, |ui| {
                match d {
                    Download::Running(name) => {
                        ui.label(t.downloading.replace("{}", name));
                    }
                    Download::Done(path) => {
                        // The saved name, which may differ from the announced one.
                        let saved = path
                            .file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                        ui.label(
                            RichText::new(t.downloaded.replace("{}", &saved))
                                .color(theme::ok_text(dark)),
                        );
                    }
                    Download::Failed(name, e) => {
                        ui.label(
                            RichText::new(format!("{name}: {} ({e})", t.download_failed))
                                .color(theme::bad_text(dark)),
                        );
                    }
                }
                if !matches!(d, Download::Running(_)) {
                    ui.horizontal(|ui| {
                        if let Download::Done(path) = d
                            && ui.button(t.open_folder).clicked()
                            && let Some(dir) = path.parent()
                            && let Err(e) = open::that_detached(dir)
                        {
                            eprintln!("cannot open {}: {e}", dir.display());
                        }
                        if ui.button(t.update_dismiss).clicked() {
                            close_download = true;
                        }
                    });
                }
            });
        }
        if close_download {
            self.download = None;
        }
        if let Some(v) = dismissed {
            // View-only like pins: save without restarting the subscriptions.
            self.draft.cfg.dismissed_update = v.clone();
            self.cfg.dismissed_update = v;
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        if let Some((label, err)) = &self.action_result {
            match err {
                None => ui.label(
                    RichText::new(format!("{label}: {}", t.action_done))
                        .color(theme::ok_text(dark)),
                ),
                Some(e) => ui.label(
                    RichText::new(format!("{label}: {} ({e})", t.action_failed))
                        .color(theme::bad_text(dark)),
                ),
            };
        }
        let visible: Vec<&Entry> = self
            .messages
            .iter()
            .filter(|e| self.topic_filter.as_ref().is_none_or(|f| *f == e.msg.topic))
            .filter(|e| e.msg.matches(&self.search))
            .collect();
        if visible.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                let text = if no_topics {
                    t.empty_no_topics
                } else {
                    t.empty
                };
                ui.label(RichText::new(text).color(theme::muted(dark)));
            });
            return;
        }
        let mut fire = None;
        let mut delete = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // The gap between cards is the spacing alone; a second add_space made it 12.
                ui.spacing_mut().item_spacing.y = theme::CARD_GAP;
                for entry in visible {
                    let mut del = false;
                    let age = self.fresh.get(&entry.msg.id).map(|t0| now - t0);
                    // Clearing: slide right and fade (ANIM_FADE), then the height collapses
                    // (ANIM_PANEL) so the cards below glide up.
                    let clear_t = self
                        .clearing
                        .as_ref()
                        .filter(|(_, ids)| ids.contains(&entry.msg.id))
                        .map(|(t0, _)| (now - t0) as f32);
                    let height_id = ui.make_persistent_id(("clear_height", &entry.msg.id));
                    if let Some(el) = clear_t
                        && el >= theme::ANIM_FADE
                    {
                        let k = ((el - theme::ANIM_FADE) / theme::ANIM_PANEL).clamp(0.0, 1.0);
                        let full = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(0.0);
                        let gap = ui.spacing().item_spacing.y;
                        // The gap shrinks with the card, or it would pop away at the end.
                        ui.spacing_mut().item_spacing.y = gap * (1.0 - k);
                        ui.allocate_space(egui::vec2(
                            ui.available_width(),
                            full * (1.0 - egui::emath::easing::quadratic_in_out(k)),
                        ));
                        ui.spacing_mut().item_spacing.y = gap;
                        continue;
                    }
                    let mut rect = ui.available_rect_before_wrap();
                    if let Some(el) = clear_t {
                        let k = egui::emath::easing::quadratic_in(el / theme::ANIM_FADE);
                        rect = rect.translate(egui::vec2(rect.width() * k, 0.0));
                    }
                    let card = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        if let Some(el) = clear_t {
                            ui.set_opacity(1.0 - (el / theme::ANIM_FADE).clamp(0.0, 1.0));
                        }
                        if let Some(age) = age {
                            let fade = (age as f32 / theme::ANIM_FADE).clamp(0.0, 1.0);
                            ui.set_opacity(fade);
                            if fade < 1.0 {
                                ui.ctx().request_repaint();
                            }
                        }
                        message_card(ui, entry, &self.cfg, &self.previews, t, dark, &mut del)
                    });
                    if clear_t.is_some() {
                        ui.data_mut(|d| d.insert_temp(height_id, card.response.rect.height()));
                    }
                    fire = card.inner.or(fire.take());
                    if del {
                        delete = Some((entry.server.clone(), entry.msg.id.clone()));
                    }
                }
            });
        if let Some((server, id)) = delete {
            // Unread is 0 while the user clicks in the focused list, so nothing to adjust.
            if cache::remove(&mut self.messages, &server, &id) {
                self.rewrite_cache();
            }
        }
        if let Some(cmd) = fire {
            match &cmd {
                UiCommand::Http(a) if a.needs_confirm() => {
                    self.pending_action = Some(a.clone());
                    return; // nothing is sent before the user confirms
                }
                UiCommand::FetchImage { url, .. } => {
                    self.previews.insert(url.clone(), Preview::Loading);
                }
                UiCommand::Download { name, .. } => {
                    self.download = Some(Download::Running(name.clone()));
                }
                _ => self.action_result = None,
            }
            let _ = self.worker.send(cmd); // worker gone only on shutdown
        }
    }
}

/// A topic chip with the unread number (accent colored) after the label, if there is any.
/// `accent` is the accent as text in the current theme.
fn chip_button<'a>(
    selected: bool,
    label: RichText,
    unread: usize,
    accent: egui::Color32,
) -> egui::Button<'a> {
    if unread == 0 {
        return egui::Button::selectable(selected, (label, egui::Atom::grow()));
    }
    let badge = RichText::new(ntfy_desktop_native::unread::badge(unread))
        .size(theme::CHIP_SIZE)
        // A selected chip is filled with the accent, where the same color would vanish.
        .color(if selected { theme::ON_ACCENT } else { accent })
        .strong();
    egui::Button::selectable(selected, (label, egui::Atom::grow(), badge))
}

/// Gear that opens the settings. A red badge at its top right marks a server problem; the hover
/// text and the accessible label give the status in words, so color is not the only signal.
fn gear_button(ui: &mut egui::Ui, t: &Strings, problem: bool, status: &str) -> bool {
    let resp = icon_button(ui, icon::COG, &format!("{}\n{status}", t.settings));
    if problem {
        let center =
            resp.rect.right_top() + egui::vec2(-theme::STATUS_DOT / 2.0, theme::STATUS_DOT / 2.0);
        let painter = ui.painter();
        painter.circle_filled(center, theme::STATUS_DOT / 2.0, theme::BAD);
        painter.circle_stroke(
            center,
            theme::STATUS_DOT / 2.0,
            egui::Stroke::new(1.0, ui.visuals().panel_fill),
        );
    }
    resp.clicked()
}

/// Runs `add` (a chip) and paints a hover background behind it that fades with `ANIM_HOVER`;
/// the widget itself must have no hover fill of its own (see the visuals set by the caller).
fn hover_fade(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let slot = ui.painter().add(egui::Shape::Noop);
    let resp = add(ui);
    let t =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), theme::ANIM_HOVER);
    ui.painter().set(
        slot,
        egui::epaint::RectShape::filled(
            resp.rect,
            egui::CornerRadius::same(theme::CONTROL_RADIUS),
            fill.gamma_multiply(t),
        ),
    );
    resp
}

/// Returns what the worker should do if the user clicked an `http` action or "show image".
fn message_card(
    ui: &mut egui::Ui,
    entry: &Entry,
    cfg: &Config,
    previews: &HashMap<String, Preview>,
    t: &Strings,
    dark: bool,
    delete: &mut bool,
) -> Option<UiCommand> {
    let msg = &entry.msg;
    let mut fire = None;
    let (emojis, plain_tags) = split_tags(&msg.tags);
    let muted = theme::muted(dark);
    let label = cfg.topic_labels.get(&msg.topic).map(String::as_str);
    let marker = theme::priority_color(msg.priority, &cfg.priority_colors);
    let tint = if msg.priority == 5 {
        theme::URGENT_TINT
    } else {
        0.0
    };
    let response = card(ui, dark, marker.map(|c| (c, tint)), |ui| {
        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
        // Rows are as tall as their text, not the 28 px of a control.
        ui.spacing_mut().interact_size.y = 0.0;
        let title = msg.title.as_deref().unwrap_or(&msg.topic);
        let head = if emojis.is_empty() {
            title.to_string()
        } else {
            format!("{emojis} {title}")
        };
        let time = egui::WidgetText::from(
            RichText::new(format_time(msg.time))
                .size(theme::META_SIZE)
                .color(muted),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        );
        // Reserve the time's width first, so a long title wraps instead of widening the card.
        let title_width = ui.available_width() - time.size().x - ui.spacing().item_spacing.x;
        ui.horizontal_top(|ui| {
            ui.allocate_ui(egui::vec2(title_width, 0.0), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(head).strong().size(theme::TITLE_SIZE)).wrap(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(time);
            });
        });
        if let Some(text) = &msg.message {
            if msg.content_type.as_deref() == Some("text/markdown") {
                markdown_ui(ui, text);
            } else {
                plain_ui(ui, text);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new({
                    let topic = label.map_or_else(|| format!("#{}", msg.topic), str::to_string);
                    match cfg.servers.iter().find(|s| s.url == entry.server) {
                        Some(s) if cfg.show_server => format!("{topic} · {}", s.display_name()),
                        _ => topic,
                    }
                })
                .size(theme::META_SIZE)
                .color(muted),
            );
            if let Some(color) = marker {
                // A tinted badge: any user color stays readable, the text keeps the text color.
                let label = t.priorities[usize::from(msg.priority.clamp(1, 5) - 1)];
                egui::Frame::new()
                    .fill(theme::card_fill(dark).lerp_to_gamma(color, theme::BADGE_TINT))
                    .corner_radius(theme::CONTROL_RADIUS)
                    .inner_margin(egui::Margin::symmetric(4, 0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(theme::META_SIZE).strong());
                    });
            }
            for tag in plain_tags {
                ui.label(RichText::new(tag).size(theme::META_SIZE).color(muted));
            }
        });
        if let Some(url) = msg.click.as_deref().filter(|u| is_safe_link(u)) {
            ui.hyperlink_to(format!("{} {url}", icon::OPEN_IN_NEW), url)
                .on_hover_text(url);
        }
        if let Some(a) = &msg.attachment {
            ui.horizontal_wrapped(|ui| {
                let label = match a.size {
                    Some(size) => format!(
                        "{} {} · {} KB",
                        icon::PAPERCLIP,
                        a.name,
                        size.div_ceil(1024)
                    ),
                    None => format!("{} {}", icon::PAPERCLIP, a.name),
                };
                if is_safe_link(&a.url) {
                    ui.hyperlink_to(label, &a.url).on_hover_text(&a.url);
                } else {
                    ui.label(label);
                }
                if is_http_url(&a.url) && icon_button(ui, icon::DOWNLOAD, t.download).clicked() {
                    fire = Some(UiCommand::Download {
                        server: entry.server.clone(),
                        url: a.url.clone(),
                        name: a.name.clone(),
                    });
                }
                if a.is_previewable() && is_http_url(&a.url) {
                    match previews.get(&a.url) {
                        None => {
                            // Only cards in view load, so a long history does not fetch everything.
                            // The worker call goes out once: the map holds Loading/Failed afterwards.
                            let auto = cfg.auto_images
                                && ntfy_desktop_native::preview::auto_allowed(
                                    &entry.server,
                                    &a.url,
                                )
                                && ui.is_rect_visible(ui.cursor());
                            if auto {
                                ui.ctx().request_repaint(); // `fire` keeps one command per frame
                            }
                            if ui.button(t.show_image).clicked() || auto {
                                fire = Some(UiCommand::FetchImage {
                                    server: entry.server.clone(),
                                    url: a.url.clone(),
                                });
                            }
                        }
                        Some(Preview::Loading) => {
                            ui.label(RichText::new(t.image_loading).color(muted));
                        }
                        Some(Preview::Failed(e)) => {
                            ui.label(
                                RichText::new(format!("{}: {e}", t.image_failed))
                                    .color(theme::bad_text(dark)),
                            );
                        }
                        Some(Preview::Ready(_)) => {}
                    }
                }
            });
            if let Some(Preview::Ready(tex)) = previews.get(&a.url)
                && a.is_previewable()
                && is_http_url(&a.url)
            {
                ui.add(egui::Image::new(tex).max_width(ui.available_width()));
            }
        }
        let buttons = msg.buttons();
        if !buttons.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for a in buttons {
                    // The target shows on hover: a label like "Open" could hide a request to any host.
                    let target = match a.action.as_str() {
                        "copy" => a.value.as_deref().unwrap_or(""),
                        _ => a.url.as_deref().unwrap_or("").trim(),
                    };
                    let hover = if a.action == "http" {
                        a.request_line()
                    } else {
                        target.to_string()
                    };
                    if ui.button(&a.label).on_hover_text(hover).clicked() {
                        match a.action.as_str() {
                            "view" => ui.ctx().open_url(egui::OpenUrl::new_tab(target)),
                            "copy" => ui.ctx().copy_text(target.to_string()),
                            _ => fire = Some(UiCommand::Http(a.clone())),
                        }
                    }
                }
            });
        }
    });
    response.context_menu(|ui| {
        if ui.button(t.copy_text).clicked() {
            let body = msg.message.as_deref().unwrap_or("");
            let body = if msg.content_type.as_deref() == Some("text/markdown") {
                markdown::plain_text(body)
            } else {
                body.to_string()
            };
            let text = match msg.title.as_deref().filter(|t| !t.is_empty()) {
                Some(title) => format!("{title}\n{body}"),
                None => body,
            };
            ui.ctx().copy_text(text.trim().to_string());
            ui.close();
        }
        if let Some(url) = msg.click.as_deref().filter(|u| is_safe_link(u))
            && ui.button(t.copy_link).clicked()
        {
            ui.ctx().copy_text(url.trim().to_string());
            ui.close();
        }
        if ui
            .button(format!("{} {}", icon::DELETE, t.delete))
            .clicked()
        {
            *delete = true;
            ui.close();
        }
    });
    fire
}

/// Spans of one block as labels and links in a wrapping row, without gaps between them.
fn spans_ui(ui: &mut egui::Ui, spans: &[Span], heading: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for s in spans {
            let mut text = RichText::new(&s.text);
            if heading {
                text = text.heading().strong();
            }
            if s.bold {
                text = text.strong();
            }
            if s.italic {
                text = text.italics();
            }
            if s.code {
                text = text.code();
            }
            match &s.link {
                Some(url) => ui.hyperlink_to(text, url).on_hover_text(url),
                None => ui.label(text),
            };
        }
    });
}

/// Plain message text with clickable bare URLs; without URLs it is one ordinary label.
fn plain_ui(ui: &mut egui::Ui, text: &str) {
    if !text.contains("http") || markdown::linkify(text).iter().all(|s| s.link.is_none()) {
        ui.label(text);
        return;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for line in text.lines() {
            spans_ui(ui, &markdown::linkify(line), false);
        }
    });
}

fn markdown_ui(ui: &mut egui::Ui, src: &str) {
    ui.spacing_mut().item_spacing.y = 0.0; // lines of one message sit close together
    for block in markdown::parse(src) {
        match block {
            Block::Heading(spans) => spans_ui(ui, &spans, true),
            Block::Para(spans) => spans_ui(ui, &spans, false),
            Block::Item { marker, spans } => {
                ui.horizontal_top(|ui| {
                    ui.label(marker);
                    ui.vertical(|ui| spans_ui(ui, &spans, false));
                });
            }
        }
    }
}

fn format_time(unix: i64) -> String {
    use chrono::{Local, TimeZone};
    let Some(time) = Local.timestamp_opt(unix, 0).single() else {
        return String::new();
    };
    if time.date_naive() == Local::now().date_naive() {
        time.format("%H:%M").to_string()
    } else {
        time.format("%d.%m. %H:%M").to_string()
    }
}
