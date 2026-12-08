use egui::{Align2, Context, Frame, Sense, Ui, pos2, vec2};
use zeroize::Zeroize;

use super::{App, Onboarding, Screen, kit};
use crate::theme::{BG, DOWN, MUTED, TEXT, Weight};
use crate::vault::{self, Vault};

#[derive(Default)]
pub struct Unlock {
    password: String,
    error: Option<String>,
    working: u8,
    restore: bool,
}

impl Drop for Unlock {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

fn logo(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
    kit::logo(ui.painter(), rect);
}

fn try_unlock(app: &mut App, ctx: &Context, lock: &mut Unlock) {
    match Vault::unlock(&lock.password) {
        Ok(vault) => {
            app.vault = Some(vault);
            app.open_wallet(ctx);
        }
        Err(_) => {
            lock.error = Some("That password didn't work".to_string());
            lock.password.zeroize();
            lock.password.clear();
        }
    }
}

fn restore_panel(app: &mut App, ui: &mut Ui, lock: &mut Unlock) {
    kit::panel(ui, 18.0, |ui| {
        kit::label(ui, "Restore with a recovery phrase", 15.0, Weight::Semibold, TEXT);
        ui.add_space(6.0);
        kit::paragraph(ui, "Vale can't recover a lost password. Restoring deletes the encrypted wallets on this computer so you can import them again from their recovery phrases or keys.", 13.0, MUTED);
        ui.add_space(14.0);
        let (cancel, erase) = kit::pair(ui, &mut app.icons, kit::Btn::new("Cancel", kit::Kind::Secondary), kit::Btn::new("Erase and restore", kit::Kind::Danger));
        if cancel {
            lock.restore = false;
        }

        if erase {
            let _ = vault::erase();
            app.set_screen(Screen::Welcome(Box::new(Onboarding::restore())));
        }
    });
}

fn form(app: &mut App, ui: &mut Ui, lock: &mut Unlock) {
    let out = kit::input(ui, &mut lock.password, kit::Input::new("unlock-pw", "Password").password(true).error(lock.error.is_some()));
    if out.resp.changed() {
        lock.error = None;
    }

    if !out.resp.has_focus() && lock.password.is_empty() && lock.error.is_none() {
        out.resp.request_focus();
    }

    if let Some(err) = &lock.error {
        ui.add_space(8.0);
        kit::label(ui, err, 13.0, Weight::Medium, DOWN);
    }

    ui.add_space(14.0);
    let enter = out.resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let label = match lock.working > 0 {
        true => "Unlocking",
        false => "Unlock",
    };

    let clicked = kit::Btn::new(label, kit::Kind::Primary).width(ui.available_width()).height(46.0).enabled(!lock.password.is_empty()).show(ui, &mut app.icons).clicked();
    if (clicked || enter) && !lock.password.is_empty() {
        lock.working = 1;
        ui.ctx().request_repaint();
    }

    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        if kit::link(ui, "Forgot your password?", 13.0, MUTED).clicked() {
            lock.restore = true;
        }
    });
}

pub fn show(app: &mut App, ctx: &Context, lock: &mut Unlock) {
    if lock.working == 2 {
        lock.working = 0;
        try_unlock(app, ctx, lock);
    }

    if lock.working == 1 {
        lock.working = 2;
        ctx.request_repaint();
    }

    egui::CentralPanel::default().frame(Frame::new().fill(BG)).show(ctx, |ui| {
        let full = ui.max_rect();
        kit::centered(ui, 360.0, |ui| {
            ui.add_space((full.height() * 0.22).max(40.0));
            ui.vertical_centered(|ui| {
                logo(ui);
                ui.add_space(22.0);
                kit::label(ui, "Welcome back", 28.0, Weight::Semibold, TEXT);
                ui.add_space(6.0);
                kit::label(ui, "Enter your password to unlock Vale.", 14.5, Weight::Regular, MUTED);
            });

            ui.add_space(28.0);
            match lock.restore {
                true => restore_panel(app, ui, lock),
                false => form(app, ui, lock),
            }
        });

        let version = format!("Vale {}", env!("CARGO_PKG_VERSION"));
        kit::text_at(ui.painter(), pos2(full.center().x, full.bottom() - 24.0), Align2::CENTER_CENTER, version, 12.0, Weight::Regular, crate::theme::DIM);
    });
}
