use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};

pub const BG: Color32 = Color32::from_rgb(0x0e, 0x0f, 0x11);
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x15, 0x18);
pub const RAISED: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x21);
pub const HOVER: Color32 = Color32::from_rgb(0x20, 0x22, 0x27);
pub const LINE: Color32 = Color32::from_rgb(0x24, 0x27, 0x2c);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x34, 0x38, 0x3f);
pub const TEXT: Color32 = Color32::from_rgb(0xed, 0xee, 0xf0);
pub const MUTED: Color32 = Color32::from_rgb(0x95, 0x9b, 0xa4);
pub const DIM: Color32 = Color32::from_rgb(0x60, 0x66, 0x6e);
pub const UP: Color32 = Color32::from_rgb(0x3e, 0xcf, 0x8e);
pub const DOWN: Color32 = Color32::from_rgb(0xf2, 0x5f, 0x5c);
pub const WARN: Color32 = Color32::from_rgb(0xe8, 0xb3, 0x4b);

pub const RADIUS: u8 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
    Mono,
}

pub fn font(size: f32, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FontFamily::Proportional,
        Weight::Medium => FontFamily::Name("medium".into()),
        Weight::Semibold => FontFamily::Name("semibold".into()),
        Weight::Bold => FontFamily::Name("bold".into()),
        Weight::Mono => FontFamily::Monospace,
    };

    FontId::new(size, family)
}

pub fn trend(change: f64) -> Color32 {
    match change < 0.0 {
        true => DOWN,
        false => UP,
    }
}

pub fn alpha(color: Color32, a: f32) -> Color32 {
    color.gamma_multiply(a)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

fn add_font(fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]) {
    fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
}

fn family(fonts: &mut FontDefinitions, family: FontFamily, primary: &str, fallbacks: &[String]) {
    let mut list = vec![primary.to_string()];
    list.extend(fallbacks.iter().cloned());
    fonts.families.insert(family, list);
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    add_font(&mut fonts, "manrope-400", include_bytes!("../assets/fonts/Manrope-400.ttf"));
    add_font(&mut fonts, "manrope-500", include_bytes!("../assets/fonts/Manrope-500.ttf"));
    add_font(&mut fonts, "manrope-600", include_bytes!("../assets/fonts/Manrope-600.ttf"));
    add_font(&mut fonts, "manrope-700", include_bytes!("../assets/fonts/Manrope-700.ttf"));
    add_font(&mut fonts, "mono-400", include_bytes!("../assets/fonts/JetBrainsMono-400.ttf"));

    family(&mut fonts, FontFamily::Proportional, "manrope-400", &fallbacks);
    family(&mut fonts, FontFamily::Name("medium".into()), "manrope-500", &fallbacks);
    family(&mut fonts, FontFamily::Name("semibold".into()), "manrope-600", &fallbacks);
    family(&mut fonts, FontFamily::Name("bold".into()), "manrope-700", &fallbacks);
    family(&mut fonts, FontFamily::Monospace, "mono-400", &fallbacks);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    let visuals = &mut style.visuals;
    visuals.dark_mode = true;
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = RAISED;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = alpha(Color32::from_rgb(0x6b, 0x8a, 0xff), 0.45);
    visuals.selection.stroke.color = TEXT;
    visuals.text_cursor.stroke.color = TEXT;
    visuals.text_cursor.stroke.width = 1.5;
    visuals.widgets.noninteractive.bg_stroke.color = LINE;
    visuals.widgets.inactive.bg_fill = RAISED;
    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.window_stroke.color = LINE;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    style.interaction.selectable_labels = false;
    ctx.set_style(style);
}
