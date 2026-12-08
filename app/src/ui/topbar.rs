use egui::{Align, Align2, Context, CursorIcon, Frame, Layout, Order, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::{App, Modal, Onboarding, Page, kit};
use crate::theme::{self, BG, DIM, HOVER, LINE, LINE_STRONG, MUTED, PANEL, RAISED, TEXT, WARN, Weight};
use crate::vault::WalletKind;

const HEIGHT: f32 = 64.0;

pub fn wordmark(ui: &mut Ui) {
    let g = kit::galley(ui, "Vale", 18.0, Weight::Bold, TEXT);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 30.0, HEIGHT), Sense::hover());
    kit::logo(ui.painter(), Rect::from_min_size(pos2(rect.left(), rect.center().y - 11.0), vec2(22.0, 22.0)));
    ui.painter().galley(pos2(rect.left() + 31.0, rect.center().y - g.size().y / 2.0), g, TEXT);
}

fn nav_item(ui: &mut Ui, text: &str, active: bool) -> bool {
    let g = kit::galley(ui, text, 14.0, Weight::Semibold, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 4.0, HEIGHT), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || active, 0.12);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 2.0, rect.center().y - g.size().y / 2.0), g, theme::mix(MUTED, TEXT, hover));
    if active {
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.right_bottom()), kit::radius(1), TEXT);
    }

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn sync_status(app: &mut App, ui: &mut Ui) {
    let portfolio = match app.portfolio.as_ref() {
        Some(portfolio) => portfolio,
        None => return,
    };

    let busy = portfolio.busy();
    let errors = portfolio.errors.len();
    let tip = portfolio.errors.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
    let no_prices = !app.prices.loaded && app.prices.error.is_some();
    let (text, color) = match (busy, errors) {
        (true, _) => ("Syncing".to_string(), MUTED),
        (false, 0) if no_prices => ("Prices unavailable".to_string(), WARN),
        (false, 0) => ("Up to date".to_string(), DIM),
        (false, n) => (format!("{n} network{} unreachable", if_plural(n)), WARN),
    };

    let g = kit::galley(ui, text, 12.0, Weight::Medium, color);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, HEIGHT), Sense::click());
    let dot = pos2(rect.left() + 4.0, rect.center().y);
    match busy {
        true => kit::spinner(ui.painter(), dot, 5.0, MUTED),
        false => kit::status_dot(ui.painter(), dot, color),
    }

    ui.painter().galley(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, color);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let resp = match tip.is_empty() {
        true => resp.on_hover_text("Click to refresh"),
        false => resp.on_hover_text(tip),
    };

    if resp.clicked() && !busy {
        app.sync();
    }
}

fn if_plural(n: usize) -> &'static str {
    match n == 1 {
        true => "",
        false => "s",
    }
}

fn switcher_button(app: &mut App, ui: &mut Ui) -> Rect {
    let name = app.vault.as_ref().and_then(|v| v.active()).map(|w| w.name.clone()).unwrap_or_default();
    let g = kit::galley(ui, name.clone(), 14.0, Weight::Semibold, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 70.0, 38.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || app.switcher_open, 0.12);
    let painter = ui.painter();
    painter.rect(rect, kit::radius(19), theme::mix(PANEL, RAISED, hover), Stroke::new(1.0, theme::mix(LINE, LINE_STRONG, hover)), StrokeKind::Inside);
    kit::avatar(painter, Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), vec2(26.0, 26.0)), &name);
    painter.galley(pos2(rect.left() + 38.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    let chevron = Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), vec2(14.0, 14.0));
    kit::paint_icon(painter, &mut app.icons, "chevron-down", chevron, MUTED);
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        app.switcher_open = !app.switcher_open;
    }

    rect
}

pub fn show(app: &mut App, ctx: &Context) {
    let mut anchor = Rect::NOTHING;
    egui::TopBottomPanel::top("topbar").exact_height(HEIGHT).frame(Frame::new().fill(BG)).show_separator_line(false).show(ctx, |ui| {
        let full = ui.max_rect();
        ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0, LINE));
        let width = (full.width() - 64.0).min(1180.0);
        let left = full.center().x - width / 2.0;
        let bar = Rect::from_min_max(pos2(left, full.top()), pos2(left + width, full.bottom()));
        ui.scope_builder(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)), |ui| {
            wordmark(ui);
            ui.add_space(40.0);
            ui.spacing_mut().item_spacing.x = 26.0;
            let on_portfolio = matches!(app.page, Page::Portfolio | Page::Asset(_));
            if nav_item(ui, "Portfolio", on_portfolio) {
                app.page = Page::Portfolio;
            }

            if nav_item(ui, "Activity", app.page == Page::Activity) {
                app.page = Page::Activity;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if kit::icon_button(ui, &mut app.icons, "lock", "Lock").clicked() {
                    app.lock();
                    return;
                }

                if kit::icon_button(ui, &mut app.icons, "settings", "Settings").clicked() {
                    app.page = Page::Settings;
                }

                ui.add_space(8.0);
                anchor = switcher_button(app, ui);
                ui.add_space(14.0);
                sync_status(app, ui);
            });
        });
    });

    if app.switcher_open {
        switcher(app, ctx, anchor);
    }
}

fn wallet_row(app: &mut App, ui: &mut Ui, name: &str, detail: &str, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, kit::radius(8), HOVER);
    }

    kit::avatar(painter, Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(30.0, 30.0)), name);
    kit::text_at(painter, pos2(rect.left() + 48.0, rect.center().y - 9.0), Align2::LEFT_CENTER, name, 14.0, Weight::Semibold, TEXT);
    kit::text_at(painter, pos2(rect.left() + 48.0, rect.center().y + 10.0), Align2::LEFT_CENTER, detail, 12.0, Weight::Regular, MUTED);
    if active {
        kit::paint_icon(painter, &mut app.icons, "check", Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(16.0, 16.0)), TEXT);
    }

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn wallet_detail(kind: &WalletKind) -> String {
    match kind {
        WalletKind::Phrase { phrase, .. } => format!("Recovery phrase · {} words", phrase.split_whitespace().count()),
        WalletKind::Key { network, .. } => format!("Private key · {}", crate::registry::network(network).name),
    }
}

fn switcher(app: &mut App, ctx: &Context, anchor: Rect) {
    let wallets: Vec<(String, String, String)> = app
        .vault
        .as_ref()
        .map(|v| v.data.wallets.iter().map(|w| (w.id.clone(), w.name.clone(), wallet_detail(&w.kind))).collect())
        .unwrap_or_default();
    let active = app.vault.as_ref().and_then(|v| v.active()).map(|w| w.id.clone()).unwrap_or_default();

    let width = 300.0;
    let pos = pos2(anchor.right() - width, anchor.bottom() + 8.0);
    let area = egui::Area::new(egui::Id::new("switcher")).order(Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
        Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE_STRONG)).corner_radius(kit::radius(12)).inner_margin(6.0).show(ui, |ui| {
            ui.set_width(width - 12.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (id, name, detail) in &wallets {
                if wallet_row(app, ui, name, detail, *id == active) {
                    app.switch_wallet(ctx, id);
                }
            }

            ui.add_space(4.0);
            kit::divider(ui);
            ui.add_space(4.0);
            if menu_row(app, ui, "plus", "Add or import a wallet") {
                app.switcher_open = false;
                app.modal = Some(Modal::AddWallet(Box::new(Onboarding::new(true))));
            }

            if menu_row(app, ui, "settings", "Manage wallets") {
                app.switcher_open = false;
                app.page = Page::Settings;
            }
        });
    });

    let clicked_outside = ctx.input(|i| i.pointer.any_pressed()) && !ctx.is_pointer_over_area() || ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let over_anchor = ctx.pointer_latest_pos().is_some_and(|p| anchor.contains(p) || area.response.rect.contains(p));
    if clicked_outside && !over_anchor {
        app.switcher_open = false;
    }
}

fn menu_row(app: &mut App, ui: &mut Ui, icon: &str, text: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, kit::radius(8), HOVER);
    }

    kit::paint_icon(ui.painter(), &mut app.icons, icon, Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(16.0, 16.0)), MUTED);
    kit::text_at(ui.painter(), pos2(rect.left() + 48.0, rect.center().y), Align2::LEFT_CENTER, text, 14.0, Weight::Medium, TEXT);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
