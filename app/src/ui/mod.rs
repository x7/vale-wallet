mod activity;
mod asset;
mod chart;
pub mod kit;
mod modal;
mod onboarding;
mod portfolio;
mod receive;
mod send;
mod settings;
mod topbar;
mod unlock;

use std::time::Instant;

use egui::{Align2, Context, Frame, Order, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::icons::Icons;
use crate::net::prices::Range;
use crate::net::{FeeParam, SendRequest};
use crate::registry::{self, Asset};
use crate::state::{self, Portfolio, Prices};
use crate::theme::{self, BG, LINE, PANEL, TEXT, Weight};
use crate::vault::{self, Vault, WalletRecord};
use crate::worker::{Event, Job, Worker};

pub use modal::Modal;
pub use onboarding::Onboarding;
pub use unlock::Unlock;

pub enum Screen {
    Welcome(Box<Onboarding>),
    Locked(Unlock),
    Main,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Portfolio,
    Asset(&'static str),
    Activity,
    Settings,
}

pub struct App {
    pub worker: Worker,
    pub icons: Icons,
    pub screen: Screen,
    pub vault: Option<Vault>,
    pub portfolio: Option<Portfolio>,
    pub prices: Prices,
    pub page: Page,
    pub range: Range,
    pub modal: Option<Modal>,
    pub toast: Option<(String, f64)>,
    pub holdings_tab: usize,
    pub search: String,
    pub activity_filter: usize,
    pub switcher_open: bool,
    pub settings: settings::Form,
    pub next_id: u64,
    last_prices: Option<Instant>,
    screen_changed: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        theme::install(&cc.egui_ctx);
        let screen = match vault::exists() {
            true => Screen::Locked(Unlock::default()),
            false => Screen::Welcome(Box::new(Onboarding::new(false))),
        };

        App {
            worker: Worker::start(cc.egui_ctx.clone()),
            icons: Icons::default(),
            screen,
            vault: None,
            portfolio: None,
            prices: Prices::default(),
            page: Page::Portfolio,
            range: Range::Week,
            modal: None,
            toast: None,
            holdings_tab: 0,
            search: String::new(),
            activity_filter: 0,
            switcher_open: false,
            settings: settings::Form::default(),
            next_id: 1,
            last_prices: None,
            screen_changed: false,
        }
    }

    pub fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
        self.screen_changed = true;
    }

    pub fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn toast(&mut self, ctx: &Context, text: impl Into<String>) {
        self.toast = Some((text.into(), ctx.input(|i| i.time)));
    }

    pub fn copy(&mut self, ctx: &Context, text: &str, what: &str) {
        ctx.copy_text(text.to_string());
        self.toast(ctx, format!("{what} copied"));
    }

    pub fn open_wallet(&mut self, ctx: &Context) {
        let record = self.vault.as_ref().and_then(|v| v.active()).cloned();
        self.portfolio = record.as_ref().map(Portfolio::load);
        self.page = Page::Portfolio;
        self.holdings_tab = 0;
        self.set_screen(Screen::Main);
        self.sync();
        if self.last_prices.is_none() {
            self.refresh_prices();
        }

        ctx.request_repaint();
    }

    pub fn finish_onboarding(&mut self, ctx: &Context, record: WalletRecord, password: Option<String>) {
        let result = match (self.vault.as_mut(), password) {
            (Some(vault), _) => vault.add(record),
            (None, Some(password)) => {
                let data = vault::VaultData { active: record.id.clone(), wallets: vec![record] };
                Vault::create(&password, data).map(|v| self.vault = Some(v))
            }
            (None, None) => Ok(()),
        };

        if let Err(err) = result {
            self.toast(ctx, format!("Couldn't save: {err}"));
            return;
        }

        self.modal = None;
        self.open_wallet(ctx);
    }

    pub fn switch_wallet(&mut self, ctx: &Context, id: &str) {
        if let Some(vault) = self.vault.as_mut() {
            vault.data.active = id.to_string();
            let _ = vault.save();
        }

        self.switcher_open = false;
        self.open_wallet(ctx);
    }

    pub fn lock(&mut self) {
        self.vault = None;
        self.portfolio = None;
        self.modal = None;
        self.switcher_open = false;
        self.set_screen(Screen::Locked(Unlock::default()));
    }

    pub fn sync(&mut self) {
        let portfolio = match self.portfolio.as_mut() {
            Some(portfolio) => portfolio,
            None => return,
        };

        portfolio.last_sync = Some(Instant::now());
        portfolio.syncing = portfolio.networks.iter().map(|n| n.id).collect();
        self.worker.send(Job::Sync {
            wallet: portfolio.wallet.clone(),
            seed: portfolio.seed.clone(),
            networks: portfolio.networks.clone(),
            imported: portfolio.imported,
        });
    }

    pub fn sync_network(&mut self, network: &'static registry::Network) {
        let portfolio = match self.portfolio.as_mut() {
            Some(portfolio) => portfolio,
            None => return,
        };

        portfolio.syncing.insert(network.id);
        self.worker.send(Job::Sync { wallet: portfolio.wallet.clone(), seed: portfolio.seed.clone(), networks: vec![network], imported: portfolio.imported });
    }

    fn refresh_prices(&mut self) {
        self.last_prices = Some(Instant::now());
        self.worker.send(Job::Prices);
    }

    pub fn want_chart(&mut self, gecko: &'static str, range: Range) {
        if !self.prices.wants(gecko, range) {
            return;
        }

        self.prices.pending.insert((gecko.to_string(), range));
        self.worker.send(Job::Chart { gecko, range });
    }

    pub fn send_request(&self, asset: &'static Asset, to: &str, amount: u128, send_all: bool) -> Option<SendRequest> {
        let portfolio = self.portfolio.as_ref()?;
        Some(SendRequest {
            seed: portfolio.seed.clone(),
            asset,
            from: portfolio.address(asset.network)?.to_string(),
            to: to.trim().to_string(),
            amount,
            send_all,
            balance: portfolio.balance(asset),
            native_balance: portfolio.balance(asset.native()),
            utxo: portfolio.chains.get(asset.network).and_then(|c| c.utxo.clone()),
        })
    }

    pub fn submit_send(&mut self, req: SendRequest, fee: FeeParam) -> u64 {
        let id = self.id();
        self.worker.send(Job::Send { id, req, fee });

        id
    }

    pub fn request_quote(&mut self, req: SendRequest) -> u64 {
        let id = self.id();
        self.worker.send(Job::Quote { id, req });

        id
    }

    fn pump(&mut self, ctx: &Context) {
        while let Ok(event) = self.worker.events.try_recv() {
            self.apply(ctx, event);
        }
    }

    fn apply(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Chain { wallet, network, result } => self.apply_chain(wallet, network, result),
            Event::Prices(Ok(markets)) => {
                self.prices.markets = markets;
                self.prices.loaded = true;
                self.prices.error = None;
            }
            Event::Prices(Err(err)) => self.prices.error = Some(err),
            Event::Chart { gecko, range, result } => {
                self.prices.pending.remove(&(gecko.to_string(), range));
                let points = result.unwrap_or_default();
                self.prices.charts.insert((gecko.to_string(), range), state::Chart { points, fetched: Instant::now() });
            }
            Event::Quote { id, result } => modal::quote_arrived(self, id, result),
            Event::Sent { id, result } => modal::send_finished(self, ctx, id, result),
        }
    }

    fn apply_chain(&mut self, wallet: String, network: &'static str, result: Result<crate::net::ChainState, String>) {
        let portfolio = match self.portfolio.as_mut() {
            Some(portfolio) if portfolio.wallet == wallet => portfolio,
            _ => return,
        };

        portfolio.syncing.remove(network);
        match result {
            Ok(chain) => {
                portfolio.errors.remove(network);
                portfolio.addresses.insert(chain.network, chain.address.clone());
                portfolio.chains.insert(chain.network, chain);
            }
            Err(err) => {
                portfolio.errors.insert(network, err);
            }
        }
    }

    fn tick(&mut self) {
        if !matches!(self.screen, Screen::Main) {
            return;
        }

        if self.last_prices.is_none_or(|t| t.elapsed().as_secs() >= 60) {
            self.refresh_prices();
        }

        let stale = self.portfolio.as_ref().is_some_and(|p| !p.busy() && p.last_sync.is_none_or(|t| t.elapsed().as_secs() >= 90));
        if stale {
            self.sync();
        }
    }

    fn main_screen(&mut self, ctx: &Context) {
        topbar::show(self, ctx);
        egui::CentralPanel::default().frame(Frame::new().fill(BG)).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt(self.page).auto_shrink([false, false]).show(ui, |ui| {
                let width = (ui.available_width() - 64.0).min(1180.0);
                kit::centered(ui, width, |ui| {
                    ui.add_space(28.0);
                    self.page_body(ui);
                    ui.add_space(48.0);
                });
            });
        });
    }

    fn page_body(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Portfolio => portfolio::show(self, ui),
            Page::Asset(id) => asset::show(self, ui, registry::asset(id)),
            Page::Activity => activity::show(self, ui),
            Page::Settings => settings::show(self, ui),
        }
    }

    fn draw_toast(&mut self, ctx: &Context) {
        let (text, since) = match self.toast.clone() {
            Some(toast) => toast,
            None => return,
        };

        let age = ctx.input(|i| i.time) - since;
        if age > 2.4 {
            self.toast = None;
            return;
        }

        ctx.request_repaint();
        let fade = ((2.4 - age) / 0.3).clamp(0.0, 1.0) as f32 * (age / 0.15).clamp(0.0, 1.0) as f32;
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("toast")).order(Order::Tooltip).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
            let g = kit::galley(ui, text.clone(), 13.0, Weight::Semibold, TEXT);
            let size = vec2(g.size().x + 52.0, 40.0);
            let rise = (1.0 - fade) * 8.0;
            let rect = Rect::from_center_size(pos2(screen.center().x, screen.bottom() - 48.0 + rise), size);
            let painter = ui.painter();
            painter.rect(rect, kit::radius(20), theme::alpha(PANEL, fade), Stroke::new(1.0, theme::alpha(LINE, fade)), StrokeKind::Inside);
            let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(15.0, 15.0));
            kit::paint_icon(painter, &mut self.icons, "check", icon, theme::alpha(theme::UP, fade));
            painter.galley_with_override_text_color(pos2(rect.left() + 36.0, rect.center().y - g.size().y / 2.0), g, theme::alpha(TEXT, fade));
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.pump(ctx);
        self.tick();

        let mut screen = std::mem::replace(&mut self.screen, Screen::Main);
        self.screen_changed = false;
        match &mut screen {
            Screen::Welcome(flow) => onboarding::screen(self, ctx, flow),
            Screen::Locked(lock) => unlock::show(self, ctx, lock),
            Screen::Main => self.main_screen(ctx),
        }

        if !self.screen_changed {
            self.screen = screen;
        }

        modal::host(self, ctx);
        self.draw_toast(ctx);
        if self.portfolio.as_ref().is_some_and(|p| p.busy()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }

        ctx.request_repaint_after(std::time::Duration::from_secs(5));
    }
}

const RAIL: f32 = 340.0;
const GAP: f32 = 36.0;

pub fn columns(app: &mut App, ui: &mut Ui, left: impl FnOnce(&mut App, &mut Ui), right: impl FnOnce(&mut App, &mut Ui)) {
    let left_w = ui.available_width() - RAIL - GAP;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.vertical(|ui| {
            ui.set_width(left_w);
            left(app, ui);
        });

        ui.vertical(|ui| {
            ui.set_width(RAIL);
            ui.spacing_mut().item_spacing.y = 16.0;
            right(app, ui);
        });
    });
}

pub fn send_receive(app: &mut App, ui: &mut Ui, can_send: bool) -> (bool, bool) {
    let send = kit::Btn::new("Send", kit::Kind::Primary).icon("arrow-up-right").enabled(can_send);
    let receive = kit::Btn::new("Receive", kit::Kind::Secondary).icon("arrow-down-left");

    kit::pair(ui, &mut app.icons, send, receive)
}

pub fn back_link(app: &mut App, ui: &mut Ui, text: &str) -> bool {
    let g = kit::galley(ui, text, 13.0, Weight::Semibold, theme::MUTED);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 22.0), Sense::click());
    let color = match resp.hovered() {
        true => TEXT,
        false => theme::MUTED,
    };

    kit::paint_icon(ui.painter(), &mut app.icons, "arrow-left", Rect::from_min_size(pos2(rect.left(), rect.center().y - 7.5), vec2(15.0, 15.0)), color);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 22.0, rect.center().y - g.size().y / 2.0), g, color);

    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn empty_state(app: &mut App, ui: &mut Ui, icon: &str, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 22.0, theme::RAISED);
        kit::paint_icon(ui.painter(), &mut app.icons, icon, Rect::from_center_size(rect.center(), vec2(20.0, 20.0)), theme::MUTED);
        ui.add_space(6.0);
        kit::label(ui, title, 15.0, Weight::Semibold, TEXT);
        kit::label(ui, body, 13.0, Weight::Regular, theme::MUTED);
        ui.add_space(36.0);
    });
}

pub fn header_text(ui: &Ui, rect: Rect, text: &str, align: Align2) {
    let pos = match align {
        Align2::RIGHT_CENTER => pos2(rect.right(), rect.center().y),
        _ => pos2(rect.left(), rect.center().y),
    };

    kit::text_at(ui.painter(), pos, align, text, 12.0, Weight::Medium, theme::DIM);
}
