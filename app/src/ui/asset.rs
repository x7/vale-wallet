use egui::{Align2, CursorIcon, Id, Rect, Sense, Ui, vec2};

use super::modal::Modal;
use super::portfolio::{animated, change_line, range_row};
use super::{App, Page, activity, back_link, chart, kit};
use crate::money;
use crate::registry::{self, Asset};
use crate::state;
use crate::theme::{self, DIM, MUTED, TEXT, Weight};

fn price_series(app: &App, asset: &Asset) -> (Vec<f64>, (f64, f64)) {
    let points = state::price_points(&app.prices, asset, app.range).unwrap_or_default();

    if points.len() < 2 {
        return (Vec::new(), (0.0, 0.0));
    }

    let bounds = state::range_bounds(app.range, &points);

    (state::resample(&points, bounds.0, bounds.1, 160), bounds)
}

fn header(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        kit::coin(ui, &mut app.icons, asset, 44.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            kit::label(ui, asset.name, 24.0, Weight::Semibold, TEXT);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                kit::label(ui, asset.symbol, 13.0, Weight::Semibold, MUTED);
                kit::network_chip(ui, &mut app.icons, asset.net());
            });
        });
    });
}

fn price_block(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    let (series, bounds) = price_series(app, asset);
    let price = app.prices.price(asset);
    let first = series.first().copied().unwrap_or(price);
    let last = series.last().copied().unwrap_or(price);
    let color = match series.is_empty() {
        true => DIM,
        false => theme::trend(last - first),
    };

    let head = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover()).0;
    let line_pos = ui.cursor().min;
    ui.add_space(28.0);

    let hover = chart::chart(ui, Id::new(("asset-chart", asset.gecko)), &series, bounds, app.range, color, 280.0);
    let shown = match &hover {
        Some(h) => h.value,
        None => animated(ui, Id::new(("asset-price", asset.id)), price),
    };

    kit::text_at(ui.painter(), head.left_center(), Align2::LEFT_CENTER, money::price(shown), 40.0, Weight::Semibold, TEXT);
    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(line_pos, vec2(ui.available_width(), 22.0))));
    match &hover {
        Some(h) => change_line(&mut line, h.value - h.first, h.first, ""),
        None => change_line(&mut line, last - first, first, app.range.phrase()),
    }

    ui.add_space(10.0);
    range_row(app, ui, color);
}

fn balance_panel(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    let (amount, loaded) = match app.portfolio.as_ref() {
        Some(p) => (p.balance(asset), p.loaded(asset)),
        None => (0, false),
    };

    let value = app.prices.value(asset, amount);
    kit::panel(ui, 18.0, |ui| {
        kit::label(ui, "Your balance", 13.0, Weight::Medium, MUTED);
        ui.add_space(2.0);
        let text = match loaded {
            true => money::amount_with(amount, asset.decimals, asset.symbol),
            false => format!("— {}", asset.symbol),
        };

        kit::label(ui, text, 24.0, Weight::Semibold, TEXT);
        kit::label(ui, money::fiat(value), 14.0, Weight::Medium, MUTED);
        ui.add_space(12.0);
        let (send, receive) = super::send_receive(app, ui, amount > 0);
        if send {
            app.modal = Some(Modal::send(asset));
        }

        if receive {
            app.modal = Some(Modal::Receive(asset));
        }
    });
}

fn address_panel(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    let address = app.portfolio.as_ref().and_then(|p| p.address(asset.network)).unwrap_or_default().to_string();
    kit::section(ui, "Your address", |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            let width = ui.available_width();
            let g = kit::wrapped(ui, address.clone(), 13.0, Weight::Mono, TEXT, width);
            let (rect, _) = ui.allocate_exact_size(vec2(width, g.size().y), Sense::hover());
            ui.painter().galley(rect.min, g, TEXT);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if kit::Btn::new("Copy", kit::Kind::Secondary).icon("copy").small().show(ui, &mut app.icons).clicked() {
                    app.copy(ui.ctx(), &address, "Address");
                }

                if kit::Btn::new("Explorer", kit::Kind::Ghost).icon("external-link").small().show(ui, &mut app.icons).clicked() {
                    let _ = open::that(registry::explorer_address(asset.net(), &address));
                }
            });
        });
    });
}

fn about(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    let q = super::portfolio::quote(app, asset);
    kit::section(ui, "About", |ui| {
        kit::kv_row(ui, "Network", asset.net().name);
        kit::kv_row(ui, "Price", &q.price);
        kit::kv_row(ui, "24h change", &q.change);
        if let Some(contract) = asset.contract {
            let resp = kit::kv_row(ui, "Contract", &money::short_address(contract)).on_hover_text("Click to copy").on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() {
                app.copy(ui.ctx(), contract, "Contract");
            }
        }
    });
}

fn asset_activity(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    kit::label(ui, "Activity", 17.0, Weight::Semibold, TEXT);
    ui.add_space(6.0);
    let items: Vec<crate::net::Activity> = app
        .portfolio
        .as_ref()
        .map(|p| p.activity().into_iter().filter(|a| a.asset == asset.id).take(25).cloned().collect())
        .unwrap_or_default();

    if items.is_empty() {
        super::empty_state(app, ui, "clock", "No transactions yet", "Transfers in and out of this asset show up here.");
        return;
    }

    for item in &items {
        activity::row(app, ui, item);
    }
}

pub fn show(app: &mut App, ui: &mut Ui, asset: &'static Asset) {
    app.want_chart(asset.gecko, app.range);
    if back_link(app, ui, "Portfolio") {
        app.page = Page::Portfolio;
        return;
    }

    ui.add_space(18.0);
    header(app, ui, asset);
    ui.add_space(26.0);

    let left = |app: &mut App, ui: &mut Ui| {
        price_block(app, ui, asset);
        ui.add_space(36.0);
        asset_activity(app, ui, asset);
    };

    let right = |app: &mut App, ui: &mut Ui| {
        balance_panel(app, ui, asset);
        address_panel(app, ui, asset);
        about(app, ui, asset);
    };

    super::columns(app, ui, left, right);
}
