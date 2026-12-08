use egui::{Align, Align2, Layout, Rect, Sense, Stroke, Ui, pos2, vec2};
use zeroize::Zeroize;

use super::modal::{Confirm, Modal, Reveal};
use super::{App, Onboarding, kit, topbar};
use crate::registry;
use crate::theme::{self, DOWN, MUTED, PANEL, TEXT, UP, Weight};
use crate::vault;

#[derive(Default)]
pub struct Form {
    rename: Option<(String, String)>,
    current: String,
    next: String,
    confirm: String,
    message: Option<(bool, String)>,
}

impl Drop for Form {
    fn drop(&mut self) {
        self.current.zeroize();
        self.next.zeroize();
        self.confirm.zeroize();
    }
}

struct WalletInfo {
    id: String,
    name: String,
    detail: String,
}

fn wallet_row(app: &mut App, ui: &mut Ui, info: &WalletInfo, active: bool, removable: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::hover());
    let inner = rect.shrink2(vec2(18.0, 0.0));
    kit::avatar(ui.painter(), Rect::from_center_size(pos2(inner.left() + 18.0, inner.center().y), vec2(36.0, 36.0)), &info.name);

    let renaming = app.settings.rename.as_ref().is_some_and(|(id, _)| *id == info.id);
    let text_x = inner.left() + 50.0;
    match renaming {
        true => rename_field(app, ui, Rect::from_min_max(pos2(text_x, inner.center().y - 20.0), pos2(inner.right() - 140.0, inner.center().y + 20.0))),
        false => {
            kit::text_at(ui.painter(), pos2(text_x, inner.center().y - 9.0), Align2::LEFT_CENTER, &info.name, 14.5, Weight::Semibold, TEXT);
            kit::text_at(ui.painter(), pos2(text_x, inner.center().y + 10.0), Align2::LEFT_CENTER, &info.detail, 12.5, Weight::Regular, MUTED);
        }
    }

    let buttons = Rect::from_min_max(pos2(inner.right() - 130.0, rect.top()), pos2(inner.right(), rect.bottom()));
    ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(Layout::right_to_left(Align::Center))).scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if removable && kit::icon_button(ui, &mut app.icons, "trash", "Remove").clicked() {
            app.modal = Some(Modal::Confirm(Confirm::Remove(info.id.clone(), info.name.clone())));
        }

        if kit::icon_button(ui, &mut app.icons, "eye", "Show recovery phrase or key").clicked() {
            app.modal = Some(Modal::Reveal(Box::new(Reveal::new(&info.id))));
        }

        if kit::icon_button(ui, &mut app.icons, "pencil", "Rename").clicked() {
            app.settings.rename = Some((info.id.clone(), info.name.clone()));
        }

        if active {
            ui.add_space(8.0);
            kit::chip(ui, "Active", UP);
        }
    });

    kit::row_line(ui, rect);
}

fn rename_field(app: &mut App, ui: &mut Ui, rect: Rect) {
    let (id, mut text) = match app.settings.rename.take() {
        Some(pair) => pair,
        None => return,
    };

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let out = kit::input(&mut child, &mut text, kit::Input::new("rename", "Wallet name").size(14.0));
    out.resp.request_focus();
    let commit = out.resp.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape));
    if !out.resp.lost_focus() {
        app.settings.rename = Some((id, text));
        return;
    }

    if commit && !text.trim().is_empty() {
        save_name(app, ui, &id, text.trim());
    }
}

fn save_name(app: &mut App, ui: &Ui, id: &str, name: &str) {
    let vault = match app.vault.as_mut() {
        Some(vault) => vault,
        None => return,
    };

    if let Some(w) = vault.data.wallets.iter_mut().find(|w| w.id == id) {
        w.name = name.to_string();
    }

    if let Err(err) = vault.save() {
        app.toast(ui.ctx(), format!("Couldn't save: {err}"));
    }
}

fn wallets(app: &mut App, ui: &mut Ui) {
    let list: Vec<WalletInfo> = app
        .vault
        .as_ref()
        .map(|v| v.data.wallets.iter().map(|w| WalletInfo { id: w.id.clone(), name: w.name.clone(), detail: topbar::wallet_detail(&w.kind) }).collect())
        .unwrap_or_default();
    let active = app.vault.as_ref().and_then(|v| v.active()).map(|w| w.id.clone()).unwrap_or_default();
    let removable = list.len() > 1;

    kit::section(ui, "Wallets", |ui| {
        for info in &list {
            wallet_row(app, ui, info, info.id == active, removable);
        }

        egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            if kit::Btn::new("Add or import a wallet", kit::Kind::Secondary).icon("plus").small().show(ui, &mut app.icons).clicked() {
                app.modal = Some(Modal::AddWallet(Box::new(Onboarding::new(true))));
            }
        });
    });
}

fn action_row(app: &mut App, ui: &mut Ui, title: &str, sub: &str, button: kit::Btn) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
    let inner = rect.shrink2(vec2(18.0, 0.0));
    kit::text_at(ui.painter(), pos2(inner.left(), inner.center().y - 10.0), Align2::LEFT_CENTER, title, 14.0, Weight::Semibold, TEXT);
    kit::text_at(ui.painter(), pos2(inner.left(), inner.center().y + 10.0), Align2::LEFT_CENTER, sub, 13.0, Weight::Regular, MUTED);
    let right = Rect::from_min_max(pos2(inner.center().x, rect.top()), pos2(inner.right(), rect.bottom()));

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)));

    button.show(&mut child, &mut app.icons).clicked()
}

fn change_password(app: &mut App, ui: &mut Ui) {
    let form = &mut app.settings;
    if form.next.chars().count() < 8 {
        form.message = Some((false, "New password needs at least 8 characters".to_string()));
        return;
    }

    if form.next != form.confirm {
        form.message = Some((false, "New passwords don't match".to_string()));
        return;
    }

    let vault = match app.vault.as_mut() {
        Some(vault) => vault,
        None => return,
    };

    if !vault.check_password(&form.current) {
        form.message = Some((false, "Current password is wrong".to_string()));
        return;
    }

    form.message = match vault.set_password(&form.next) {
        Ok(()) => Some((true, "Password updated".to_string())),
        Err(err) => Some((false, format!("Couldn't save: {err}"))),
    };

    form.current.zeroize();
    form.next.zeroize();
    form.confirm.zeroize();
    ui.ctx().request_repaint();
}

fn security(app: &mut App, ui: &mut Ui) {
    kit::section(ui, "Security", |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            kit::label(ui, "Change password", 14.0, Weight::Semibold, TEXT);
            kit::label(ui, "Your vault is re-encrypted with the new password.", 13.0, Weight::Regular, MUTED);
            ui.add_space(10.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let width = 340.0_f32.min(ui.available_width());
            kit::input(ui, &mut app.settings.current, kit::Input::new("pw-current", "Current password").password(true).width(width));
            kit::input(ui, &mut app.settings.next, kit::Input::new("pw-next", "New password").password(true).width(width));
            kit::input(ui, &mut app.settings.confirm, kit::Input::new("pw-confirm", "Confirm new password").password(true).width(width));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = !app.settings.current.is_empty() && !app.settings.next.is_empty();
                if kit::Btn::new("Update password", kit::Kind::Secondary).small().enabled(ready).show(ui, &mut app.icons).clicked() {
                    change_password(app, ui);
                }

                if let Some((ok, msg)) = app.settings.message.clone() {
                    ui.add_space(10.0);
                    let color = match ok {
                        true => UP,
                        false => DOWN,
                    };

                    kit::label(ui, msg, 13.0, Weight::Medium, color);
                }
            });
        });

        kit::divider(ui);
        let lock = kit::Btn::new("Lock now", kit::Kind::Secondary).icon("lock").small();
        if action_row(app, ui, "Lock Vale", "Clears your keys from memory until you unlock again.", lock) {
            app.lock();
        }
    });
}

fn about(ui: &mut Ui) {
    let folder = vault::home();
    kit::section(ui, "About", |ui| {
        kit::kv_row(ui, "Version", &format!("Vale {} \u{00b7} {}", env!("CARGO_PKG_VERSION"), vale_core::core_version()));
        kit::kv_row(ui, "Networks", &format!("{} networks, {} assets", registry::NETWORKS.len(), registry::ASSETS.len()));
        kit::kv_row(ui, "Vault encryption", "Argon2id (64 MiB) + XChaCha20-Poly1305");
        let resp = kit::kv_row(ui, "Data folder", &folder.display().to_string()).on_hover_text("Open folder").on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            let _ = open::that(&folder);
        }

    });
}

fn danger(app: &mut App, ui: &mut Ui) {
    let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, theme::alpha(DOWN, 0.4))).corner_radius(kit::radius(theme::RADIUS));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let erase = kit::Btn::new("Erase everything", kit::Kind::Danger).small();
        if action_row(app, ui, "Erase this computer", "Deletes every wallet stored here. Back up your recovery phrases first.", erase) {
            app.modal = Some(Modal::Confirm(Confirm::Erase));
        }
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    kit::centered(ui, 760.0, |ui| {
        kit::heading(ui, "Settings", "Wallets, security and app data.");
        ui.add_space(24.0);
        ui.spacing_mut().item_spacing.y = 18.0;
        wallets(app, ui);
        security(app, ui);
        about(ui);
        kit::label(ui, "Danger zone", 14.0, Weight::Semibold, DOWN);
        danger(app, ui);
    });
}
