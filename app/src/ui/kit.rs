use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, CursorIcon, Galley, Id, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2};

use crate::icons::Icons;
use crate::registry::{self, Asset};
use crate::theme::{self, BG, DIM, DOWN, HOVER, LINE, LINE_STRONG, MUTED, PANEL, RAISED, TEXT, Weight};

pub fn radius(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

pub fn galley(ui: &Ui, text: impl Into<String>, size: f32, weight: Weight, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.into(), theme::font(size, weight), color)
}

pub fn wrapped(ui: &Ui, text: impl Into<String>, size: f32, weight: Weight, color: Color32, width: f32) -> Arc<Galley> {
    ui.painter().layout(text.into(), theme::font(size, weight), color, width)
}

pub fn label(ui: &mut Ui, text: impl Into<String>, size: f32, weight: Weight, color: Color32) -> Response {
    let g = galley(ui, text, size, weight, color);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(rect.min, g, color);

    resp
}

pub fn paragraph(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) -> Response {
    let width = ui.available_width();
    let g = wrapped(ui, text, size, Weight::Regular, color, width);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, g.size().y), Sense::hover());
    ui.painter().galley(rect.min, g, color);

    resp
}

pub fn text_at(painter: &Painter, pos: Pos2, anchor: Align2, text: impl ToString, size: f32, weight: Weight, color: Color32) -> Rect {
    painter.text(pos, anchor, text, theme::font(size, weight), color)
}

pub fn paint_icon(painter: &Painter, icons: &mut Icons, name: &str, rect: Rect, tint: Color32) {
    if let Some(tex) = icons.svg(painter.ctx(), name, rect.width()) {
        painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    }
}

pub fn paint_coin(painter: &Painter, icons: &mut Icons, asset: &Asset, rect: Rect) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    match icons.coin(painter.ctx(), asset.icon) {
        Some(tex) => painter.image(tex.id(), rect, uv, Color32::WHITE),
        None => painter.circle_filled(rect.center(), rect.width() / 2.0, RAISED),
    };

    if !asset.needs_badge() {
        return;
    }

    let badge = rect.width() * 0.44;
    let center = rect.right_bottom() - vec2(badge * 0.32, badge * 0.32);
    painter.circle_filled(center, badge / 2.0 + 2.0, BG);
    let badge_rect = Rect::from_center_size(center, vec2(badge, badge));
    if let Some(tex) = icons.coin(painter.ctx(), asset.net().badge) {
        painter.image(tex.id(), badge_rect, uv, Color32::WHITE);
    }
}

pub fn coin(ui: &mut Ui, icons: &mut Icons, asset: &Asset, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_coin(ui.painter(), icons, asset, rect);

    resp
}

pub fn logo(painter: &Painter, rect: Rect) {
    let s = rect.width();
    painter.rect_filled(rect, radius((s * 0.28) as u8), TEXT);
    let hole = rect.center() - vec2(0.0, s * 0.08);
    painter.circle_filled(hole, s * 0.13, BG);
    let stem = Rect::from_center_size(hole + vec2(0.0, s * 0.17), vec2(s * 0.12, s * 0.26));
    painter.rect_filled(stem, radius((s * 0.04) as u8), BG);
}

pub fn avatar(painter: &Painter, rect: Rect, name: &str) {
    let palette = [
        Color32::from_rgb(0x4f, 0x6b, 0xd8),
        Color32::from_rgb(0x2f, 0x9e, 0x7a),
        Color32::from_rgb(0xc2, 0x6a, 0x3a),
        Color32::from_rgb(0x8a, 0x5c, 0xc9),
        Color32::from_rgb(0xb8, 0x4a, 0x6a),
    ];
    let hash = name.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let color = palette[hash as usize % palette.len()];
    painter.circle_filled(rect.center(), rect.width() / 2.0, theme::alpha(color, 0.25));
    painter.circle_stroke(rect.center(), rect.width() / 2.0 - 0.5, Stroke::new(1.0, theme::alpha(color, 0.6)));

    let initial = name.chars().next().unwrap_or('W').to_uppercase().to_string();
    text_at(painter, rect.center(), Align2::CENTER_CENTER, initial, rect.width() * 0.42, Weight::Semibold, TEXT);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub struct Btn<'a> {
    text: &'a str,
    kind: Kind,
    icon: Option<&'a str>,
    width: Option<f32>,
    height: f32,
    enabled: bool,
}

impl<'a> Btn<'a> {
    pub fn new(text: &'a str, kind: Kind) -> Self {
        Btn { text, kind, icon: None, width: None, height: 40.0, enabled: true }
    }

    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn small(mut self) -> Self {
        self.height = 32.0;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn colors(&self, hover: f32) -> (Color32, Color32, Color32) {
        match self.kind {
            Kind::Primary => (theme::mix(TEXT, Color32::WHITE, hover), BG, Color32::TRANSPARENT),
            Kind::Secondary => (theme::mix(RAISED, HOVER, hover), TEXT, LINE_STRONG),
            Kind::Ghost => (theme::alpha(RAISED, hover), TEXT, Color32::TRANSPARENT),
            Kind::Danger => (theme::alpha(DOWN, 0.08 + hover * 0.08), DOWN, theme::alpha(DOWN, 0.45)),
        }
    }

    pub fn show(self, ui: &mut Ui, icons: &mut Icons) -> Response {
        let size = self.height * 0.36 + 2.0;
        let font_size = match self.height < 36.0 {
            true => 13.0,
            false => 14.0,
        };

        let text = galley(ui, self.text, font_size, Weight::Semibold, TEXT);
        let icon_w = self.icon.map(|_| size + 8.0).unwrap_or(0.0);
        let content_w = text.size().x + icon_w;
        let width = self.width.unwrap_or(content_w + 32.0);
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };

        let (rect, resp) = ui.allocate_exact_size(vec2(width, self.height), sense);
        let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && self.enabled, 0.12);
        let (fill, fg, stroke) = self.colors(hover);
        let fade = match self.enabled {
            true => 1.0,
            false => 0.4,
        };

        let painter = ui.painter();
        painter.rect(rect, radius(8), theme::alpha(fill, fade), Stroke::new(1.0, theme::alpha(stroke, fade)), StrokeKind::Inside);
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(icon) = self.icon {
            paint_icon(painter, icons, icon, Rect::from_min_size(pos2(x, rect.center().y - size / 2.0), vec2(size, size)), theme::alpha(fg, fade));
            x += icon_w;
        }

        painter.galley_with_override_text_color(pos2(x, rect.center().y - text.size().y / 2.0), text, theme::alpha(fg, fade));

        match self.enabled {
            true => resp.on_hover_cursor(CursorIcon::PointingHand),
            false => resp,
        }
    }
}

pub fn pair(ui: &mut Ui, icons: &mut Icons, left: Btn, right: Btn) -> (bool, bool) {
    let half = (ui.available_width() - 10.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let a = left.width(half).show(ui, icons).clicked();
        let b = right.width(half).show(ui, icons).clicked();

        (a, b)
    })
    .inner
}

pub fn field_label(ui: &mut Ui, text: &str) {
    label(ui, text, 13.0, Weight::Semibold, MUTED);
    ui.add_space(6.0);
}

pub fn heading(ui: &mut Ui, title: &str, sub: &str) {
    label(ui, title, 28.0, Weight::Semibold, TEXT);
    ui.add_space(8.0);
    paragraph(ui, sub, 14.5, MUTED);
}

pub fn kv_row(ui: &mut Ui, key: &str, value: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    if ui.min_rect().top() + 60.0 < rect.top() {
        ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, LINE));
    }

    let inner = rect.shrink2(vec2(18.0, 0.0));
    text_at(ui.painter(), inner.left_center(), Align2::LEFT_CENTER, key, 13.5, Weight::Regular, MUTED);
    text_at(ui.painter(), inner.right_center(), Align2::RIGHT_CENTER, value, 13.5, Weight::Medium, TEXT);

    resp
}

pub fn icon_button(ui: &mut Ui, icons: &mut Icons, icon: &str, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    ui.painter().rect_filled(rect, radius(8), theme::alpha(RAISED, hover));
    let tint = theme::mix(MUTED, TEXT, hover);
    paint_icon(ui.painter(), icons, icon, Rect::from_center_size(rect.center(), vec2(17.0, 17.0)), tint);

    resp.on_hover_text(tooltip).on_hover_cursor(CursorIcon::PointingHand)
}

pub fn link(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    let g = galley(ui, text, size, Weight::Medium, color);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let tint = match resp.hovered() {
        true => TEXT,
        false => color,
    };

    ui.painter().galley_with_override_text_color(rect.min, g, tint);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub struct Input<'a> {
    pub id: Id,
    pub hint: &'a str,
    pub password: bool,
    pub mono: bool,
    pub rows: usize,
    pub error: bool,
    pub trailing: Option<&'a str>,
    pub width: Option<f32>,
    pub size: f32,
}

impl<'a> Input<'a> {
    pub fn new(id: impl std::hash::Hash, hint: &'a str) -> Self {
        Input { id: Id::new(id), hint, password: false, mono: false, rows: 1, error: false, trailing: None, width: None, size: 14.0 }
    }

    pub fn password(mut self, on: bool) -> Self {
        self.password = on;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    pub fn error(mut self, on: bool) -> Self {
        self.error = on;
        self
    }

    pub fn trailing(mut self, text: &'a str) -> Self {
        self.trailing = Some(text);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

pub struct InputOut {
    pub resp: Response,
    pub trailing_clicked: bool,
}

pub fn input(ui: &mut Ui, text: &mut String, opts: Input) -> InputOut {
    let width = opts.width.unwrap_or(ui.available_width());
    let line_h = opts.size * 1.45;
    let height = (line_h * opts.rows as f32 + 24.0).max(46.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());

    let focused = ui.memory(|m| m.has_focus(opts.id));
    let focus = ui.ctx().animate_bool_with_time(opts.id.with("focus"), focused, 0.15);
    let border = match opts.error {
        true => theme::alpha(DOWN, 0.8),
        false => theme::mix(LINE, theme::alpha(TEXT, 0.55), focus),
    };

    ui.painter().rect(rect, radius(8), RAISED, Stroke::new(1.0, border), StrokeKind::Inside);

    let mut trailing_clicked = false;
    let mut inner = rect.shrink2(vec2(14.0, 0.0));
    if let Some(label) = opts.trailing {
        let g = galley(ui, label, 13.0, Weight::Semibold, MUTED);
        let pill = Rect::from_min_size(pos2(rect.right() - g.size().x - 26.0, rect.center().y - 14.0), vec2(g.size().x + 16.0, 28.0));
        let resp = ui.interact(pill, opts.id.with("trailing"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let fill = match resp.hovered() {
            true => HOVER,
            false => PANEL,
        };

        ui.painter().rect(pill, radius(6), fill, Stroke::new(1.0, LINE), StrokeKind::Inside);
        ui.painter().galley_with_override_text_color(pill.center() - g.size() / 2.0, g, TEXT);
        trailing_clicked = resp.clicked();
        inner.max.x = pill.left() - 8.0;
    }

    let weight = match opts.mono {
        true => Weight::Mono,
        false => Weight::Regular,
    };

    let font = theme::font(opts.size, weight);
    let pad_y = (height - line_h * opts.rows as f32) / 2.0 - 1.0;
    let area = Rect::from_min_max(pos2(inner.left(), rect.top() + pad_y), pos2(inner.right(), rect.bottom() - pad_y + 2.0));
    let hint = RichText::new(opts.hint).color(DIM).font(font.clone());
    let edit = match opts.rows > 1 {
        true => TextEdit::multiline(text).desired_rows(opts.rows),
        false => TextEdit::singleline(text),
    };

    let edit = edit.id(opts.id).frame(false).font(font).hint_text(hint).password(opts.password).desired_width(area.width()).text_color(TEXT).margin(vec2(0.0, 0.0));
    let resp = ui.new_child(UiBuilder::new().max_rect(area)).add(edit);

    InputOut { resp, trailing_clicked }
}

pub fn tabs(ui: &mut Ui, items: &[&str], selected: usize, size: f32) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for (i, item) in items.iter().enumerate() {
            if tab(ui, item, i == selected, size) {
                clicked = Some(i);
            }
        }
    });

    clicked
}

fn tab(ui: &mut Ui, text: &str, active: bool, size: f32) -> bool {
    let g = galley(ui, text, size, Weight::Semibold, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x, g.size().y + 12.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || active, 0.12);
    let color = theme::mix(MUTED, TEXT, hover);
    ui.painter().galley_with_override_text_color(rect.min, g, color);
    if active {
        let line = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.right_bottom());
        ui.painter().rect_filled(line, radius(1), TEXT);
    }

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn pill_tabs(ui: &mut Ui, items: &[&str], selected: usize, color: Color32) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, item) in items.iter().enumerate() {
            if pill(ui, item, i == selected, color) {
                clicked = Some(i);
            }
        }
    });

    clicked
}

fn pill(ui: &mut Ui, text: &str, active: bool, color: Color32) -> bool {
    let g = galley(ui, text, 13.0, Weight::Semibold, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 30.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let fill = match active {
        true => theme::alpha(color, 0.14),
        false => theme::alpha(RAISED, hover),
    };

    let fg = match active {
        true => color,
        false => theme::mix(MUTED, TEXT, hover),
    };

    ui.painter().rect_filled(rect, radius(7), fill);
    ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, fg);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn panel<R>(ui: &mut Ui, pad: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(radius(theme::RADIUS))
        .inner_margin(pad)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            body(ui)
        })
        .inner
}

pub fn section<R>(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(radius(theme::RADIUS))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            text_at(ui.painter(), pos2(head.left() + 18.0, head.center().y), Align2::LEFT_CENTER, title, 14.0, Weight::Semibold, TEXT);
            ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, LINE));
            body(ui)
        })
        .inner
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

pub fn row_line(ui: &Ui, rect: Rect) {
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, LINE));
}

pub fn sparkline(painter: &Painter, rect: Rect, values: &[f64], color: Color32) {
    if values.len() < 2 {
        return;
    }

    let (lo, hi) = values.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let span = (hi - lo).max(1e-12);
    let step = rect.width() / (values.len() - 1) as f32;
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(rect.left() + i as f32 * step, rect.bottom() - ((v - lo) / span) as f32 * rect.height()))
        .collect();

    painter.add(Shape::line(points, Stroke::new(1.5, color)));
}

pub fn spinner(painter: &Painter, center: Pos2, r: f32, color: Color32) {
    let t = painter.ctx().input(|i| i.time) as f32;
    let start = t * 5.0;
    let points: Vec<Pos2> = (0..=24).map(|i| {
        let a = start + i as f32 / 24.0 * 4.4;
        center + vec2(a.cos(), a.sin()) * r
    }).collect();

    painter.add(Shape::line(points, Stroke::new(2.0, color)));
    painter.ctx().request_repaint();
}

pub fn checkbox(ui: &mut Ui, icons: &mut Icons, value: &mut bool, text: &str) -> Response {
    let g = galley(ui, text, 14.0, Weight::Regular, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 22.0_f32.max(g.size().y)), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }

    let box_rect = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(18.0, 18.0));
    let on = ui.ctx().animate_bool_with_time(resp.id, *value, 0.12);
    ui.painter().rect(box_rect, radius(5), theme::mix(RAISED, TEXT, on), Stroke::new(1.0, theme::mix(LINE_STRONG, TEXT, on)), StrokeKind::Inside);
    if *value {
        paint_icon(ui.painter(), icons, "check", box_rect.shrink(3.0), BG);
    }

    ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, TEXT);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let g = galley(ui, text, 12.0, Weight::Semibold, color);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, radius(6), theme::alpha(color, 0.12));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);

    resp
}

pub fn network_chip(ui: &mut Ui, icons: &mut Icons, network: &registry::Network) -> Response {
    let g = galley(ui, network.name, 12.0, Weight::Medium, MUTED);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 24.0), Sense::hover());
    ui.painter().rect(rect, radius(12), RAISED, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let icon = Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0));
    if let Some(tex) = icons.coin(ui.ctx(), network.badge) {
        ui.painter().image(tex.id(), icon, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    ui.painter().galley(pos2(rect.left() + 25.0, rect.center().y - g.size().y / 2.0), g, MUTED);

    resp
}

pub fn centered<R>(ui: &mut Ui, width: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_rect_before_wrap();
    let w = width.min(avail.width());
    let left = avail.left() + (avail.width() - w) / 2.0;
    let rect = Rect::from_min_max(pos2(left, avail.top()), pos2(left + w, avail.bottom()));

    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(w);
        body(ui)
    })
    .inner
}

pub fn status_dot(painter: &Painter, center: Pos2, color: Color32) {
    painter.circle_filled(center, 3.5, color);
}

