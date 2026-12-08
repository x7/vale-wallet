use egui::{Color32, Rect, Sense, Ui, vec2};
use qrcode::{Color, EcLevel, QrCode};

use super::modal::{Action, warning};
use super::{App, kit};
use crate::registry::{self, Asset, Family};
use crate::theme::{MUTED, TEXT, Weight};

fn qr(app: &mut App, ui: &mut Ui, asset: &Asset, data: &str) {
    let size = 232.0;
    let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
    let rect = Rect::from_center_size(outer.center(), vec2(size, size));
    let painter = ui.painter();
    painter.rect_filled(rect, kit::radius(14), Color32::WHITE);

    let code = match QrCode::with_error_correction_level(data, EcLevel::H) {
        Ok(code) => code,
        Err(_) => return,
    };

    let n = code.width();
    let quiet = 14.0;
    let cell = (size - quiet * 2.0) / n as f32;
    let origin = rect.min + vec2(quiet, quiet);
    for (idx, color) in code.to_colors().into_iter().enumerate() {
        if color == Color::Light {
            continue;
        }

        let (x, y) = ((idx % n) as f32, (idx / n) as f32);
        let module = Rect::from_min_size(origin + vec2(x * cell, y * cell), vec2(cell + 0.4, cell + 0.4));
        painter.rect_filled(module, 0.0, Color32::from_rgb(0x0e, 0x0f, 0x11));
    }

    let badge = Rect::from_center_size(rect.center(), vec2(52.0, 52.0));
    painter.rect_filled(badge, kit::radius(12), Color32::WHITE);
    kit::paint_coin(painter, &mut app.icons, asset, badge.shrink(7.0));
}

fn note(asset: &Asset) -> String {
    let net = asset.net();
    match (asset.is_token(), net.family) {
        (true, _) => format!("Only send {} on {} to this address. Tokens sent from another network can be lost.", asset.symbol, net.name),
        (false, Family::Evm) => format!("This address works on every EVM network, but only send {} on {} here to see it under this asset.", asset.symbol, net.name),
        _ => format!("Only send {} ({}) to this address. Other coins sent here may be lost.", asset.symbol, net.name),
    }
}

pub fn show(app: &mut App, ui: &mut Ui, asset: &'static Asset) -> Action {
    let address = app.portfolio.as_ref().and_then(|p| p.address(asset.network)).unwrap_or_default().to_string();
    ui.horizontal(|ui| {
        kit::network_chip(ui, &mut app.icons, asset.net());
    });

    ui.add_space(16.0);
    qr(app, ui, asset, &address);
    ui.add_space(18.0);

    kit::label(ui, "Your address", 12.0, Weight::Medium, MUTED);
    ui.add_space(4.0);
    let g = kit::wrapped(ui, address.clone(), 14.0, Weight::Mono, TEXT, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    ui.painter().galley(rect.min, g, TEXT);
    ui.add_space(16.0);

    warning(app, ui, &note(asset));
    ui.add_space(16.0);

    let copy = kit::Btn::new("Copy address", kit::Kind::Primary).icon("copy");
    let explorer = kit::Btn::new("Explorer", kit::Kind::Secondary).icon("external-link");
    let (copy, explorer) = kit::pair(ui, &mut app.icons, copy, explorer);
    if copy {
        app.copy(ui.ctx(), &address, "Address");
    }

    if explorer {
        let _ = open::that(registry::explorer_address(asset.net(), &address));
    }

    Action::Stay
}
