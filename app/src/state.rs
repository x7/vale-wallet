use std::collections::{HashMap, HashSet};
use std::time::Instant;

use vale_core::SeedSpec;

use crate::money;
use crate::net::prices::{Market, Range};
use crate::net::{Activity, ChainState};
use crate::registry::{self, Asset, Network};
use crate::vault::WalletRecord;

pub struct Portfolio {
    pub wallet: String,
    pub seed: SeedSpec,
    pub imported: bool,
    pub networks: Vec<&'static Network>,
    pub addresses: HashMap<&'static str, String>,
    pub chains: HashMap<&'static str, ChainState>,
    pub errors: HashMap<&'static str, String>,
    pub syncing: HashSet<&'static str>,
    pub last_sync: Option<Instant>,
}

impl Portfolio {
    pub fn load(record: &WalletRecord) -> Portfolio {
        let seed = record.seed();
        let networks = record.networks();
        let addresses = networks
            .iter()
            .filter_map(|n| crate::net::primary_address(&seed, n).ok().map(|addr| (n.id, addr)))
            .collect();

        Portfolio {
            wallet: record.id.clone(),
            seed,
            imported: record.is_imported_key(),
            networks,
            addresses,
            chains: HashMap::new(),
            errors: HashMap::new(),
            syncing: HashSet::new(),
            last_sync: None,
        }
    }

    pub fn has_network(&self, id: &str) -> bool {
        self.networks.iter().any(|n| n.id == id)
    }

    pub fn assets(&self) -> impl Iterator<Item = &'static Asset> + '_ {
        registry::ASSETS.iter().filter(|a| self.has_network(a.network))
    }

    pub fn balance(&self, asset: &Asset) -> u128 {
        self.chains
            .get(asset.network)
            .and_then(|c| c.balances.iter().find(|(id, _)| *id == asset.id))
            .map(|(_, amount)| *amount)
            .unwrap_or(0)
    }

    pub fn loaded(&self, asset: &Asset) -> bool {
        self.chains.contains_key(asset.network)
    }

    pub fn address(&self, network: &str) -> Option<&str> {
        self.addresses.get(network).map(String::as_str)
    }

    pub fn activity(&self) -> Vec<&Activity> {
        let mut all: Vec<&Activity> = self.chains.values().flat_map(|c| c.activity.iter()).collect();
        all.sort_by(|a, b| b.pending.cmp(&a.pending).then(b.time.cmp(&a.time)));

        all
    }

    pub fn busy(&self) -> bool {
        !self.syncing.is_empty()
    }
}

#[derive(Clone)]
pub struct Chart {
    pub points: Vec<(f64, f64)>,
    pub fetched: Instant,
}

#[derive(Default)]
pub struct Prices {
    pub markets: HashMap<String, Market>,
    pub charts: HashMap<(String, Range), Chart>,
    pub pending: HashSet<(String, Range)>,
    pub loaded: bool,
    pub error: Option<String>,
}

impl Prices {
    pub fn market(&self, asset: &Asset) -> Option<&Market> {
        self.markets.get(asset.gecko)
    }

    pub fn price(&self, asset: &Asset) -> f64 {
        self.market(asset).map(|m| m.price).unwrap_or(0.0)
    }

    pub fn value(&self, asset: &Asset, amount: u128) -> f64 {
        money::to_f64(amount, asset.decimals) * self.price(asset)
    }

    pub fn chart(&self, gecko: &str, range: Range) -> Option<&Chart> {
        self.charts.get(&(gecko.to_string(), range)).filter(|c| c.points.len() > 1)
    }

    pub fn wants(&self, gecko: &str, range: Range) -> bool {
        let key = (gecko.to_string(), range);
        if self.pending.contains(&key) {
            return false;
        }

        self.charts.get(&key).is_none_or(|c| c.fetched.elapsed().as_secs() > ttl(c))
    }
}

fn ttl(chart: &Chart) -> u64 {
    match chart.points.len() > 1 {
        true => 300,
        false => 45,
    }
}

pub struct Holding {
    pub asset: &'static Asset,
    pub amount: u128,
    pub value: f64,
}

pub fn holdings(portfolio: &Portfolio, prices: &Prices) -> Vec<Holding> {
    let mut out: Vec<Holding> = portfolio
        .assets()
        .map(|asset| {
            let amount = portfolio.balance(asset);
            Holding { asset, amount, value: prices.value(asset, amount) }
        })
        .filter(|h| h.amount > 0)
        .collect();
    out.sort_by(|a, b| b.value.total_cmp(&a.value));

    out
}

pub fn total(holdings: &[Holding]) -> f64 {
    holdings.iter().map(|h| h.value).sum()
}

pub fn resample(points: &[(f64, f64)], start: f64, end: f64, n: usize) -> Vec<f64> {
    if points.is_empty() {
        return vec![0.0; n];
    }

    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let t = start + (end - start) * i as f64 / (n - 1).max(1) as f64;
        while j + 1 < points.len() && points[j + 1].0 < t {
            j += 1;
        }

        out.push(interpolate(points, j, t));
    }

    out
}

fn interpolate(points: &[(f64, f64)], j: usize, t: f64) -> f64 {
    let (t0, v0) = points[j];
    if j + 1 >= points.len() || t <= t0 {
        return v0;
    }

    let (t1, v1) = points[j + 1];
    let k = ((t - t0) / (t1 - t0).max(1e-9)).clamp(0.0, 1.0);

    v0 + (v1 - v0) * k
}

pub fn spark_points(market: &Market) -> Vec<(f64, f64)> {
    let now = chrono::Utc::now().timestamp() as f64;
    let n = market.spark.len().max(1) as f64;

    market.spark.iter().enumerate().map(|(i, p)| (now - 7.0 * 86400.0 * (1.0 - i as f64 / n), *p)).collect()
}

pub fn range_bounds(range: Range, points: &[(f64, f64)]) -> (f64, f64) {
    let now = chrono::Utc::now().timestamp() as f64;
    let span = match range {
        Range::Day => 86400.0,
        Range::Week => 7.0 * 86400.0,
        Range::Month => 30.0 * 86400.0,
        Range::Year => 365.0 * 86400.0,
        Range::All => now - points.first().map(|p| p.0).unwrap_or(now - 365.0 * 86400.0),
    };

    (now - span, now)
}

pub fn price_points(prices: &Prices, asset: &Asset, range: Range) -> Option<Vec<(f64, f64)>> {
    if let Some(chart) = prices.chart(asset.gecko, range) {
        return Some(chart.points.clone());
    }

    let spark = prices.market(asset).map(spark_points).filter(|p| p.len() > 1);

    match range {
        Range::Week => spark,
        _ => None,
    }
}

pub fn portfolio_series(holdings: &[Holding], prices: &Prices, range: Range, n: usize) -> (Vec<f64>, (f64, f64), bool) {
    let mut earliest = f64::MAX;
    for h in holdings {
        if let Some(chart) = prices.chart(h.asset.gecko, range) {
            earliest = earliest.min(chart.points.first().map(|p| p.0).unwrap_or(f64::MAX));
        }
    }

    if range == Range::Week {
        earliest = earliest.min(chrono::Utc::now().timestamp() as f64 - 7.0 * 86400.0);
    }

    let fake = match earliest == f64::MAX {
        true => Vec::new(),
        false => vec![(earliest, 0.0)],
    };

    let bounds = range_bounds(range, &fake);
    let mut sum = vec![0.0; n];
    let mut complete = true;
    for h in holdings {
        let units = money::to_f64(h.amount, h.asset.decimals);
        let series = match price_points(prices, h.asset, range) {
            Some(points) => resample(&points, bounds.0, bounds.1, n),
            None => {
                complete = false;
                vec![prices.price(h.asset); n]
            }
        };

        sum.iter_mut().zip(series).for_each(|(acc, price)| *acc += price * units);
    }

    (sum, bounds, complete)
}
