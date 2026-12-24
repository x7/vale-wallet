use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use vale_core::SeedSpec;
use tokio::sync::{Mutex, mpsc};

use crate::net::prices::{self, Market, Range};
use crate::net::{self, ChainState, FeeOption, FeeParam, Receipt, SendRequest};
use crate::registry::Network;

pub enum Job {
    Sync { wallet: String, seed: SeedSpec, networks: Vec<&'static Network>, imported: bool },
    Prices,
    Chart { gecko: &'static str, range: Range },
    Quote { id: u64, req: SendRequest },
    Send { id: u64, req: SendRequest, fee: FeeParam },
}

pub enum Event {
    Chain { wallet: String, network: &'static str, result: Result<ChainState, String> },
    Prices(Result<HashMap<String, Market>, String>),
    Chart { gecko: &'static str, range: Range, result: Result<Vec<(f64, f64)>, String> },
    Quote { id: u64, result: Result<Vec<FeeOption>, String> },
    Sent { id: u64, result: Result<Receipt, String> },
}

pub struct Worker {
    jobs: mpsc::UnboundedSender<Job>,
    pub events: Receiver<Event>,
}

#[derive(Clone)]
struct Outbox {
    tx: Sender<Event>,
    ctx: egui::Context,
}

impl Outbox {
    fn emit(&self, event: Event) {
        let _ = self.tx.send(event);
        self.ctx.request_repaint();
    }
}

fn text<T>(result: anyhow::Result<T>) -> Result<T, String> {
    result.map_err(|e| format!("{e:#}"))
}

async fn throttled_chart(gate: Arc<Mutex<Instant>>, gecko: &'static str, range: Range) -> anyhow::Result<Vec<(f64, f64)>> {
    let mut last = gate.lock().await;
    let wait = Duration::from_millis(2500).saturating_sub(last.elapsed());
    tokio::time::sleep(wait).await;
    *last = Instant::now();
    drop(last);

    prices::chart(gecko, range).await
}

fn spawn_sync(out: Outbox, wallet: String, seed: SeedSpec, network: &'static Network, imported: bool) {
    tokio::spawn(async move {
        let result = text(net::sync(seed, network, imported).await);
        out.emit(Event::Chain { wallet, network: network.id, result });
    });
}

fn handle(job: Job, out: Outbox, gate: Arc<Mutex<Instant>>) {
    match job {
        Job::Sync { wallet, seed, networks, imported } => {
            for network in networks {
                spawn_sync(out.clone(), wallet.clone(), seed.clone(), network, imported);
            }
        }
        Job::Prices => {
            tokio::spawn(async move { out.emit(Event::Prices(text(prices::markets().await))) });
        }
        Job::Chart { gecko, range } => {
            tokio::spawn(async move {
                let result = text(throttled_chart(gate, gecko, range).await);
                out.emit(Event::Chart { gecko, range, result });
            });
        }
        Job::Quote { id, req } => {
            tokio::spawn(async move { out.emit(Event::Quote { id, result: text(net::quote(req).await) }) });
        }
        Job::Send { id, req, fee } => {
            tokio::spawn(async move { out.emit(Event::Sent { id, result: text(net::send(req, fee).await) }) });
        }
    }
}

impl Worker {
    pub fn start(ctx: egui::Context) -> Worker {
        let (jobs, mut inbox) = mpsc::unbounded_channel::<Job>();
        let (tx, events) = channel();
        let out = Outbox { tx, ctx };

        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("tokio runtime");
            let gate = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(10)));
            runtime.block_on(async move {
                while let Some(job) = inbox.recv().await {
                    handle(job, out.clone(), gate.clone());
                }
            });
        });

        Worker { jobs, events }
    }

    pub fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}
