use chrono::{Datelike, Local, TimeZone};
use egui::{Align2, CursorIcon, Rect, Sense, Ui, pos2, vec2};

use super::{App, kit};
use crate::money;
use crate::net::Activity;
use crate::registry;
use crate::theme::{self, DOWN, HOVER, MUTED, RAISED, TEXT, UP, WARN, Weight};

fn local(time: i64) -> chrono::DateTime<Local> {
    Local.timestamp_opt(time, 0).single().unwrap_or_else(Local::now)
}

fn day_label(time: i64) -> String {
    let date = local(time).date_naive();
    let today = Local::now().date_naive();
    let days = (today - date).num_days();

    match days {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ if date.year() == today.year() => local(time).format("%A, %b %-d").to_string(),
        _ => local(time).format("%b %-d, %Y").to_string(),
    }
}

fn title(item: &Activity) -> String {
    let asset = registry::asset(item.asset);
    match (item.amount < 0, item.failed) {
        (_, true) => format!("Failed {} transfer", asset.symbol),
        (true, _) => format!("Sent {}", asset.symbol),
        (false, _) => format!("Received {}", asset.symbol),
    }
}

fn subtitle(item: &Activity) -> String {
    let asset = registry::asset(item.asset);
    let time = local(item.time).format("%-I:%M %p").to_string();
    let other = match (item.counterparty.is_empty(), item.amount < 0) {
        (true, _) => String::new(),
        (false, true) => format!(" · to {}", money::short_address(&item.counterparty)),
        (false, false) => format!(" · from {}", money::short_address(&item.counterparty)),
    };

    format!("{time} · {}{other}", asset.net().name)
}

pub fn row(app: &mut App, ui: &mut Ui, item: &Activity) {
    let asset = registry::asset(item.asset);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), kit::radius(8), theme::alpha(HOVER, hover));

    let inner = rect.shrink2(vec2(14.0, 0.0));
    let icon = Rect::from_min_size(pos2(inner.left(), inner.center().y - 18.0), vec2(36.0, 36.0));
    kit::paint_coin(ui.painter(), &mut app.icons, asset, icon);
    let arrow_center = icon.right_bottom() - vec2(3.0, 3.0);
    ui.painter().circle_filled(arrow_center, 10.0, theme::BG);
    ui.painter().circle_filled(arrow_center, 8.5, RAISED);
    let arrow = match item.amount < 0 {
        true => "arrow-up-right",
        false => "arrow-down-left",
    };

    kit::paint_icon(ui.painter(), &mut app.icons, arrow, Rect::from_center_size(arrow_center, vec2(11.0, 11.0)), TEXT);

    let x = icon.right() + 14.0;
    kit::text_at(ui.painter(), pos2(x, inner.center().y - 9.0), Align2::LEFT_CENTER, title(item), 14.5, Weight::Semibold, TEXT);
    kit::text_at(ui.painter(), pos2(x, inner.center().y + 10.0), Align2::LEFT_CENTER, subtitle(item), 12.5, Weight::Regular, MUTED);

    let units = item.amount.unsigned_abs();
    let sign = match item.amount < 0 {
        true => "-",
        false => "+",
    };

    let color = match (item.failed, item.amount < 0) {
        (true, _) => MUTED,
        (false, true) => TEXT,
        (false, false) => UP,
    };

    let amount = format!("{sign}{}", money::amount_with(units, asset.decimals, asset.symbol));
    kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y - 9.0), Align2::RIGHT_CENTER, amount, 14.5, Weight::Semibold, color);
    let fiat = money::fiat(app.prices.value(asset, units));
    let status = status_text(item);
    let right_sub = match status {
        Some(s) => format!("{s} · {fiat}"),
        None => fiat,
    };

    let sub_color = match (item.pending, item.failed) {
        (true, _) => WARN,
        (_, true) => DOWN,
        _ => MUTED,
    };

    kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y + 10.0), Align2::RIGHT_CENTER, right_sub, 12.5, Weight::Regular, sub_color);

    if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("View on explorer").clicked() {
        let _ = open::that(registry::explorer_tx(asset.net(), &item.hash));
    }
}

fn status_text(item: &Activity) -> Option<&'static str> {
    if item.pending {
        return Some("Pending");
    }

    if item.failed {
        return Some("Failed");
    }

    None
}

fn date_header(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    kit::label(ui, text, 13.0, Weight::Semibold, MUTED);
    ui.add_space(2.0);
}

pub fn show(app: &mut App, ui: &mut Ui) {
    kit::centered(ui, 860.0, |ui| page(app, ui));
}

fn page(app: &mut App, ui: &mut Ui) {
    kit::heading(ui, "Activity", "Every transfer across your networks, newest first.");
    ui.add_space(18.0);

    if let Some(i) = kit::tabs(ui, &["All", "Received", "Sent"], app.activity_filter, 14.0) {
        app.activity_filter = i;
    }

    kit::divider(ui);
    let filter = app.activity_filter;
    let items: Vec<Activity> = app
        .portfolio
        .as_ref()
        .map(|p| p.activity().into_iter().filter(|a| keep(a, filter)).take(150).cloned().collect())
        .unwrap_or_default();

    if items.is_empty() {
        let busy = app.portfolio.as_ref().is_some_and(|p| p.busy());
        let (head, body) = match busy {
            true => ("Looking for transactions", "This can take a few seconds on the first sync."),
            false => ("No activity yet", "Transfers you send or receive will show up here."),
        };

        super::empty_state(app, ui, "clock", head, body);

        return;
    }

    ui.spacing_mut().item_spacing.y = 2.0;
    let mut last_day = String::new();
    for item in &items {
        let day = day_label(item.time);
        if day != last_day {
            date_header(ui, &day);
            last_day = day;
        }

        row(app, ui, item);
    }
}

fn keep(item: &Activity, filter: usize) -> bool {
    match filter {
        1 => item.amount > 0,
        2 => item.amount < 0,
        _ => true,
    }
}
