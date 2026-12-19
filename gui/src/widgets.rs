//! The look of the window: fonts (Noto Sans, see assets/fonts/OFL.txt) and
//! a few controls egui does not have in this form: a button with its text
//! centred at any size, and a segmented choice ("Human | Computer").

use eframe::egui::{
    self, Align2, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, RichText, Sense, StrokeKind,
    TextStyle, Ui, Vec2, vec2,
};
use std::sync::Arc;

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(bold_family()).size(size)
}

/// Bold in the strongest text colour (titles, names).
pub fn title(ui: &Ui, text: impl Into<String>, size: f32) -> RichText {
    bold(text, size).color(ui.visuals().strong_text_color())
}

/// Noto Sans for all text, a bold cut for headings, and slightly larger
/// sizes on a phone.
pub fn install_fonts(ctx: &egui::Context, touch: bool) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "noto".into(),
        Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "noto-bold".into(),
        Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Bold.ttf"))),
    );
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "noto".into());
    let mut b = vec!["noto-bold".to_string()];
    b.extend(fallback);
    fonts.families.insert(bold_family(), b);
    ctx.set_fonts(fonts);

    let k = if touch { 1.1 } else { 1.0 };
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(21.0 * k, bold_family())),
            (TextStyle::Body, FontId::new(14.0 * k, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0 * k, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.5 * k, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0 * k, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// A button of exactly `size` with its text centred. `primary` fills it
/// with the accent colour (the main action).
pub fn wide_button(ui: &mut Ui, text: &str, size: Vec2, enabled: bool, primary: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let w = if enabled { ui.style().interact(&resp) } else { &visuals.widgets.noninteractive };
        let (mut fill, mut color) = (w.weak_bg_fill, w.text_color());
        if primary && enabled {
            fill = visuals.selection.bg_fill;
            color = visuals.selection.stroke.color;
            if resp.hovered() {
                fill = fill.gamma_multiply(1.2);
            }
        }
        if !enabled {
            fill = visuals.widgets.inactive.weak_bg_fill.gamma_multiply(0.5);
            color = color.gamma_multiply(0.6);
        }
        let radius = (size.y * 0.22).min(10.0);
        ui.painter().rect(rect, radius, fill, w.bg_stroke, StrokeKind::Inside);
        let font = fitting(ui, text, (size.y * 0.36).clamp(13.0, 17.0), rect.width() - 10.0);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    }
    resp
}

/// The bold font at `size`, or smaller if `text` would be wider than `width`.
fn fitting(ui: &Ui, text: &str, size: f32, width: f32) -> FontId {
    let mut font = FontId::new(size, bold_family());
    let wide = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), Default::default()).size().x);
    if wide > width {
        font.size *= width / wide;
    }
    font
}

/// Choose one of `options`, shown side by side across the full width.
/// Returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let height = ui.spacing().interact_size.y.max(28.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let visuals = ui.visuals().clone();
    let enabled = ui.is_enabled();
    let radius = (height * 0.25).min(8.0);
    ui.painter().rect_filled(rect, radius, visuals.extreme_bg_color);
    let seg = rect.width() / options.len() as f32;
    let base = ui.scope_id().with(id);
    let mut changed = false;
    // one font size for all labels: the size the longest one fits at
    let size = ui.style().text_styles[&TextStyle::Button].size;
    let font = options
        .iter()
        .map(|(_, label)| fitting(ui, label, size, seg - 14.0))
        .min_by(|a, b| a.size.total_cmp(&b.size))
        .unwrap_or_else(|| FontId::new(size, bold_family()));
    for (i, (v, label)) in options.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + vec2(seg * i as f32, 0.0), vec2(seg, height));
        let resp = ui.interact(r, base.with(i), if enabled { Sense::click() } else { Sense::hover() });
        let selected = *value == *v;
        let inner = r.shrink(3.0);
        let mut color = visuals.widgets.inactive.text_color();
        if selected {
            ui.painter().rect_filled(inner, radius - 1.0, visuals.selection.bg_fill);
            color = visuals.selection.stroke.color;
        } else if resp.hovered() && enabled {
            ui.painter().rect_filled(inner, radius - 1.0, visuals.widgets.hovered.weak_bg_fill);
        }
        if !enabled {
            color = color.gamma_multiply(0.5);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *label, font.clone(), color);
        if resp.clicked() && !selected {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// A setting on one line: its name on the left in a fixed width column,
/// the control after it.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let h = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(vec2(64.0, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(64.0);
            ui.label(RichText::new(label).color(ui.visuals().weak_text_color()));
        });
        add(ui)
    })
    .inner
}

/// A slider over the rest of the line with its value written after it.
pub fn slider_with_value(ui: &mut Ui, value: &mut usize, max: usize, text: &str) -> bool {
    let value_w = 52.0;
    ui.spacing_mut().slider_width = (ui.available_width() - value_w - ui.spacing().item_spacing.x).max(60.0);
    let changed = ui.add(egui::Slider::new(value, 0..=max).show_value(false)).changed();
    ui.allocate_ui_with_layout(
        vec2(value_w, ui.spacing().interact_size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| ui.label(bold(text, ui.style().text_styles[&TextStyle::Body].size)),
    );
    changed
}

/// A slider with an editable number after it (click to type, or drag).
/// Returns (slider moved, number changed).
pub fn slider_with_number(ui: &mut Ui, value: &mut usize, max: usize, number: egui::DragValue) -> (bool, bool) {
    let value_w = 72.0;
    ui.spacing_mut().slider_width = (ui.available_width() - value_w - ui.spacing().item_spacing.x).max(60.0);
    let slid = ui.add(egui::Slider::new(value, 0..=max).show_value(false)).changed();
    let typed = ui
        .allocate_ui_with_layout(
            vec2(value_w, ui.spacing().interact_size.y),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| ui.add(number).changed(),
        )
        .inner;
    (slid, typed)
}

/// A section heading inside a dialog.
pub fn section(ui: &mut Ui, text: &str) {
    ui.label(bold(text, 13.0).color(ui.visuals().weak_text_color()));
}

/// The colour of the card behind a group of settings.
pub fn card(ui: &Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10.0)
        .inner_margin(10.0)
}
