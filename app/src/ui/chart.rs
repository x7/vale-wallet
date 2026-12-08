use std::hash::{Hash, Hasher};

use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::net::prices::Range;
use crate::theme::{self, BG, DIM, LINE_STRONG, MUTED, Weight};
use crate::ui::kit;

#[derive(Clone, Default)]
struct Anim {
    from: Vec<f32>,
    to: Vec<f32>,
    start: f64,
    key: u64,
}

pub struct Hover {
    pub value: f64,
    pub first: f64,
}

const DURATION: f64 = 0.6;

fn key_of(values: &[f64]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for v in values {
        v.to_bits().hash(&mut hasher);
    }

    hasher.finish()
}

fn normalize(values: &[f64]) -> Vec<f32> {
    let (lo, hi) = values.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let floor = hi.abs() * 0.004;
    if hi - lo <= 1e-12 {
        return vec![0.5; values.len()];
    }

    let span = (hi - lo).max(floor);
    let base = lo - (span - (hi - lo)) / 2.0;

    values.iter().map(|v| ((v - base) / span) as f32).collect()
}

fn ease(t: f64) -> f32 {
    (1.0 - (1.0 - t).powi(3)) as f32
}

fn shown(ui: &Ui, id: Id, values: &[f64]) -> Vec<f32> {
    let now = ui.input(|i| i.time);
    let key = key_of(values);
    let target = normalize(values);
    let mut anim: Anim = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if anim.key != key {
        let current = blend(&anim, now);
        anim.from = match current.len() == target.len() {
            true => current,
            false => vec![0.5; target.len()],
        };

        anim.to = target;
        anim.start = now;
        anim.key = key;
        ui.data_mut(|d| d.insert_temp(id, anim.clone()));
    }

    if now - anim.start < DURATION {
        ui.ctx().request_repaint();
    }

    blend(&anim, now)
}

fn blend(anim: &Anim, now: f64) -> Vec<f32> {
    let t = ease(((now - anim.start) / DURATION).clamp(0.0, 1.0));
    match anim.from.len() == anim.to.len() {
        true => anim.from.iter().zip(&anim.to).map(|(a, b)| a + (b - a) * t).collect(),
        false => anim.to.clone(),
    }
}

fn dotted(painter: &egui::Painter, y: f32, left: f32, right: f32) {
    let mut x = left;
    while x < right {
        painter.line_segment([pos2(x, y), pos2((x + 2.0).min(right), y)], Stroke::new(1.0, theme::alpha(DIM, 0.8)));
        x += 6.0;
    }
}

fn time_label(range: Range, time: f64) -> String {
    let local = chrono::DateTime::from_timestamp(time as i64, 0).map(|t| t.with_timezone(&chrono::Local));
    let fmt = match range {
        Range::Day => "%-I:%M %p",
        Range::Week | Range::Month => "%b %-d, %-I:%M %p",
        Range::Year | Range::All => "%b %-d, %Y",
    };

    local.map(|t| t.format(fmt).to_string()).unwrap_or_default()
}

pub fn chart(ui: &mut Ui, id: Id, values: &[f64], bounds: (f64, f64), range: Range, color: Color32, height: f32) -> Option<Hover> {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let plot = Rect::from_min_max(rect.min + vec2(0.0, 26.0), rect.max - vec2(0.0, 10.0));
    let painter = ui.painter_at(rect.expand(6.0));
    if values.len() < 2 {
        dotted(&painter, plot.center().y, plot.left(), plot.right());
        return None;
    }

    let norm = shown(ui, id, values);
    let n = norm.len();
    let x_at = |i: usize| plot.left() + plot.width() * i as f32 / (n - 1) as f32;
    let points: Vec<Pos2> = norm.iter().enumerate().map(|(i, v)| pos2(x_at(i), plot.bottom() - v * plot.height())).collect();

    dotted(&painter, points[0].y, plot.left(), plot.right());

    let hover_idx = resp.hover_pos().filter(|p| plot.x_range().contains(p.x)).map(|p| {
        let k = ((p.x - plot.left()) / plot.width() * (n - 1) as f32).round();
        (k.max(0.0) as usize).min(n - 1)
    });

    let split = hover_idx.unwrap_or(n - 1);
    painter.add(Shape::line(points[..=split].to_vec(), Stroke::new(2.0, color)));
    if split < n - 1 {
        painter.add(Shape::line(points[split..].to_vec(), Stroke::new(2.0, theme::alpha(color, 0.3))));
    }

    let idx = hover_idx?;
    let at = points[idx];
    painter.vline(at.x, plot.top() - 4.0..=plot.bottom(), Stroke::new(1.0, LINE_STRONG));
    painter.circle(at, 5.0, color, Stroke::new(2.5, BG));

    let time = bounds.0 + (bounds.1 - bounds.0) * idx as f64 / (n - 1) as f64;
    let label = time_label(range, time);
    let half = kit::galley(ui, label.clone(), 12.0, Weight::Medium, MUTED).size().x / 2.0;
    let x = at.x.clamp(rect.left() + half, rect.right() - half);
    kit::text_at(&painter, pos2(x, rect.top() + 8.0), Align2::CENTER_CENTER, label, 12.0, Weight::Medium, MUTED);

    Some(Hover { value: values[idx], first: values[0] })
}
