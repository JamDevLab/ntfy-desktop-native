//! Publish bar: send a message to one of the configured topics.

use super::widgets::{icon_button, input, reveal};
use super::*;

impl App {
    /// (server index, topic, label) for every configured topic; the label names the host
    /// only when several servers are configured.
    pub(super) fn publish_targets(&self) -> Vec<(usize, String, String)> {
        let several = self
            .cfg
            .servers
            .iter()
            .filter(|s| !s.topics.is_empty())
            .count()
            > 1;
        let mut out = Vec::new();
        for (i, s) in self.cfg.servers.iter().enumerate() {
            let host = s.display_name();
            for t in s.topics.iter().filter(|t| !t.is_empty()) {
                let name = self.cfg.display_topic(t);
                let label = if several {
                    format!("{name} @ {host}")
                } else {
                    name.to_string()
                };
                out.push((i, t.clone(), label));
            }
        }
        out
    }

    pub(super) fn publish_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let targets = self.publish_targets();
        let sel = self.pub_target.min(targets.len() - 1);
        let mut send = false;
        ui.add_space(theme::GAP / 2.0);
        if let Some(e) = &self.pub_error {
            ui.label(
                RichText::new(format!("{}: {e}", t.send_failed))
                    .small()
                    .color(theme::bad_text(ui.visuals().dark_mode)),
            );
        }
        let open = self.pub_more;
        reveal(ui, "publish_more", open, |ui| {
            let o = &mut self.pub_opts;
            ui.horizontal(|ui| {
                ui.add(
                    input(&mut o.title)
                        .hint_text(t.title_hint)
                        .desired_width(ui.available_width() - theme::PUBLISH_PRIORITY_WIDTH),
                );
                egui::ComboBox::from_id_salt("publish_priority")
                    .width(theme::PUBLISH_PRIORITY_WIDTH - 2.0 * theme::GAP)
                    .selected_text(format!(
                        "{} ({})",
                        o.priority,
                        t.priorities[usize::from(o.priority - 1)]
                    ))
                    .show_ui(ui, |ui| {
                        for p in 1..=5u8 {
                            let name = format!("{p} ({})", t.priorities[usize::from(p - 1)]);
                            ui.selectable_value(&mut o.priority, p, name);
                        }
                    })
                    .response
                    .on_hover_text(t.priority);
            });
            ui.horizontal(|ui| {
                ui.add(
                    input(&mut o.tags)
                        .hint_text(t.tags_hint)
                        .desired_width(ui.available_width() - theme::PUBLISH_MARKDOWN_WIDTH),
                );
                ui.checkbox(&mut o.markdown, t.markdown);
            });
            // Multiline above the bar: Enter is a newline, Ctrl+Enter sends. The key is consumed
            // first, or the text field would insert a newline for it as well.
            let id = ui.make_persistent_id("publish_text");
            if ui.memory(|m| m.has_focus(id))
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
            {
                send = true;
            }
            egui::ScrollArea::vertical()
                .max_height(theme::PUBLISH_TEXT_MAX_HEIGHT)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.pub_text)
                            .id(id)
                            .margin(theme::INPUT_MARGIN)
                            .desired_rows(3)
                            .hint_text(t.message_hint_multiline)
                            .desired_width(f32::INFINITY),
                    );
                });
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("publish_topic")
                .width(theme::PUBLISH_TOPIC_WIDTH)
                .selected_text(&targets[sel].2)
                .show_ui(ui, |ui| {
                    for (i, (_, _, label)) in targets.iter().enumerate() {
                        ui.selectable_value(&mut self.pub_target, i, label);
                    }
                });
            // Right to left, so send and toggle sit at the right edge whether or not the text
            // field fills the middle (it moves above the bar while the options are open).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                send |= ui
                    .add_enabled(
                        !self.pub_sending,
                        egui::Button::new(format!("{} {}", icon::SEND, t.send)),
                    )
                    .clicked();
                let (glyph, hint) = if self.pub_more {
                    (icon::CHEVRON_DOWN, t.hide_options)
                } else {
                    (icon::TUNE, t.more_options)
                };
                if icon_button(ui, glyph, hint).clicked() {
                    self.pub_more = !self.pub_more;
                }
                if !self.pub_more {
                    let edit = ui.add(
                        input(&mut self.pub_text)
                            .hint_text(t.message_hint)
                            .desired_width(f32::INFINITY),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        send = true;
                        edit.request_focus();
                    }
                }
            });
        });
        ui.add_space(theme::GAP / 2.0);
        if send && !self.pub_sending && !self.pub_text.trim().is_empty() {
            let (server, topic, _) = targets[sel].clone();
            self.pub_sending = true;
            self.pub_error = None;
            self.pub_sent.clone_from(&self.pub_text);
            let _ = self.worker.send(UiCommand::Publish {
                server,
                topic,
                message: self.pub_text.clone(),
                opts: self.pub_opts.clone(),
            }); // worker gone only on shutdown
        }
    }
}
