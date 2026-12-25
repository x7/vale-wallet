use egui::{Align, Align2, Color32, Context, CursorIcon, Frame, Id, Layout, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::onboarding::{self, Onboarding, Outcome};
use super::send::{self, SendFlow};
use super::{App, Screen, kit, receive};
use crate::money;
use crate::net::{FeeOption, Receipt};
use crate::registry::Asset;
use crate::theme::{self, HOVER, LINE_STRONG, MUTED, PANEL, TEXT, Weight};
use crate::vault::{self, WalletKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickFor {
    Send,
    Receive,
}

pub enum Confirm {
    Remove(String, String),
    Erase,
}

pub struct Reveal {
    id: String,
    password: String,
    secret: Option<String>,
    error: Option<String>,
}

impl Reveal {
    pub fn new(id: &str) -> Reveal {
        Reveal { id: id.to_string(), password: String::new(), secret: None, error: None }
    }
}

impl Drop for Reveal {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.password.zeroize();
        if let Some(secret) = self.secret.as_mut() {
            secret.zeroize();
        }
    }
}

pub enum Modal {
    Pick(PickFor, String),
    Receive(&'static Asset),
    Send(Box<SendFlow>),
    AddWallet(Box<Onboarding>),
    Reveal(Box<Reveal>),
    Confirm(Confirm),
}

impl Modal {
    pub fn send(asset: &'static Asset) -> Modal {
        Modal::Send(Box::new(SendFlow::new(asset)))
    }

    fn width(&self) -> f32 {
        match self {
            Modal::AddWallet(_) => 480.0,
            Modal::Send(_) => 460.0,
            Modal::Reveal(_) => 480.0,
            _ => 420.0,
        }
    }

    fn title(&self) -> String {
        match self {
            Modal::Pick(PickFor::Send, _) => "Send".to_string(),
            Modal::Pick(PickFor::Receive, _) => "Receive".to_string(),
            Modal::Receive(asset) => format!("Receive {}", asset.symbol),
            Modal::Send(flow) => format!("Send {}", flow.asset.symbol),
            Modal::AddWallet(_) => String::new(),
            Modal::Reveal(_) => "Show secret".to_string(),
            Modal::Confirm(Confirm::Remove(..)) => "Remove wallet".to_string(),
            Modal::Confirm(Confirm::Erase) => "Erase everything".to_string(),
        }
    }

    fn sticky(&self) -> bool {
        match self {
            Modal::Send(flow) => flow.busy(),
            _ => false,
        }
    }
}

pub enum Action {
    Stay,
    Close,
    Open(Modal),
}

fn header(app: &mut App, ui: &mut Ui, title: &str, closable: bool) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        kit::label(ui, title, 18.0, Weight::Semibold, TEXT);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = closable && kit::icon_button(ui, &mut app.icons, "x", "Close").clicked();
        });
    });

    ui.add_space(10.0);

    close
}

pub fn host(app: &mut App, ctx: &Context) {
    let mut modal = match app.modal.take() {
        Some(modal) => modal,
        None => return,
    };

    let width = modal.width();
    let title = modal.title();
    let sticky = modal.sticky();
    let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE_STRONG)).corner_radius(kit::radius(14)).inner_margin(24.0);
    let resp = egui::Modal::new(Id::new("modal")).frame(frame).backdrop_color(Color32::from_black_alpha(170)).show(ctx, |ui| {
        ui.set_width(width);
        if !title.is_empty() && header(app, ui, &title, !sticky) {
            return Action::Close;
        }

        body(app, ui, &mut modal)
    });

    let action = match resp.should_close() && !sticky {
        true => Action::Close,
        false => resp.inner,
    };

    match action {
        Action::Stay if app.modal.is_none() => app.modal = Some(modal),
        Action::Stay | Action::Close => {}
        Action::Open(next) => app.modal = Some(next),
    }
}

fn body(app: &mut App, ui: &mut Ui, modal: &mut Modal) -> Action {
    match modal {
        Modal::Pick(kind, search) => pick(app, ui, *kind, search),
        Modal::Receive(asset) => receive::show(app, ui, asset),
        Modal::Send(flow) => match send::show(app, ui, flow) {
            true => Action::Close,
            false => Action::Stay,
        },
        Modal::AddWallet(flow) => add_wallet(app, ui, flow),
        Modal::Reveal(state) => reveal(app, ui, state),
        Modal::Confirm(kind) => confirm(app, ui, kind),
    }
}

fn add_wallet(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) -> Action {
    let close = ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| kit::icon_button(ui, &mut app.icons, "x", "Close").clicked()).inner
    });

    if close.inner {
        return Action::Close;
    }

    match onboarding::body(app, ui, flow) {
        Some(Outcome::Done(record, password)) => {
            let ctx = ui.ctx().clone();
            app.finish_onboarding(&ctx, record, password);
            Action::Close
        }
        None => Action::Stay,
    }
}

fn pick(app: &mut App, ui: &mut Ui, kind: PickFor, search: &mut String) -> Action {
    kit::input(ui, search, kit::Input::new("pick-search", "Search coins and networks"));
    ui.add_space(8.0);

    let portfolio = match app.portfolio.as_ref() {
        Some(portfolio) => portfolio,
        None => return Action::Close,
    };

    let mut list: Vec<(&'static Asset, u128)> = portfolio
        .assets()
        .map(|a| (a, portfolio.balance(a)))
        .filter(|(_, amount)| kind == PickFor::Receive || *amount > 0)
        .filter(|(a, _)| super::portfolio::matches_search(a, search))
        .collect();
    list.sort_by(|a, b| app.prices.value(b.0, b.1).total_cmp(&app.prices.value(a.0, a.1)));

    if list.is_empty() {
        let text = match kind {
            PickFor::Send => "Nothing to send yet. Receive some crypto first.",
            PickFor::Receive => "No assets match that search.",
        };

        ui.add_space(30.0);
        ui.vertical_centered(|ui| kit::label(ui, text, 14.0, Weight::Regular, MUTED));
        ui.add_space(30.0);

        return Action::Stay;
    }

    let mut chosen = None;
    let height = (list.len() as f32 * 58.0).min(420.0);
    egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (asset, amount) in list {
            if pick_row(app, ui, asset, amount) {
                chosen = Some(asset);
            }
        }
    });

    match (chosen, kind) {
        (Some(asset), PickFor::Send) => Action::Open(Modal::send(asset)),
        (Some(asset), PickFor::Receive) => Action::Open(Modal::Receive(asset)),
        (None, _) => Action::Stay,
    }
}

fn pick_row(app: &mut App, ui: &mut Ui, asset: &'static Asset, amount: u128) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    ui.painter().rect_filled(rect, kit::radius(8), theme::alpha(HOVER, hover));
    let inner = rect.shrink2(vec2(10.0, 0.0));
    super::portfolio::asset_name(app, ui, inner, asset);
    if amount > 0 {
        let value = money::fiat(app.prices.value(asset, amount));
        kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y - 9.0), Align2::RIGHT_CENTER, money::amount(amount, asset.decimals), 14.0, Weight::Medium, TEXT);
        kit::text_at(ui.painter(), pos2(inner.right(), inner.center().y + 10.0), Align2::RIGHT_CENTER, value, 12.5, Weight::Regular, MUTED);
    }

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn reveal(app: &mut App, ui: &mut Ui, state: &mut Reveal) -> Action {
    let record = app.vault.as_ref().and_then(|v| v.data.wallets.iter().find(|w| w.id == state.id)).cloned();
    let record = match record {
        Some(record) => record,
        None => return Action::Close,
    };

    if let Some(secret) = state.secret.clone() {
        return show_secret(app, ui, &record.kind, &secret);
    }

    kit::paragraph(ui, format!("Enter your password to show the secret for \u{201c}{}\u{201d}.", record.name), 14.0, MUTED);
    ui.add_space(14.0);
    let out = kit::input(ui, &mut state.password, kit::Input::new("reveal-pw", "Password").password(true).error(state.error.is_some()));
    if let Some(err) = &state.error {
        ui.add_space(6.0);
        kit::label(ui, err, 13.0, Weight::Medium, theme::DOWN);
    }

    ui.add_space(16.0);
    let enter = out.resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let clicked = kit::Btn::new("Continue", kit::Kind::Primary).width(ui.available_width()).enabled(!state.password.is_empty()).show(ui, &mut app.icons).clicked();
    if !(clicked || enter) {
        return Action::Stay;
    }

    let ok = app.vault.as_ref().is_some_and(|v| v.check_password(&state.password));
    if !ok {
        state.error = Some("That password didn't work".to_string());
        return Action::Stay;
    }

    state.secret = Some(match &record.kind {
        WalletKind::Phrase { phrase, .. } => phrase.clone(),
        WalletKind::Key { key, .. } => key.clone(),
    });

    Action::Stay
}

fn show_secret(app: &mut App, ui: &mut Ui, kind: &WalletKind, secret: &str) -> Action {
    warning(app, ui, "Never share this. Anyone who has it can move your funds.");
    ui.add_space(14.0);
    match kind {
        WalletKind::Phrase { passphrase, .. } => {
            let words: Vec<&str> = secret.split_whitespace().collect();
            onboarding::word_grid(app, ui, &words, true);
            if !passphrase.is_empty() {
                ui.add_space(8.0);
                kit::label(ui, "This wallet also uses a passphrase.", 13.0, Weight::Regular, MUTED);
            }
        }
        WalletKind::Key { .. } => {
            kit::panel(ui, 14.0, |ui| {
                let g = kit::wrapped(ui, secret, 13.0, Weight::Mono, TEXT, ui.available_width());
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
                ui.painter().galley(rect.min, g, TEXT);
            });
        }
    }

    ui.add_space(16.0);
    let (copy, done) = kit::pair(ui, &mut app.icons, kit::Btn::new("Copy", kit::Kind::Secondary).icon("copy"), kit::Btn::new("Done", kit::Kind::Primary));
    if copy {
        app.copy(ui.ctx(), secret, "Secret");
    }

    match done {
        true => Action::Close,
        false => Action::Stay,
    }
}

pub fn warning(app: &mut App, ui: &mut Ui, text: &str) {
    let width = ui.available_width();
    let g = kit::wrapped(ui, text, 13.0, Weight::Medium, theme::WARN, width - 44.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, g.size().y + 22.0), Sense::hover());
    ui.painter().rect_filled(rect, kit::radius(8), theme::alpha(theme::WARN, 0.08));
    let icon = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 12.0), vec2(16.0, 16.0));
    kit::paint_icon(ui.painter(), &mut app.icons, "alert", icon, theme::WARN);
    ui.painter().galley(pos2(rect.left() + 36.0, rect.top() + 11.0), g, theme::WARN);
}

fn confirm(app: &mut App, ui: &mut Ui, kind: &Confirm) -> Action {
    let (text, button) = match kind {
        Confirm::Remove(_, name) => (format!("\u{201c}{name}\u{201d} will be removed from this computer. You can import it again later with its recovery phrase or key."), "Remove wallet"),
        Confirm::Erase => ("Every wallet will be deleted from this computer. Only do this if you have all your recovery phrases backed up.".to_string(), "Erase everything"),
    };

    kit::paragraph(ui, text, 14.0, MUTED);
    ui.add_space(20.0);
    let (cancel, ok) = kit::pair(ui, &mut app.icons, kit::Btn::new("Cancel", kit::Kind::Secondary), kit::Btn::new(button, kit::Kind::Danger));
    if ok {
        let ctx = ui.ctx().clone();
        confirmed(app, &ctx, kind);
    }

    match cancel || ok {
        true => Action::Close,
        false => Action::Stay,
    }
}

fn confirmed(app: &mut App, ctx: &Context, kind: &Confirm) {
    match kind {
        Confirm::Remove(id, _) => remove_wallet(app, ctx, id),
        Confirm::Erase => {
            let _ = vault::erase();
            app.vault = None;
            app.portfolio = None;
            app.set_screen(Screen::Welcome(Box::new(Onboarding::new(false))));
        }
    }
}

fn remove_wallet(app: &mut App, ctx: &Context, id: &str) {
    let vault = match app.vault.as_mut() {
        Some(vault) => vault,
        None => return,
    };

    vault.data.wallets.retain(|w| w.id != id);
    if vault.data.active == id {
        vault.data.active = vault.data.wallets.first().map(|w| w.id.clone()).unwrap_or_default();
    }

    if let Err(err) = vault.save() {
        app.toast(ctx, format!("Couldn't save: {err}"));
        return;
    }

    app.toast(ctx, "Wallet removed");
    app.open_wallet(ctx);
    app.page = super::Page::Settings;
}

pub fn quote_arrived(app: &mut App, id: u64, result: Result<Vec<FeeOption>, String>) {
    if let Some(Modal::Send(flow)) = app.modal.as_mut() {
        flow.quote_arrived(id, result);
    }
}

pub fn send_finished(app: &mut App, ctx: &Context, id: u64, result: Result<Receipt, String>) {
    let accepted = matches!(result, Ok(Receipt::Accepted(_)));
    let network = match app.modal.as_mut() {
        Some(Modal::Send(flow)) if flow.send_id == Some(id) => {
            let network = result.is_ok().then(|| flow.asset.net());
            flow.finished(result);
            network
        }
        _ => None,
    };

    if let Some(network) = network {
        if accepted {
            app.toast(ctx, "Transaction sent");
        }

        app.sync_network(network);
    }
}
