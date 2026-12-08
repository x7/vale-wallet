use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use super::get;
use crate::registry;

const API: &str = "https://api.coingecko.com/api/v3";

#[derive(Clone, Debug, Default)]
pub struct Market {
    pub price: f64,
    pub change: f64,
    pub spark: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Range {
    Day,
    Week,
    Month,
    Year,
    All,
}

impl Range {
    pub const ALL: [Range; 5] = [Range::Day, Range::Week, Range::Month, Range::Year, Range::All];

    pub fn label(self) -> &'static str {
        match self {
            Range::Day => "1D",
            Range::Week => "1W",
            Range::Month => "1M",
            Range::Year => "1Y",
            Range::All => "ALL",
        }
    }

    pub fn phrase(self) -> &'static str {
        match self {
            Range::Day => "Today",
            Range::Week => "Past week",
            Range::Month => "Past month",
            Range::Year => "Past year",
            Range::All => "All time",
        }
    }

    fn days(self) -> &'static str {
        match self {
            Range::Day => "1",
            Range::Week => "7",
            Range::Month => "30",
            Range::Year => "365",
            Range::All => "max",
        }
    }
}

pub async fn markets() -> Result<HashMap<String, Market>> {
    let ids = registry::gecko_ids().join(",");
    let reply = get(&format!("{API}/coins/markets?vs_currency=usd&ids={ids}&sparkline=true&price_change_percentage=24h&per_page=100")).await?;

    let mut out = HashMap::new();
    for item in reply.as_array().into_iter().flatten() {
        let id = item["id"].as_str().unwrap_or_default().to_string();
        let spark = item["sparkline_in_7d"]["price"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let market = Market {
            price: item["current_price"].as_f64().unwrap_or(0.0),
            change: item["price_change_percentage_24h"].as_f64().unwrap_or(0.0),
            spark,
        };

        out.insert(id, market);
    }

    Ok(out)
}

pub async fn chart(gecko: &str, range: Range) -> Result<Vec<(f64, f64)>> {
    let reply = get(&format!("{API}/coins/{gecko}/market_chart?vs_currency=usd&days={}", range.days())).await?;
    let points = reply["prices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p[0].as_f64()? / 1000.0, p[1].as_f64()?)))
        .collect();

    Ok(points)
}
