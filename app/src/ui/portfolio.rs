use egui::{Align2, Color32, CursorIcon, Id, Rect, Sense, Ui, pos2, vec2};

use super::modal::{Modal, PickFor};
use super::{App, Page, chart, header_text, kit};
use crate::money;
use crate::net::prices::Range;
use crate::registry::{self, Asset};
use crate::state::{self, Holding};
use crate::theme::{self, DIM, HOVER, LINE, MUTED, RAISED, TEXT, Weight};

#[derive(Clone, Copy, Default)]
struct Tween {
    from: f64,
    to: f64,
    start: f64,
}

pub fn animated(ui: &Ui, id: Id, target: f64) -> f64 {
    let now = ui.input(|i| i.time);
    let mut tween: Tween = ui.data(|d| d.get_temp(id)).unwrap_or(Tween { from: target, to: target, start: -10.0 });
    let t = ((now - tween.start) / 0.5).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    let current = tween.from + (tween.to - tween.from) * eased;
    if (tween.to - target).abs() > 1e-9 {
        tween = Tween { from: current, to: target, start: now };
        ui.data_mut(|d| d.insert_temp(id, tween));
    }

    if t < 1.0 {
        ui.ctx().request_repaint();
    }

    current
}

pub fn range_row(app: &mut App, ui: &mut Ui, color: Color32) {
    let labels: Vec<&str> = Range::ALL.iter().map(|r| r.label()).collect();
    let selected = Range::ALL.iter().position(|r| *r == app.range).unwrap_or(1);
    if let Some(i) = kit::pill_tabs(ui, &labels, selected, color) {
        app.range = Range::ALL[i];
    }
}

pub fn change_line(ui: &mut Ui, delta: f64, base: f64, phrase: &str) {
    let delta = match delta.abs() < 0.005 {
        true => 0.0,
        false => delta,
    };

    let pct = match base.abs() > 1e-9 {
        true => delta / base * 100.0,
        false => 0.0,
    };

    let color = theme::trend(delta);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        kit::label(ui, format!("{} ({})", money::signed_fiat(delta), money::percent(pct)), 14.0, Weight::Semibold, color);
        kit::label(ui, phrase, 14.0, Weight::Regular, MUTED);
    });
}

fn balance_block(app: &mut App, ui: &mut Ui, holdings: &[Holding]) {
    let total = state::total(holdings);
    let (series, bounds, _) = state::portfolio_series(holdings, &app.prices, app.range, 160);
    let has_data = total > 0.0 && series.iter().any(|v| *v > 0.0);
    let first = series.first().copied().unwrap_or(0.0);
    let last = series.last().copied().unwrap_or(0.0);

    kit::label(ui, "Portfolio balance", 13.0, Weight::Medium, MUTED);
    ui.add_space(2.0);
    let header = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover()).0;
    ui.add_space(2.0);
    let change_pos = ui.cursor().min;
    ui.add_space(28.0);

    let busy = app.portfolio.as_ref().is_none_or(|p| p.busy());
    if holdings.is_empty() && !busy {
        kit::text_at(ui.painter(), header.left_center(), Align2::LEFT_CENTER, money::fiat(0.0), 46.0, Weight::Semibold, TEXT);
        kit::text_at(ui.painter(), change_pos + vec2(0.0, 11.0), Align2::LEFT_CENTER, "No funds yet", 14.0, Weight::Regular, MUTED);
        ui.add_space(18.0);
        empty_hero(app, ui);

        return;
    }

    let trend_delta = match has_data {
        true => last - first,
        false => 0.0,
    };

    let color = match has_data {
        true => theme::trend(trend_delta),
        false => DIM,
    };

    let values = match has_data {
        true => series,
        false => Vec::new(),
    };

    let hover = chart::chart(ui, Id::new("portfolio-chart"), &values, bounds, app.range, color, 300.0);
    let shown = match &hover {
        Some(h) => h.value,
        None => animated(ui, Id::new("portfolio-total"), total),
    };

    kit::text_at(ui.painter(), header.left_center(), Align2::LEFT_CENTER, money::fiat(shown), 46.0, Weight::Semibold, TEXT);
    let (delta, base, phrase) = match &hover {
        Some(h) => (h.value - h.first, h.first, ""),
        None => (trend_delta, first, app.range.phrase()),
    };

    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(change_pos, vec2(ui.available_width(), 22.0))));
    match app.prices.loaded {
        true => change_line(&mut line, delta, base, phrase),
        false => {
            kit::label(&mut line, "Waiting for prices", 14.0, Weight::Regular, MUTED);
        }
    }

    ui.add_space(10.0);
    range_row(app, ui, color);
}

fn empty_hero(app: &mut App, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
    ui.painter().rect_stroke(rect, kit::radius(theme::RADIUS), egui::Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let center = rect.center();
    ui.painter().circle_filled(center - vec2(0.0, 70.0), 26.0, RAISED);
    kit::paint_icon(ui.painter(), &mut app.icons, "wallet", Rect::from_center_size(center - vec2(0.0, 70.0), vec2(22.0, 22.0)), TEXT);
    kit::text_at(ui.painter(), center - vec2(0.0, 22.0), Align2::CENTER_CENTER, "Your wallet is ready", 18.0, Weight::Semibold, TEXT);
    let sub = format!("Receive crypto on any of the {} supported networks to get started.", registry::NETWORKS.len());
    kit::text_at(ui.painter(), center + vec2(0.0, 6.0), Align2::CENTER_CENTER, sub, 14.0, Weight::Regular, MUTED);

    let button = Rect::from_center_size(center + vec2(0.0, 58.0), vec2(150.0, 40.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button));
    let clicked = kit::Btn::new("Receive", kit::Kind::Primary).icon("arrow-down-left").width(150.0).show(&mut child, &mut app.icons).clicked();
    if clicked {
        app.modal = Some(Modal::Pick(PickFor::Receive, String::new()));
    }
}

pub struct Quote {
    pub price: String,
    pub change: String,
    pub color: Color32,
}

pub fn quote(app: &App, asset: &Asset) -> Quote {
    match app.prices.market(asset) {
        Some(m) => Quote { price: money::price(m.price), change: money::percent(m.change), color: theme::trend(m.change) },
        None => Quote { price: "\u{2014}".to_string(), change: String::new(), color: DIM },
    }
}

fn columns(rect: Rect) -> [Rect; 4] {
    let value_w = 150.0;
    let balance_w = 180.0;
    let price_w = 150.0;
    let right = rect.right() - 16.0;
    let value = Rect::from_min_max(pos2(right - value_w, rect.top()), pos2(right, rect.bottom()));
    let balance = Rect::from_min_max(pos2(value.left() - balance_w, rect.top()), pos2(value.left() - 12.0, rect.bottom()));
    let price = Rect::from_min_max(pos2(balance.left() - price_w, rect.top()), pos2(balance.left() - 12.0, rect.bottom()));
    let name = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top()), pos2(price.left() - 12.0, rect.bottom()));

    [name, price, balance, value]
}

fn table_header(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let [name, price, balance, value] = columns(rect);
    header_text(ui, name, "Asset", Align2::LEFT_CENTER);
    header_text(ui, price, "Price", Align2::RIGHT_CENTER);
    header_text(ui, balance, "Balance", Align2::RIGHT_CENTER);
    header_text(ui, value, "Value", Align2::RIGHT_CENTER);
    kit::row_line(ui, rect);
}

pub fn asset_name(app: &mut App, ui: &Ui, rect: Rect, asset: &Asset) {
    let icon = Rect::from_min_size(pos2(rect.left(), rect.center().y - 17.0), vec2(34.0, 34.0));
    kit::paint_coin(ui.painter(), &mut app.icons, asset, icon);
    let x = icon.right() + 14.0;
    kit::text_at(ui.painter(), pos2(x, rect.center().y - 9.0), Align2::LEFT_CENTER, asset.name, 14.5, Weight::Semibold, TEXT);
    let sub = format!("{} · {}", asset.symbol, asset.net().name);
    kit::text_at(ui.painter(), pos2(x, rect.center().y + 10.0), Align2::LEFT_CENTER, sub, 12.5, Weight::Regular, MUTED);
}

fn asset_row(app: &mut App, ui: &mut Ui, asset: &'static Asset, amount: u128, value: f64, total: f64) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), kit::radius(8), theme::alpha(HOVER, hover));
    let [name, price_col, balance_col, value_col] = columns(rect);
    asset_name(app, ui, name, asset);

    let q = quote(app, asset);
    let painter = ui.painter();
    kit::text_at(painter, pos2(price_col.right(), rect.center().y - 9.0), Align2::RIGHT_CENTER, q.price, 14.0, Weight::Medium, TEXT);
    kit::text_at(painter, pos2(price_col.right(), rect.center().y + 10.0), Align2::RIGHT_CENTER, q.change, 12.5, Weight::Medium, q.color);

    let balance = money::amount_with(amount, asset.decimals, asset.symbol);
    let balance_color = match amount > 0 {
        true => TEXT,
        false => DIM,
    };

    kit::text_at(painter, pos2(balance_col.right(), rect.center().y), Align2::RIGHT_CENTER, balance, 14.0, Weight::Medium, balance_color);
    let value_text = match app.prices.market(asset) {
        Some(_) => money::fiat(value),
        None => "\u{2014}".to_string(),
    };

    kit::text_at(painter, pos2(value_col.right(), rect.center().y - 9.0), Align2::RIGHT_CENTER, value_text, 14.0, Weight::Semibold, balance_color);
    let share = match total > 0.0 {
        true => format!("{:.1}%", value / total * 100.0),
        false => "—".to_string(),
    };

    kit::text_at(painter, pos2(value_col.right(), rect.center().y + 10.0), Align2::RIGHT_CENTER, share, 12.5, Weight::Regular, MUTED);
    kit::row_line(ui, rect);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn matches_search(asset: &Asset, search: &str) -> bool {
    let q = search.trim().to_lowercase();
    q.is_empty() || asset.name.to_lowercase().contains(&q) || asset.symbol.to_lowercase().contains(&q) || asset.net().name.to_lowercase().contains(&q)
}

fn assets_table(app: &mut App, ui: &mut Ui, holdings: &[Holding]) {
    let total = state::total(holdings);
    let start_tab = match holdings.is_empty() && app.holdings_tab == 0 && app.portfolio.as_ref().is_some_and(|p| !p.busy()) {
        true => 1,
        false => app.holdings_tab,
    };

    let top = ui.horizontal(|ui| {
        let tab = kit::tabs(ui, &["Holdings", "All assets"], start_tab, 15.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            kit::input(ui, &mut app.search, kit::Input::new("asset-search", "Search assets").width(220.0).size(13.0));
        });

        tab
    });

    app.holdings_tab = top.inner.unwrap_or(start_tab);
    ui.add_space(4.0);
    table_header(ui);

    let portfolio = match app.portfolio.as_ref() {
        Some(portfolio) => portfolio,
        None => return,
    };

    let rows: Vec<(&'static Asset, u128, f64)> = match app.holdings_tab {
        0 => holdings.iter().map(|h| (h.asset, h.amount, h.value)).collect(),
        _ => portfolio.assets().map(|a| (a, portfolio.balance(a), app.prices.value(a, portfolio.balance(a)))).collect(),
    };

    let loading = portfolio.chains.is_empty() && portfolio.busy();
    let rows: Vec<_> = rows.into_iter().filter(|(a, _, _)| matches_search(a, &app.search)).collect();
    if rows.is_empty() {
        empty_rows(app, ui, loading);
        return;
    }

    for (asset, amount, value) in rows {
        if asset_row(app, ui, asset, amount, value, total) {
            app.page = Page::Asset(asset.id);
        }
    }
}

fn empty_rows(app: &mut App, ui: &mut Ui, loading: bool) {
    if loading {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            kit::spinner(ui.painter(), rect.center(), 9.0, MUTED);
            kit::label(ui, "Loading balances from 16 networks", 13.0, Weight::Medium, MUTED);
            ui.add_space(40.0);
        });

        return;
    }

    let searching = !app.search.trim().is_empty();
    match searching {
        true => super::empty_state(app, ui, "search", "No matching assets", "Try a coin name, ticker or network."),
        false => super::empty_state(app, ui, "wallet", "Nothing here yet", "Receive crypto to see it in your portfolio."),
    }
}

fn actions(app: &mut App, ui: &mut Ui) {
    let (send, receive) = kit::panel(ui, 16.0, |ui| super::send_receive(app, ui, true));
    if send {
        app.modal = Some(Modal::Pick(PickFor::Send, String::new()));
    }

    if receive {
        app.modal = Some(Modal::Pick(PickFor::Receive, String::new()));
    }
}

fn allocation(ui: &mut Ui, holdings: &[Holding]) {
    let total = state::total(holdings);
    if total <= 0.0 {
        return;
    }

    kit::section(ui, "Allocation", |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
            let mut x = bar.left();
            for h in holdings {
                let w = (h.value / total) as f32 * bar.width();
                let seg = Rect::from_min_max(pos2(x, bar.top()), pos2((x + w - 2.0).max(x), bar.bottom()));
                ui.painter().rect_filled(seg, kit::radius(3), Color32::from_rgb(h.asset.color[0], h.asset.color[1], h.asset.color[2]));
                x += w;
            }

            ui.add_space(10.0);
            for h in holdings.iter().take(6) {
                legend_row(ui, h, total);
            }
        });
    });
}

fn legend_row(ui: &mut Ui, h: &Holding, total: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let color = Color32::from_rgb(h.asset.color[0], h.asset.color[1], h.asset.color[2]);
    ui.painter().circle_filled(pos2(rect.left() + 5.0, rect.center().y), 4.0, color);
    let label = format!("{} · {}", h.asset.symbol, h.asset.net().name);
    kit::text_at(ui.painter(), pos2(rect.left() + 18.0, rect.center().y), Align2::LEFT_CENTER, label, 13.0, Weight::Medium, TEXT);
    let share = h.value / total * 100.0;
    let pct = match share < 0.1 {
        true => "<0.1%".to_string(),
        false => format!("{share:.1}%"),
    };

    kit::text_at(ui.painter(), rect.right_center(), Align2::RIGHT_CENTER, pct, 13.0, Weight::Medium, MUTED);
}

fn market(app: &mut App, ui: &mut Ui) {
    let natives: Vec<&'static Asset> = registry::ASSETS.iter().filter(|a| !a.is_token() && !a.id.contains('-')).collect();
    kit::section(ui, "Market", |ui| {
        ui.add_space(4.0);
        for asset in natives {
            if market_row(app, ui, asset) {
                app.page = Page::Asset(asset.id);
            }
        }

        ui.add_space(4.0);
    });
}

fn market_row(app: &mut App, ui: &mut Ui, asset: &'static Asset) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    ui.painter().rect_filled(rect, kit::radius(0), theme::alpha(RAISED, hover));
    let inner = rect.shrink2(vec2(18.0, 0.0));
    let icon = Rect::from_min_size(pos2(inner.left(), inner.center().y - 13.0), vec2(26.0, 26.0));
    kit::paint_coin(ui.painter(), &mut app.icons, asset, icon);
    kit::text_at(ui.painter(), pos2(icon.right() + 12.0, inner.center().y - 8.0), Align2::LEFT_CENTER, asset.symbol, 13.5, Weight::Semibold, TEXT);
    kit::text_at(ui.painter(), pos2(icon.right() + 12.0, inner.center().y + 9.0), Align2::LEFT_CENTER, asset.name, 12.0, Weight::Regular, MUTED);

    let market = app.prices.market(asset).cloned().unwrap_or_default();
    let q = quote(app, asset);
    let spark = Rect::from_center_size(pos2(inner.center().x + 22.0, inner.center().y), vec2(64.0, 22.0));
    let step = (market.spark.len() / 40).max(1);
    let thin: Vec<f64> = market.spark.iter().step_by(step).copied().collect();
    kit::sparkline(ui.painter(), spark, &thin, theme::trend(market.change));
    kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y - 8.0), Align2::RIGHT_CENTER, q.price, 13.5, Weight::Semibold, TEXT);
    kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y + 9.0), Align2::RIGHT_CENTER, q.change, 12.0, Weight::Medium, q.color);
    ui.painter().hline(inner.x_range(), rect.bottom(), egui::Stroke::new(1.0, LINE));

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let holdings = match app.portfolio.as_ref() {
        Some(portfolio) => state::holdings(portfolio, &app.prices),
        None => return,
    };

    for h in &holdings {
        app.want_chart(h.asset.gecko, app.range);
    }

    let left = |app: &mut App, ui: &mut Ui| {
        balance_block(app, ui, &holdings);
        ui.add_space(36.0);
        assets_table(app, ui, &holdings);
    };

    let right = |app: &mut App, ui: &mut Ui| {
        actions(app, ui);
        allocation(ui, &holdings);
        market(app, ui);
    };

    super::columns(app, ui, left, right);
}
