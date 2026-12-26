//! Small drawing helpers shared by the views.

use super::*;

/// Shows `add` while `open`, growing and shrinking its height over `ANIM_PANEL` with the content
/// clipped (not squeezed), so the rows below slide instead of jumping. Closed costs nothing and
/// repaints stop with the animation. The full height is measured while open and kept in memory.
pub(super) fn reveal(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    open: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(salt);
    let t = ui.ctx().animate_bool_with_time(id, open, theme::ANIM_PANEL);
    if t <= 0.0 {
        return;
    }
    if t >= 1.0 {
        let height = ui.scope(add).response.rect.height();
        ui.data_mut(|d| d.insert_temp(id, height));
        return;
    }
    let Some(full) = ui.data(|d| d.get_temp::<f32>(id)) else {
        // Never measured: lay it out once unseen so the first frame does not jump.
        let rect = ui.available_rect_before_wrap();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).invisible());
        add(&mut child);
        ui.data_mut(|d| d.insert_temp(id, child.min_rect().height()));
        ui.ctx().request_repaint();
        return;
    };
    // Panels learn their height from the previous pass, so redo this one or the rows below
    // would trail the animation by a frame.
    if ui.ctx().current_pass_index() == 0 {
        ui.ctx().request_discard("panel height animates");
    }
    let width = ui.available_width();
    let height = full * egui::emath::easing::quadratic_in_out(t);
    // The gap to the next row grows with the panel, or it would pop in at the first frame.
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = gap * t;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.spacing_mut().item_spacing.y = gap;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(rect.min, egui::vec2(width, full))),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child);
}

/// Frameless icon-only button: tooltip for sighted users, the same text as accessible label.
/// Hover fades in a soft background and the accent color; keyboard focus draws an outline.
pub(super) fn icon_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::Vec2::splat(theme::CONTROL_HEIGHT),
        egui::Sense::click(),
    );
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let hover = ui.ctx().animate_bool_with_time(
            resp.id.with("hover"),
            resp.hovered(),
            theme::ANIM_HOVER,
        );
        let v = ui.visuals();
        let radius = egui::CornerRadius::same(theme::CONTROL_RADIUS);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            radius,
            theme::hover_fill(v.dark_mode).gamma_multiply(hover),
        );
        if resp.has_focus() {
            painter.rect_stroke(rect, radius, v.selection.stroke, egui::StrokeKind::Inside);
        }
        let color = v
            .widgets
            .noninteractive
            .fg_stroke
            .color
            .lerp_to_gamma(v.hyperlink_color, hover);
        // Centered by the glyph's ink, not its line box: icon fonts sit off-center in the latter.
        let galley = painter.layout_no_wrap(
            glyph.into(),
            egui::FontId::proportional(theme::ICON_SIZE),
            color,
        );
        let ink_center = galley.rows.first().and_then(|r| {
            let g = r.glyphs.first()?;
            Some(r.pos + g.pos.to_vec2() + g.uv_rect.offset + g.uv_rect.size / 2.0)
        });
        let origin = rect.center()
            - ink_center
                .unwrap_or(galley.size().to_pos2() / 2.0)
                .to_vec2();
        painter.galley(origin, galley, color);
    }
    resp
}

/// Color field: a rounded swatch; clicking opens preset colors and a full picker below them.
/// `label` names it for screen readers. Returns true when the color changed.
pub(super) fn color_swatch(ui: &mut egui::Ui, color: &mut egui::Color32, label: &str) -> bool {
    let hex = |c: egui::Color32| ntfy_desktop_native::config::to_hex([c.r(), c.g(), c.b()]);
    let (rect, resp) = ui.allocate_exact_size(theme::SWATCH_SIZE, egui::Sense::click());
    let name = format!("{label}, {}", hex(*color));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let radius = egui::CornerRadius::same(theme::CONTROL_RADIUS);
    let stroke = if resp.has_focus() {
        egui::Stroke::new(2.0, ui.visuals().strong_text_color())
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.fg_stroke
    } else {
        ui.visuals().widgets.inactive.bg_stroke
    };
    ui.painter()
        .rect(rect, radius, *color, stroke, egui::StrokeKind::Inside);
    let mut changed = false;
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(theme::PICKER_WIDTH);
                for preset in theme::COLOR_PRESETS {
                    let (r, swatch) = ui.allocate_exact_size(
                        egui::Vec2::splat(theme::PRESET_SIZE),
                        egui::Sense::click(),
                    );
                    let selected = preset == *color;
                    swatch.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, selected, hex(preset))
                    });
                    let s = if selected || swatch.hovered() || swatch.has_focus() {
                        egui::Stroke::new(2.0, ui.visuals().strong_text_color())
                    } else {
                        egui::Stroke::NONE
                    };
                    ui.painter()
                        .rect(r, radius, preset, s, egui::StrokeKind::Inside);
                    if swatch.clicked() {
                        *color = preset;
                        changed = true;
                    }
                }
            });
            ui.separator();
            changed |= egui::widgets::color_picker::color_picker_color32(
                ui,
                color,
                egui::widgets::color_picker::Alpha::Opaque,
            );
        });
    changed
}

/// Single-line text field at the shared control height.
pub(super) fn input(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .margin(theme::INPUT_MARGIN)
        .min_size(egui::vec2(0.0, theme::CONTROL_HEIGHT))
        .align(egui::Align2::LEFT_CENTER)
}

/// A small heading and a card below it: one group of settings.
/// Settings group: a heading and its controls indented below it, no frame.
pub(super) fn section(
    ui: &mut egui::Ui,
    _dark: bool,
    title: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    section_heading(ui, title);
    indented(ui, add);
    ui.add_space(theme::GAP * 2.0);
}

pub(super) fn indented(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: theme::SECTION_INDENT,
            ..Default::default()
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

pub(super) fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(theme::SECTION_TITLE_SIZE)
            .strong(),
    );
}

/// Two-column grid for label and control, so the controls of a card line up.
pub(super) fn settings_grid(id: &'static str) -> egui::Grid {
    egui::Grid::new(id).spacing(egui::vec2(theme::GAP * 2.0, theme::ROW_GAP))
}

/// A framed card; `stripe` paints a thin accent bar on its left edge and tints the background
/// by the given share of its color (0 for none).
pub(super) fn card(
    ui: &mut egui::Ui,
    dark: bool,
    stripe: Option<(egui::Color32, f32)>,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let fill = theme::card_fill(dark);
    let fill = stripe.map_or(fill, |(c, share)| fill.lerp_to_gamma(c, share));
    // The click sense is registered before the content, so buttons inside still win;
    // it lets the caller attach a context menu to the whole card.
    let frame = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
        egui::Frame::new()
            .fill(fill)
            .corner_radius(theme::CARD_RADIUS)
            .inner_margin(theme::CARD_PAD)
            .stroke(theme::card_stroke(dark))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            })
    });
    if let Some((color, _)) = stripe {
        // Inset by the corner radius so the bar sits on the straight part of the edge.
        let r = frame.inner.response.rect;
        let inset = f32::from(theme::CARD_RADIUS);
        let bar = egui::Rect::from_min_max(
            egui::pos2(r.left(), r.top() + inset),
            egui::pos2(r.left() + theme::STRIPE_WIDTH, r.bottom() - inset),
        );
        ui.painter()
            .rect_filled(bar, theme::STRIPE_WIDTH / 2.0, color);
    }
    frame.response
}
