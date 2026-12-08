use egui::{Align2, Context, CursorIcon, Frame, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use zeroize::Zeroize;

use super::{App, back_link, kit, topbar};
use crate::registry::{self, Asset};
use crate::theme::{self, BG, DIM, DOWN, HOVER, LINE, LINE_STRONG, MUTED, PANEL, RAISED, TEXT, UP, WARN, Weight};
use crate::vault::{self, WalletKind, WalletRecord};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    Create,
    Verify,
    Import,
    Finish,
}

pub enum Outcome {
    Done(WalletRecord, Option<String>),
}

struct Check {
    pos: usize,
    options: Vec<String>,
    chosen: Option<usize>,
}

pub struct Onboarding {
    adding: bool,
    step: Step,
    phrase: String,
    revealed: bool,
    saved: bool,
    checks: Vec<Check>,
    imported: bool,
    import_tab: usize,
    import_text: String,
    passphrase: String,
    use_passphrase: bool,
    key_network: &'static str,
    key_text: String,
    show_key: bool,
    name: String,
    password: String,
    confirm: String,
    error: Option<String>,
    working: bool,
}

impl Drop for Onboarding {
    fn drop(&mut self) {
        self.phrase.zeroize();
        self.import_text.zeroize();
        self.passphrase.zeroize();
        self.key_text.zeroize();
        self.password.zeroize();
        self.confirm.zeroize();
    }
}

const KEY_NETWORKS: [(&str, &str); 9] = [
    ("bitcoin", "Bitcoin"),
    ("ethereum", "Ethereum & EVM"),
    ("solana", "Solana"),
    ("tron", "Tron"),
    ("litecoin", "Litecoin"),
    ("dogecoin", "Dogecoin"),
    ("bitcoincash", "Bitcoin Cash"),
    ("dash", "Dash"),
    ("cosmos", "Cosmos & Osmosis"),
];

impl Onboarding {
    pub fn new(adding: bool) -> Onboarding {
        Onboarding {
            adding,
            step: Step::Start,
            phrase: String::new(),
            revealed: false,
            saved: false,
            checks: Vec::new(),
            imported: false,
            import_tab: 0,
            import_text: String::new(),
            passphrase: String::new(),
            use_passphrase: false,
            key_network: "bitcoin",
            key_text: String::new(),
            show_key: false,
            name: String::new(),
            password: String::new(),
            confirm: String::new(),
            error: None,
            working: false,
        }
    }

    pub fn restore() -> Onboarding {
        let mut flow = Onboarding::new(false);
        flow.step = Step::Import;

        flow
    }

    fn begin_create(&mut self) {
        if self.phrase.is_empty() {
            self.phrase = vale_core::generate_mnemonic(&vault::random_bytes(16)).unwrap_or_default();
        }

        self.imported = false;
        self.step = Step::Create;
    }

    fn begin_verify(&mut self) {
        let words: Vec<String> = self.phrase.split_whitespace().map(String::from).collect();
        let rnd = vault::random_bytes(32);
        let mut picks: Vec<usize> = Vec::new();
        for b in rnd.iter() {
            let pos = *b as usize % words.len();
            if !picks.contains(&pos) && picks.len() < 3 {
                picks.push(pos);
            }
        }

        picks.sort();
        self.checks = picks.into_iter().enumerate().map(|(i, pos)| make_check(&words, pos, &rnd[8 + i * 6..14 + i * 6])).collect();
        self.step = Step::Verify;
    }

    fn record(&self) -> WalletRecord {
        let kind = match (self.imported, self.import_tab) {
            (true, 1) => WalletKind::Key { network: self.key_network.to_string(), key: self.key_text.trim().to_string() },
            (true, _) => WalletKind::Phrase { phrase: vale_core::normalize_mnemonic(&self.import_text), passphrase: self.active_passphrase() },
            _ => WalletKind::Phrase { phrase: self.phrase.clone(), passphrase: String::new() },
        };

        WalletRecord { id: vault::new_id(), name: self.name.trim().to_string(), kind, created: chrono::Utc::now().timestamp() }
    }

    fn active_passphrase(&self) -> String {
        match self.use_passphrase {
            true => self.passphrase.clone(),
            false => String::new(),
        }
    }
}

fn make_check(words: &[String], pos: usize, rnd: &[u8]) -> Check {
    let mut options = vec![words[pos].clone()];
    for b in rnd {
        let other = &words[*b as usize % words.len()];
        if !options.contains(other) && options.len() < 4 {
            options.push(other.clone());
        }
    }

    let fillers = ["orbit", "maple", "canyon", "velvet", "harbor"];
    for f in fillers {
        if options.len() < 4 && !options.iter().any(|o| o == f) {
            options.push(f.to_string());
        }
    }

    let shift = rnd[0] as usize % options.len();
    options.rotate_left(shift);

    Check { pos, options, chosen: None }
}

fn option_row(app: &mut App, ui: &mut Ui, icon: &str, title: &str, sub: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 78.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect(rect, kit::radius(12), theme::mix(PANEL, RAISED, hover), Stroke::new(1.0, theme::mix(LINE, LINE_STRONG, hover)), StrokeKind::Inside);
    let circle = pos2(rect.left() + 38.0, rect.center().y);
    painter.circle_filled(circle, 20.0, RAISED);
    kit::paint_icon(painter, &mut app.icons, icon, Rect::from_center_size(circle, vec2(18.0, 18.0)), TEXT);
    kit::text_at(painter, pos2(rect.left() + 72.0, rect.center().y - 10.0), Align2::LEFT_CENTER, title, 15.0, Weight::Semibold, TEXT);
    kit::text_at(painter, pos2(rect.left() + 72.0, rect.center().y + 11.0), Align2::LEFT_CENTER, sub, 13.0, Weight::Regular, MUTED);
    let chevron = Rect::from_center_size(pos2(rect.right() - 24.0 + hover * 3.0, rect.center().y), vec2(16.0, 16.0));
    kit::paint_icon(painter, &mut app.icons, "chevron-right", chevron, theme::mix(DIM, TEXT, hover));

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn coin_strip(app: &mut App, ui: &mut Ui) {
    let natives: Vec<&'static Asset> = registry::ASSETS.iter().filter(|a| !a.is_token() && !a.id.contains('-')).collect();
    let text = format!("Supports {} networks and {} assets", registry::NETWORKS.len(), registry::ASSETS.len());
    kit::label(ui, text, 13.0, Weight::Medium, DIM);
    ui.add_space(12.0);
    let size = 24.0;
    let step = (ui.available_width() - size) / (natives.len() - 1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
    for (i, asset) in natives.iter().enumerate() {
        let center = pos2(rect.left() + size / 2.0 + i as f32 * step, rect.center().y);
        kit::paint_coin(ui.painter(), &mut app.icons, asset, Rect::from_center_size(center, vec2(size, size)));
    }
}

fn start(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) {
    let (title, sub) = match flow.adding {
        true => ("Add a wallet", "Create a fresh wallet or bring one in from somewhere else."),
        false => ("Set up Vale", "One wallet for Bitcoin, Ethereum, Solana and every chain in between. Your keys are encrypted and never leave this computer."),
    };

    kit::heading(ui, title, sub);
    ui.add_space(26.0);
    ui.spacing_mut().item_spacing.y = 10.0;
    if option_row(app, ui, "plus", "Create a new wallet", "Get a new 12-word recovery phrase") {
        flow.begin_create();
    }

    if option_row(app, ui, "key-round", "Import a wallet", "Use a recovery phrase or private key") {
        flow.imported = true;
        flow.step = Step::Import;
    }

    if !flow.adding {
        ui.add_space(30.0);
        coin_strip(app, ui);
    }
}

pub fn word_grid(app: &mut App, ui: &mut Ui, words: &[&str], revealed: bool) -> bool {
    let cols = 3;
    let rows = words.len().div_ceil(cols);
    let gap = 8.0;
    let cell_w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
    let cell_h = 42.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (cell_h + gap) - gap), Sense::click());
    let painter = ui.painter();
    for (i, word) in words.iter().enumerate() {
        let (col, row) = ((i % cols) as f32, (i / cols) as f32);
        let cell = Rect::from_min_size(rect.min + vec2(col * (cell_w + gap), row * (cell_h + gap)), vec2(cell_w, cell_h));
        painter.rect(cell, kit::radius(8), RAISED, Stroke::new(1.0, LINE), StrokeKind::Inside);
        kit::text_at(painter, pos2(cell.left() + 12.0, cell.center().y), Align2::LEFT_CENTER, format!("{}", i + 1), 12.0, Weight::Medium, DIM);
        if revealed {
            kit::text_at(painter, pos2(cell.left() + 34.0, cell.center().y), Align2::LEFT_CENTER, *word, 14.0, Weight::Mono, TEXT);
            continue;
        }

        let bar = Rect::from_min_size(pos2(cell.left() + 34.0, cell.center().y - 5.0), vec2(28.0 + (word.len() as f32) * 5.0, 10.0));
        painter.rect_filled(bar, kit::radius(5), HOVER);
    }

    if revealed {
        return false;
    }

    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let pill = Rect::from_center_size(rect.center(), vec2(168.0, 40.0));
    painter.rect(pill, kit::radius(20), theme::mix(PANEL, HOVER, hover), Stroke::new(1.0, LINE_STRONG), StrokeKind::Inside);
    kit::paint_icon(painter, &mut app.icons, "eye", Rect::from_center_size(pos2(pill.left() + 26.0, pill.center().y), vec2(16.0, 16.0)), TEXT);
    kit::text_at(painter, pos2(pill.left() + 44.0, pill.center().y), Align2::LEFT_CENTER, "Show phrase", 14.0, Weight::Semibold, TEXT);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn create(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) {
    if back_link(app, ui, "Back") {
        flow.step = Step::Start;
        return;
    }

    ui.add_space(18.0);
    kit::heading(ui, "Your recovery phrase", "Write these 12 words down in order and keep them offline. They are the only way to get your wallet back if you lose this computer.");
    ui.add_space(26.0);
    let words: Vec<String> = flow.phrase.split_whitespace().map(String::from).collect();
    let refs: Vec<&str> = words.iter().map(String::as_str).collect();
    if word_grid(app, ui, &refs, flow.revealed) {
        flow.revealed = true;
    }

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let copy = kit::Btn::new("Copy", kit::Kind::Ghost).icon("copy").small().enabled(flow.revealed).show(ui, &mut app.icons);
        if copy.clicked() {
            app.copy(ui.ctx(), &flow.phrase, "Recovery phrase");
        }

        let (label, icon) = match flow.revealed {
            true => ("Hide", "eye-off"),
            false => ("Show", "eye"),
        };

        if kit::Btn::new(label, kit::Kind::Ghost).icon(icon).small().show(ui, &mut app.icons).clicked() {
            flow.revealed = !flow.revealed;
        }
    });

    ui.add_space(18.0);
    kit::checkbox(ui, &mut app.icons, &mut flow.saved, "I wrote down my recovery phrase");
    ui.add_space(20.0);
    let ready = flow.saved && flow.revealed;
    if kit::Btn::new("Continue", kit::Kind::Primary).width(ui.available_width()).height(46.0).enabled(ready).show(ui, &mut app.icons).clicked() {
        flow.begin_verify();
    }
}

fn choice(ui: &mut Ui, text: &str, width: f32, state: u8) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let (fill, border, fg) = match state {
        1 => (theme::alpha(UP, 0.1), UP, TEXT),
        2 => (theme::alpha(DOWN, 0.1), DOWN, DOWN),
        _ => (theme::mix(RAISED, HOVER, hover), theme::mix(LINE, LINE_STRONG, hover), TEXT),
    };

    ui.painter().rect(rect, kit::radius(8), fill, Stroke::new(1.0, border), StrokeKind::Inside);
    kit::text_at(ui.painter(), rect.center(), Align2::CENTER_CENTER, text, 14.0, Weight::Mono, fg);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn check_row(ui: &mut Ui, check: &mut Check, answer: &str) {
    kit::label(ui, format!("Word #{}", check.pos + 1), 13.0, Weight::Semibold, MUTED);
    ui.add_space(6.0);
    let gap = 8.0;
    let n = check.options.len() as f32;
    let width = (ui.available_width() - gap * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, option) in check.options.iter().enumerate() {
            let state = match (check.chosen == Some(i), option == answer) {
                (true, true) => 1,
                (true, false) => 2,
                _ => 0,
            };

            if choice(ui, option, width, state) {
                check.chosen = Some(i);
            }
        }
    });

    ui.add_space(18.0);
}

fn verify(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) {
    if back_link(app, ui, "Back") {
        flow.step = Step::Create;
        return;
    }

    ui.add_space(18.0);
    kit::heading(ui, "Check your backup", "Pick the right word for each position to make sure your phrase is written down correctly.");
    ui.add_space(26.0);
    let words: Vec<String> = flow.phrase.split_whitespace().map(String::from).collect();
    for check in flow.checks.iter_mut() {
        let answer = words[check.pos].clone();
        check_row(ui, check, &answer);
    }

    let all_right = flow.checks.iter().all(|c| c.chosen.is_some_and(|i| c.options[i] == words[c.pos]));
    ui.add_space(6.0);
    if kit::Btn::new("Continue", kit::Kind::Primary).width(ui.available_width()).height(46.0).enabled(all_right).show(ui, &mut app.icons).clicked() {
        flow.step = Step::Finish;
    }
}

fn phrase_status(ui: &mut Ui, text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        kit::label(ui, "Most wallets use 12 or 24 words.", 12.5, Weight::Regular, DIM);
        return false;
    }

    let typing = !text.ends_with(char::is_whitespace);
    let bad: Vec<&str> = words.iter().enumerate().filter(|(i, w)| !(typing && *i == words.len() - 1) && !vale_core::is_word(&w.to_lowercase())).map(|(_, w)| *w).collect();
    if !bad.is_empty() {
        kit::label(ui, format!("Not in the word list: {}", bad.join(", ")), 12.5, Weight::Medium, DOWN);
        return false;
    }

    let last_done = !typing || vale_core::is_word(&words[words.len() - 1].to_lowercase());
    let valid = vale_core::validate_mnemonic(text);
    let (msg, color) = match (valid, last_done && [12, 15, 18, 21, 24].contains(&words.len())) {
        (true, _) => ("Valid recovery phrase".to_string(), UP),
        (false, true) => ("These words don't form a valid phrase. Check the order.".to_string(), WARN),
        (false, false) => (format!("{} words", words.len()), MUTED),
    };

    kit::label(ui, msg, 12.5, Weight::Medium, color);

    valid
}

fn suggestions(ui: &mut Ui, text: &mut String) {
    if text.ends_with(char::is_whitespace) {
        return;
    }

    let last = text.split_whitespace().last().unwrap_or_default().to_lowercase();
    if last.is_empty() || vale_core::is_word(&last) {
        return;
    }

    let words = vale_core::suggest_words(&last, 6);
    if words.is_empty() {
        return;
    }

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for word in words {
            if suggestion(ui, &word) {
                let cut = text.trim_end().len() - last.len();
                text.truncate(cut);
                text.push_str(&word);
                text.push(' ');
            }
        }
    });
}

fn suggestion(ui: &mut Ui, word: &str) -> bool {
    let g = kit::galley(ui, word, 13.0, Weight::Mono, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
    let fill = match resp.hovered() {
        true => HOVER,
        false => RAISED,
    };

    ui.painter().rect(rect, kit::radius(6), fill, Stroke::new(1.0, LINE), StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, TEXT);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn import_phrase(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) -> bool {
    kit::field_label(ui, "Recovery phrase");
    kit::input(ui, &mut flow.import_text, kit::Input::new("import-phrase", "Type or paste your words, separated by spaces").mono().rows(4).size(14.0));
    ui.add_space(8.0);
    let valid = phrase_status(ui, &flow.import_text);
    suggestions(ui, &mut flow.import_text);

    ui.add_space(18.0);
    kit::checkbox(ui, &mut app.icons, &mut flow.use_passphrase, "This wallet uses a passphrase");
    if flow.use_passphrase {
        ui.add_space(10.0);
        kit::input(ui, &mut flow.passphrase, kit::Input::new("import-passphrase", "Passphrase").password(true));
        ui.add_space(6.0);
        kit::label(ui, "A different passphrase opens a different wallet.", 12.5, Weight::Regular, DIM);
    }

    valid
}

fn network_pill(app: &mut App, ui: &mut Ui, id: &str, label: &str, active: bool) -> bool {
    let g = kit::galley(ui, label, 13.0, Weight::Medium, TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 34.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let border = match active {
        true => TEXT,
        false => theme::mix(LINE, LINE_STRONG, hover),
    };

    ui.painter().rect(rect, kit::radius(17), RAISED, Stroke::new(1.0, border), StrokeKind::Inside);
    let badge = registry::network(id).badge;
    if let Some(tex) = app.icons.coin(ui.ctx(), badge) {
        let icon = Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(18.0, 18.0));
        ui.painter().image(tex.id(), icon, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
    }

    ui.painter().galley(pos2(rect.left() + 31.0, rect.center().y - g.size().y / 2.0), g, TEXT);

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn key_hint(network: &str) -> &'static str {
    match registry::network(network).family {
        registry::Family::Solana => "Base58 secret key, or the number array from a keypair file",
        registry::Family::Utxo => "WIF private key (compressed) or 64 hex characters",
        _ => "64 hex characters, with or without 0x",
    }
}

fn import_key(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) -> bool {
    kit::field_label(ui, "Network");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (id, label) in KEY_NETWORKS {
            if network_pill(app, ui, id, label, flow.key_network == id) {
                flow.key_network = id;
            }
        }
    });

    ui.add_space(18.0);
    kit::field_label(ui, "Private key");
    let trimmed = flow.key_text.trim().to_string();
    let valid = !trimmed.is_empty() && vale_core::private_key_valid(flow.key_network, &trimmed);
    let toggle = match flow.show_key {
        true => "Hide",
        false => "Show",
    };

    let bad = !trimmed.is_empty() && !valid;
    let out = kit::input(ui, &mut flow.key_text, kit::Input::new("import-key", key_hint(flow.key_network)).password(!flow.show_key).mono().size(13.0).trailing(toggle).error(bad));
    if out.trailing_clicked {
        flow.show_key = !flow.show_key;
    }

    if bad {
        ui.add_space(6.0);
        kit::label(ui, format!("That doesn't look like a {} key", registry::network(flow.key_network).name), 12.5, Weight::Medium, DOWN);
    }

    ui.add_space(14.0);
    let covers = match registry::network(flow.key_network).family {
        registry::Family::Evm => "One key covers Ethereum, BNB Chain, Polygon, Arbitrum, Optimism, Base and Avalanche.",
        registry::Family::Cosmos => "One key covers Cosmos Hub and Osmosis.",
        _ => "A private key holds a single address. Recovery phrases cover every network.",
    };

    kit::paragraph(ui, covers, 12.5, DIM);

    valid
}

fn import(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) {
    if back_link(app, ui, "Back") {
        flow.step = Step::Start;
        return;
    }

    ui.add_space(18.0);
    kit::heading(ui, "Import a wallet", "Works with recovery phrases from any BIP39 wallet, or a single private key.");
    ui.add_space(26.0);
    if let Some(i) = kit::tabs(ui, &["Recovery phrase", "Private key"], flow.import_tab, 14.0) {
        flow.import_tab = i;
    }

    kit::divider(ui);
    ui.add_space(20.0);
    let valid = match flow.import_tab {
        0 => import_phrase(app, ui, flow),
        _ => import_key(app, ui, flow),
    };

    ui.add_space(24.0);
    if kit::Btn::new("Continue", kit::Kind::Primary).width(ui.available_width()).height(46.0).enabled(valid).show(ui, &mut app.icons).clicked() {
        flow.imported = true;
        flow.step = Step::Finish;
    }
}

fn strength(password: &str) -> usize {
    let classes = [
        password.chars().any(|c| c.is_ascii_lowercase()),
        password.chars().any(|c| c.is_ascii_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|x| **x)
    .count();

    let len = password.chars().count();
    let mut score = match len {
        0 => 0,
        1..=7 => 1,
        8..=11 => 2,
        _ => 3,
    };

    if classes >= 3 && len >= 10 {
        score += 1;
    }

    score.min(4)
}

fn strength_meter(ui: &mut Ui, password: &str) {
    let score = strength(password);
    let (label, color) = match score {
        0 => ("", DIM),
        1 => ("Too short", DOWN),
        2 => ("Okay", WARN),
        3 => ("Good", UP),
        _ => ("Strong", UP),
    };

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let seg_w = (rect.width() - 90.0 - 18.0) / 4.0;
    for i in 0..4 {
        let seg = Rect::from_min_size(pos2(rect.left() + i as f32 * (seg_w + 6.0), rect.center().y - 2.0), vec2(seg_w, 4.0));
        let fill = match i < score {
            true => color,
            false => RAISED,
        };

        ui.painter().rect_filled(seg, kit::radius(2), fill);
    }

    kit::text_at(ui.painter(), rect.right_center(), Align2::RIGHT_CENTER, label, 12.5, Weight::Medium, color);
}

fn default_name(app: &App, flow: &Onboarding) -> String {
    let count = app.vault.as_ref().map(|v| v.data.wallets.len()).unwrap_or(0);
    if count > 0 {
        return format!("Wallet {}", count + 1);
    }

    match flow.imported {
        true => "Imported wallet".to_string(),
        false => "Main wallet".to_string(),
    }
}

fn finish(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) -> Option<Outcome> {
    if flow.working {
        return finish_work(ui, flow);
    }

    if back_link(app, ui, "Back") {
        flow.step = match flow.imported {
            true => Step::Import,
            false => Step::Create,
        };

        return None;
    }

    if flow.name.is_empty() {
        flow.name = default_name(app, flow);
    }

    ui.add_space(18.0);
    let (title, sub) = match flow.adding {
        true => ("Name your wallet", "Pick a name you'll recognise in the wallet switcher."),
        false => ("Set a password", "Vale encrypts your keys with this password. You'll type it each time you open the app."),
    };

    kit::heading(ui, title, sub);
    ui.add_space(26.0);
    kit::field_label(ui, "Wallet name");
    kit::input(ui, &mut flow.name, kit::Input::new("finish-name", "Main wallet"));

    let mut ok = !flow.name.trim().is_empty();
    if !flow.adding {
        ok &= password_fields(ui, flow);
    }

    if let Some(err) = &flow.error {
        ui.add_space(10.0);
        kit::label(ui, err, 13.0, Weight::Medium, DOWN);
    }

    ui.add_space(24.0);
    let label = match flow.imported {
        true => "Import wallet",
        false => "Create wallet",
    };

    if kit::Btn::new(label, kit::Kind::Primary).width(ui.available_width()).height(46.0).enabled(ok).show(ui, &mut app.icons).clicked() {
        flow.working = true;
        ui.ctx().request_repaint();
    }

    None
}

fn password_fields(ui: &mut Ui, flow: &mut Onboarding) -> bool {
    ui.add_space(16.0);
    kit::field_label(ui, "Password");
    kit::input(ui, &mut flow.password, kit::Input::new("finish-pw", "At least 8 characters").password(true));
    ui.add_space(8.0);
    strength_meter(ui, &flow.password);
    ui.add_space(12.0);
    kit::field_label(ui, "Confirm password");
    let mismatch = !flow.confirm.is_empty() && flow.confirm != flow.password;
    kit::input(ui, &mut flow.confirm, kit::Input::new("finish-confirm", "Type it again").password(true).error(mismatch));
    if mismatch {
        ui.add_space(6.0);
        kit::label(ui, "Passwords don't match", 12.5, Weight::Medium, DOWN);
    }

    flow.password.chars().count() >= 8 && flow.password == flow.confirm
}

fn finish_work(ui: &mut Ui, flow: &mut Onboarding) -> Option<Outcome> {
    let drawn = ui.data(|d| d.get_temp::<bool>(egui::Id::new("finish-drawn"))).unwrap_or(false);
    if !drawn {
        ui.data_mut(|d| d.insert_temp(egui::Id::new("finish-drawn"), true));
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
            kit::spinner(ui.painter(), rect.center(), 18.0, TEXT);
            ui.add_space(14.0);
            kit::label(ui, "Encrypting your wallet", 15.0, Weight::Semibold, TEXT);
            ui.add_space(60.0);
        });

        return None;
    }

    ui.data_mut(|d| d.remove::<bool>(egui::Id::new("finish-drawn")));
    flow.working = false;
    let password = match flow.adding {
        true => None,
        false => Some(flow.password.clone()),
    };

    Some(Outcome::Done(flow.record(), password))
}

pub fn body(app: &mut App, ui: &mut Ui, flow: &mut Onboarding) -> Option<Outcome> {
    match flow.step {
        Step::Start => start(app, ui, flow),
        Step::Create => create(app, ui, flow),
        Step::Verify => verify(app, ui, flow),
        Step::Import => import(app, ui, flow),
        Step::Finish => return finish(app, ui, flow),
    }

    None
}

pub fn screen(app: &mut App, ctx: &Context, flow: &mut Onboarding) {
    egui::CentralPanel::default().frame(Frame::new().fill(BG)).show(ctx, |ui| {
        let full = ui.max_rect();
        let top = Rect::from_min_size(full.min + vec2(32.0, 0.0), vec2(200.0, 64.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| topbar::wordmark(ui));

        let body_rect = Rect::from_min_max(pos2(full.left(), full.top() + 64.0), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                kit::centered(ui, 460.0, |ui| {
                    ui.add_space((full.height() * 0.1).clamp(24.0, 110.0));
                    let outcome = body(app, ui, flow);
                    ui.add_space(40.0);
                    if let Some(Outcome::Done(record, password)) = outcome {
                        app.finish_onboarding(ctx, record, password);
                    }
                });
            });
        });
    });
}
