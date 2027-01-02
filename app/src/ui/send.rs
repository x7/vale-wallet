use egui::{Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{App, kit};
use crate::money;
use crate::net::{FeeOption, Receipt};
use crate::registry::{self, Asset};
use crate::theme::{self, DOWN, LINE, LINE_STRONG, MUTED, RAISED, TEXT, UP, WARN, Weight};

pub enum Step {
    Form,
    Review,
    Sending,
    Done(Result<Receipt, String>),
}

pub struct SendFlow {
    pub asset: &'static Asset,
    to: String,
    amount: String,
    fiat: bool,
    send_all: bool,
    step: Step,
    quote_id: Option<u64>,
    quoted: String,
    fees: Option<Result<Vec<FeeOption>, String>>,
    tier: usize,
    pub send_id: Option<u64>,
    edited: f64,
}

impl SendFlow {
    pub fn new(asset: &'static Asset) -> SendFlow {
        SendFlow {
            asset,
            to: String::new(),
            amount: String::new(),
            fiat: false,
            send_all: false,
            step: Step::Form,
            quote_id: None,
            quoted: String::new(),
            fees: None,
            tier: 1,
            send_id: None,
            edited: 0.0,
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Sending)
    }

    pub fn quote_arrived(&mut self, id: u64, result: Result<Vec<FeeOption>, String>) {
        if self.quote_id != Some(id) {
            return;
        }

        if let Ok(opts) = &result {
            self.tier = self.tier.min(opts.len().saturating_sub(1));
        }

        self.fees = Some(result);
    }

    pub fn finished(&mut self, result: Result<Receipt, String>) {
        self.step = Step::Done(result);
    }

    fn option(&self) -> Option<&FeeOption> {
        match &self.fees {
            Some(Ok(opts)) => opts.get(self.tier),
            _ => None,
        }
    }

    fn typed_units(&self, price: f64) -> Option<u128> {
        if !self.fiat {
            return money::parse_units(&self.amount, self.asset.decimals);
        }

        let usd: f64 = money::strip_commas(&self.amount)?.parse().ok()?;
        if price <= 0.0 {
            return None;
        }

        let coins = format!("{:.*}", self.asset.decimals.min(12) as usize, usd / price);

        money::parse_units(&coins, self.asset.decimals)
    }

    fn units(&self, price: f64) -> Option<u128> {
        match self.send_all {
            true => self.option().map(|o| o.max),
            false => self.typed_units(price).filter(|u| *u > 0),
        }
    }

    fn key(&self) -> String {
        match self.send_all {
            true => format!("{}|max", self.to.trim()),
            false => format!("{}|{}|{}", self.to.trim(), self.amount.trim(), self.fiat),
        }
    }
}

fn error_line(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    kit::label(ui, text, 12.5, Weight::Medium, DOWN);
}

fn address_ok(asset: &Asset, to: &str) -> bool {
    vale_core::validate_address(asset.network, to.trim())
}

fn fee_text(app: &App, asset: &Asset, fee: u128) -> (String, String) {
    let native = asset.native();
    let coin = money::amount_with(fee, native.decimals, native.symbol);

    (money::small_fiat(app.prices.value(native, fee)), coin)
}

fn fee_card(app: &App, ui: &mut Ui, opt: &FeeOption, width: f32, active: bool, asset: &Asset) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 64.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let border = match active {
        true => TEXT,
        false => theme::mix(LINE, LINE_STRONG, hover),
    };

    ui.painter().rect(rect, kit::radius(8), RAISED, Stroke::new(1.0, border), StrokeKind::Inside);
    let (fiat, coin) = fee_text(app, asset, opt.fee);
    let x = rect.left() + 12.0;
    kit::text_at(ui.painter(), pos2(x, rect.top() + 16.0), Align2::LEFT_CENTER, opt.label, 13.0, Weight::Semibold, TEXT);
    kit::text_at(ui.painter(), pos2(x, rect.top() + 34.0), Align2::LEFT_CENTER, fiat, 13.0, Weight::Medium, TEXT);
    kit::text_at(ui.painter(), pos2(x, rect.top() + 50.0), Align2::LEFT_CENTER, coin, 11.0, Weight::Regular, MUTED);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn fees(app: &App, ui: &mut Ui, flow: &mut SendFlow, ready: bool) {
    kit::field_label(ui, "Network fee");
    let opts = match (&flow.fees, ready) {
        (_, false) => {
            kit::label(ui, "Enter an address and amount to see the fee.", 13.0, Weight::Regular, theme::DIM);
            return;
        }
        (None, true) => {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                kit::spinner(ui.painter(), rect.center(), 6.0, MUTED);
                kit::label(ui, "Estimating fee", 13.0, Weight::Regular, MUTED);
            });

            return;
        }
        (Some(Err(err)), true) => {
            kit::paragraph(ui, err.clone(), 13.0, DOWN);
            return;
        }
        (Some(Ok(opts)), true) => opts.clone(),
    };

    if opts.len() == 1 {
        let (fiat, coin) = fee_text(app, flow.asset, opts[0].fee);
        kit::label(ui, format!("{fiat} \u{00b7} {coin}"), 14.0, Weight::Medium, TEXT);

        return;
    }

    let n = opts.len().max(1) as f32;
    let width = (ui.available_width() - 8.0 * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, opt) in opts.iter().enumerate() {
            if fee_card(app, ui, opt, width, i == flow.tier, flow.asset) {
                flow.tier = i;
            }
        }
    });
}

fn request_quote(app: &mut App, ui: &Ui, flow: &mut SendFlow, units: Option<u128>) {
    let key = flow.key();
    if key == flow.quoted {
        return;
    }

    let now = ui.input(|i| i.time);
    if now - flow.edited < 0.5 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(520));
        return;
    }

    let amount = units.unwrap_or(0);
    let req = match app.send_request(flow.asset, &flow.to, amount, flow.send_all) {
        Some(req) => req,
        None => return,
    };

    flow.quoted = key;
    flow.fees = None;
    flow.quote_id = Some(app.request_quote(req));
}

fn amount_hint(app: &App, flow: &SendFlow, units: Option<u128>) -> String {
    let price = app.prices.price(flow.asset);
    let units = units.unwrap_or(0);

    match flow.fiat {
        true => format!("\u{2248} {}", money::amount_with(units, flow.asset.decimals, flow.asset.symbol)),
        false if price > 0.0 => format!("\u{2248} {}", money::fiat(app.prices.value(flow.asset, units))),
        false => String::new(),
    }
}

fn sync_max(app: &App, flow: &mut SendFlow) {
    if !flow.send_all {
        return;
    }

    let max = match flow.option() {
        Some(opt) => opt.max,
        None => return,
    };

    flow.amount = match flow.fiat {
        true => format!("{:.2}", app.prices.value(flow.asset, max)),
        false => money::units_string(max, flow.asset.decimals),
    };
}

fn problem(app: &App, flow: &SendFlow, units: Option<u128>) -> Option<String> {
    let opt = flow.option()?;
    let units = units?;
    let native = flow.asset.native();
    if flow.asset.is_token() && app.portfolio.as_ref().is_some_and(|p| p.balance(native) < opt.fee) {
        return Some(format!("You need some {} to pay the network fee", native.symbol));
    }

    if units > opt.max || units == 0 {
        return Some(format!("Not enough {}", flow.asset.symbol));
    }

    None
}

fn form(app: &mut App, ui: &mut Ui, flow: &mut SendFlow) {
    let balance = app.portfolio.as_ref().map(|p| p.balance(flow.asset)).unwrap_or(0);
    let price = app.prices.price(flow.asset);
    ui.horizontal(|ui| {
        kit::network_chip(ui, &mut app.icons, flow.asset.net());
        ui.add_space(6.0);
        kit::label(ui, format!("Available {}", money::amount_with(balance, flow.asset.decimals, flow.asset.symbol)), 13.0, Weight::Regular, MUTED);
    });

    ui.add_space(18.0);
    kit::field_label(ui, "To");
    let bad_address = !flow.to.trim().is_empty() && !address_ok(flow.asset, &flow.to);
    let hint = format!("{} address", flow.asset.net().name);
    let out = kit::input(ui, &mut flow.to, kit::Input::new("send-to", &hint).mono().size(13.0).error(bad_address));
    if out.resp.changed() {
        flow.edited = ui.input(|i| i.time);
    }

    if bad_address {
        error_line(ui, &format!("That isn't a valid {} address", flow.asset.net().name));
    }

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        kit::field_label(ui, "Amount");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let text = match flow.fiat {
                true => format!("Enter in {}", flow.asset.symbol),
                false => "Enter in USD".to_string(),
            };

            if price > 0.0 && kit::link(ui, &text, 12.5, MUTED).clicked() {
                let units = flow.units(price);
                flow.fiat = !flow.fiat;
                flow.amount = match (units, flow.fiat) {
                    (None, _) => String::new(),
                    (Some(u), true) => format!("{:.2}", app.prices.value(flow.asset, u)),
                    (Some(u), false) => money::units_string(u, flow.asset.decimals),
                };
            }
        });
    });

    let unit = match flow.fiat {
        true => "USD",
        false => flow.asset.symbol,
    };

    let hint = format!("0.00 {unit}");
    let out = kit::input(ui, &mut flow.amount, kit::Input::new("send-amount", &hint).size(15.0).trailing("Max"));
    if out.resp.changed() {
        flow.send_all = false;
        flow.edited = ui.input(|i| i.time);
    }

    if out.trailing_clicked {
        flow.send_all = true;
        flow.edited = 0.0;
    }

    sync_max(app, flow);
    let units = flow.units(price);
    ui.add_space(6.0);
    kit::label(ui, amount_hint(app, flow, units), 12.5, Weight::Regular, MUTED);
    if money::strip_commas(&flow.amount).is_none() {
        error_line(ui, "Use a dot for decimals, like 0.5");
    }

    let ready = address_ok(flow.asset, &flow.to) && (flow.send_all || units.is_some());
    if ready {
        request_quote(app, ui, flow, units);
    }

    ui.add_space(18.0);
    fees(app, ui, flow, ready);

    let issue = problem(app, flow, units);
    if let Some(issue) = &issue {
        error_line(ui, issue);
    }

    ui.add_space(22.0);
    let can_review = ready && issue.is_none() && flow.quoted == flow.key() && flow.option().is_some() && units.is_some_and(|u| u > 0);
    if kit::Btn::new("Review", kit::Kind::Primary).width(ui.available_width()).enabled(can_review).show(ui, &mut app.icons).clicked() {
        flow.step = Step::Review;
    }
}

fn review_row(ui: &mut Ui, key: &str, value: &str, sub: Option<&str>) {
    let height = match sub {
        Some(_) => 52.0,
        None => 40.0,
    };

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    kit::text_at(ui.painter(), pos2(rect.left(), rect.top() + 20.0), Align2::LEFT_CENTER, key, 13.5, Weight::Regular, MUTED);
    kit::text_at(ui.painter(), pos2(rect.right(), rect.top() + 20.0), Align2::RIGHT_CENTER, value, 13.5, Weight::Semibold, TEXT);
    if let Some(sub) = sub {
        kit::text_at(ui.painter(), pos2(rect.right(), rect.top() + 38.0), Align2::RIGHT_CENTER, sub, 12.0, Weight::Regular, MUTED);
    }

    kit::row_line(ui, rect);
}

fn review(app: &mut App, ui: &mut Ui, flow: &mut SendFlow) {
    let price = app.prices.price(flow.asset);
    let (units, opt) = match (flow.units(price), flow.option().cloned()) {
        (Some(units), Some(opt)) => (units, opt),
        _ => {
            flow.step = Step::Form;
            return;
        }
    };

    ui.vertical_centered(|ui| {
        ui.add_space(4.0);
        kit::coin(ui, &mut app.icons, flow.asset, 48.0);
        ui.add_space(10.0);
        kit::label(ui, money::amount_with(units, flow.asset.decimals, flow.asset.symbol), 28.0, Weight::Semibold, TEXT);
        kit::label(ui, money::fiat(app.prices.value(flow.asset, units)), 14.0, Weight::Medium, MUTED);
    });

    ui.add_space(18.0);
    let (fee_fiat, fee_coin) = fee_text(app, flow.asset, opt.fee);
    review_row(ui, "To", &money::short_address(flow.to.trim()), None);
    review_row(ui, "Network", flow.asset.net().name, None);
    review_row(ui, &format!("Network fee ({})", opt.label.to_lowercase()), &fee_fiat, Some(&fee_coin));
    let total = app.prices.value(flow.asset, units) + app.prices.value(flow.asset.native(), opt.fee);
    review_row(ui, "Total", &money::fiat(total), None);

    ui.add_space(22.0);
    let (back, send) = kit::pair(ui, &mut app.icons, kit::Btn::new("Back", kit::Kind::Secondary), kit::Btn::new("Send now", kit::Kind::Primary));
    if back {
        flow.step = Step::Form;
    }

    if send {
        submit(app, flow, units, opt);
    }
}

fn submit(app: &mut App, flow: &mut SendFlow, units: u128, opt: FeeOption) {
    let req = match app.send_request(flow.asset, &flow.to, units, flow.send_all) {
        Some(req) => req,
        None => return,
    };

    flow.send_id = Some(app.submit_send(req, opt.param));
    flow.step = Step::Sending;
}

fn status(app: &mut App, ui: &mut Ui, icon: &str, color: egui::Color32, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(12.0);
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 28.0, theme::alpha(color, 0.12));
        kit::paint_icon(ui.painter(), &mut app.icons, icon, Rect::from_center_size(rect.center(), vec2(26.0, 26.0)), color);
        ui.add_space(14.0);
        kit::label(ui, title, 20.0, Weight::Semibold, TEXT);
        ui.add_space(4.0);
        kit::paragraph(ui, body, 13.5, MUTED);
        ui.add_space(20.0);
    });
}

fn sending(ui: &mut Ui, flow: &SendFlow) {
    ui.vertical_centered(|ui| {
        ui.add_space(24.0);
        let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
        kit::spinner(ui.painter(), rect.center(), 18.0, TEXT);
        ui.add_space(16.0);
        kit::label(ui, "Signing and broadcasting", 16.0, Weight::Semibold, TEXT);
        ui.add_space(4.0);
        kit::label(ui, format!("Sending to the {} network", flow.asset.net().name), 13.0, Weight::Regular, MUTED);
        ui.add_space(30.0);
    });
}

fn done(app: &mut App, ui: &mut Ui, flow: &mut SendFlow) -> bool {
    let result = match &flow.step {
        Step::Done(result) => result.clone(),
        _ => return false,
    };

    let hash = match result {
        Ok(Receipt::Accepted(hash)) => {
            let body = format!("Your {} is on its way. It can take a few minutes to confirm.", flow.asset.symbol);
            status(app, ui, "check", UP, "Sent", &body);
            hash
        }
        Ok(Receipt::Unanswered(hash)) => {
            let body = format!("The network didn't confirm it got this, so your {} may already be on its way. Check the transaction before you send again.", flow.asset.symbol);
            status(app, ui, "alert", WARN, "Not confirmed yet", &body);
            hash
        }
        Err(err) => {
            status(app, ui, "alert", DOWN, "Transaction failed", &err);
            if kit::Btn::new("Try again", kit::Kind::Secondary).width(ui.available_width()).show(ui, &mut app.icons).clicked() {
                flow.step = Step::Form;
                flow.quoted.clear();
            }

            return false;
        }
    };

    let view = kit::Btn::new("View transaction", kit::Kind::Secondary).icon("external-link");
    let (view, done) = kit::pair(ui, &mut app.icons, view, kit::Btn::new("Done", kit::Kind::Primary));
    if view {
        let _ = open::that(registry::explorer_tx(flow.asset.net(), &hash));
    }

    done
}

pub fn show(app: &mut App, ui: &mut Ui, flow: &mut SendFlow) -> bool {
    match flow.step {
        Step::Form => form(app, ui, flow),
        Step::Review => review(app, ui, flow),
        Step::Sending => sending(ui, flow),
        Step::Done(_) => return done(app, ui, flow),
    }

    false
}

#[cfg(test)]
mod tests {
    use egui::{Context, Event, Id, Modifiers, PointerButton, RawInput};

    use super::super::modal::{self, Modal};
    use super::*;
    use crate::net::FeeParam;

    fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 880.0));
        let input = RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| modal::host(app, ctx));
    }

    fn click_x(app: &mut App, ctx: &Context) {
        for _ in 0..4 {
            frame(app, ctx, Vec::new());
        }

        let window = ctx.memory(|m| m.area_rect(Id::new("modal"))).expect("window is open");
        assert!(window.width() < 600.0);
        let pos = window.right_top() + vec2(-42.0, 42.0);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(app, ctx, vec![Event::PointerMoved(pos)]);
        frame(app, ctx, vec![button(true)]);
        frame(app, ctx, vec![button(false)]);
    }

    #[test]
    fn max_asks_for_its_own_fee() {
        let app = App::new(&eframe::CreationContext::_new_kittest(Context::default()));
        let asset = registry::asset("usdt-tron");
        let opt = FeeOption { label: "Normal", fee: 1, max: 500_000_000, param: FeeParam::Flat { fee: 1, limit: 1 } };

        let mut flow = SendFlow::new(asset);
        flow.to = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".to_string();
        flow.amount = "5".to_string();
        flow.tier = 0;
        flow.fees = Some(Ok(vec![opt]));
        flow.quoted = flow.key();

        flow.send_all = true;
        sync_max(&app, &mut flow);
        assert_ne!(flow.quoted, flow.key(), "kept the fee for the typed amount");

        flow.quoted = flow.key();
        sync_max(&app, &mut flow);
        assert_eq!(flow.amount, "500");
        assert_eq!(flow.quoted, flow.key(), "filling in the amount isn't a change");

        flow.to = "TJRabPrwbZy45sbavfcjinPJC18kjpRTv8".to_string();
        sync_max(&app, &mut flow);
        assert_ne!(flow.quoted, flow.key(), "kept the fee for the old address");
    }

    #[test]
    fn window_stays_open_until_the_send_has_a_result() {
        let ctx = Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let mut flow = SendFlow::new(registry::asset("eth"));
        flow.step = Step::Sending;
        flow.send_id = Some(7);
        app.modal = Some(Modal::Send(Box::new(flow)));

        click_x(&mut app, &ctx);
        assert!(app.modal.is_some());

        modal::send_finished(&mut app, &ctx, 7, Err("nonce too low".to_string()));
        match &app.modal {
            Some(Modal::Send(flow)) => assert!(matches!(&flow.step, Step::Done(Err(err)) if err == "nonce too low")),
            _ => panic!("the result was lost"),
        }

        click_x(&mut app, &ctx);
        assert!(app.modal.is_none());
    }
}
