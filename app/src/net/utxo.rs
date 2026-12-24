use std::collections::{HashMap, HashSet};

use anyhow::{Result, anyhow, bail};
use vale_core::{Account, ParsedTx, SeedSpec, UtxoIn};
use serde_json::{Value, json};

use super::electrum::{Electrum, chunked};
use super::{Activity, ChainState, FeeOption, FeeParam, Receipt, SendRequest, UtxoState, core_err, now, primary_address};
use crate::registry::Network;

struct Used {
    account: Account,
    history: Vec<(String, i64)>,
}

fn parse_history(value: Value) -> Vec<(String, i64)> {
    let items = value.as_array().cloned().unwrap_or_default();
    items
        .iter()
        .filter_map(|item| {
            let hash = item.get("tx_hash")?.as_str()?.to_string();
            let height = item.get("height").and_then(Value::as_i64).unwrap_or(0);
            Some((hash, height))
        })
        .collect()
}

fn collect_used(accounts: Vec<Account>, replies: Vec<Result<Value>>, used: &mut Vec<Used>, next: &mut u32) -> Result<bool> {
    let mut any = false;
    for (account, reply) in accounts.into_iter().zip(replies) {
        let history = parse_history(reply?);
        if history.is_empty() {
            continue;
        }

        any = true;
        *next = account.index + 1;
        used.push(Used { account, history });
    }

    Ok(any)
}

async fn scan(client: &mut Electrum, seed: &SeedSpec, network: &Network, change: u32, imported: bool) -> Result<(Vec<Used>, u32)> {
    let batch = match imported {
        true => 1,
        false => 20,
    };

    let mut used = Vec::new();
    let mut next = 0;
    let mut start = 0;
    loop {
        let accounts = vale_core::derive_accounts(seed, network.id, change, start, batch).map_err(core_err)?;
        let calls: Vec<(&str, Value)> = accounts.iter().map(|a| ("blockchain.scripthash.get_history", json!([a.scripthash]))).collect();
        let replies = chunked(client, calls).await?;
        let any = collect_used(accounts, replies, &mut used, &mut next)?;
        if !any || imported || start >= 400 {
            break;
        }

        start += batch;
    }

    Ok((used, next))
}

async fn list_unspent(client: &mut Electrum, used: &[Used]) -> Result<Vec<UtxoIn>> {
    let calls: Vec<(&str, Value)> = used.iter().map(|u| ("blockchain.scripthash.listunspent", json!([u.account.scripthash]))).collect();
    let replies = chunked(client, calls).await?;

    let mut out = Vec::new();
    for (owner, reply) in used.iter().zip(replies) {
        let items = reply?.as_array().cloned().unwrap_or_default();
        out.extend(items.iter().map(|item| UtxoIn {
            txid: item["tx_hash"].as_str().unwrap_or_default().to_string(),
            vout: item["tx_pos"].as_u64().unwrap_or(0) as u32,
            value: item["value"].as_u64().unwrap_or(0),
            change: owner.account.change,
            index: owner.account.index,
        }));
    }

    Ok(out)
}

async fn fetch_txs(client: &mut Electrum, ids: Vec<String>) -> Result<HashMap<String, ParsedTx>> {
    let calls: Vec<(&str, Value)> = ids.iter().map(|id| ("blockchain.transaction.get", json!([id]))).collect();
    let replies = chunked(client, calls).await?;

    let mut out = HashMap::new();
    for (id, reply) in ids.into_iter().zip(replies) {
        let raw = reply?.as_str().unwrap_or_default().to_string();
        if let Ok(parsed) = vale_core::utxo_parse(&raw) {
            out.insert(id, parsed);
        }
    }

    Ok(out)
}

async fn block_times(client: &mut Electrum, heights: Vec<i64>) -> HashMap<i64, i64> {
    let calls: Vec<(&str, Value)> = heights.iter().map(|h| ("blockchain.block.header", json!([h]))).collect();
    let replies = chunked(client, calls).await.unwrap_or_default();

    let mut out = HashMap::new();
    for (height, reply) in heights.into_iter().zip(replies) {
        let header = reply.ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        if header.len() >= 144 {
            let bytes: Vec<u8> = (68..72).map(|i| u8::from_str_radix(&header[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect();
            out.insert(height, u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as i64);
        }
    }

    out
}

fn spent_by_us(tx: &ParsedTx, txs: &HashMap<String, ParsedTx>, scripts: &HashSet<String>) -> u64 {
    tx.inputs
        .iter()
        .filter_map(|input| txs.get(&input.txid).and_then(|prev| prev.outputs.get(input.vout as usize)))
        .filter(|out| scripts.contains(&out.script))
        .map(|out| out.value)
        .sum()
}

fn to_activity(asset: &'static str, id: &str, height: i64, tx: &ParsedTx, txs: &HashMap<String, ParsedTx>, scripts: &HashSet<String>, times: &HashMap<i64, i64>) -> Activity {
    let received: u64 = tx.outputs.iter().filter(|o| scripts.contains(&o.script)).map(|o| o.value).sum();
    let spent = spent_by_us(tx, txs, scripts);

    Activity {
        asset,
        hash: id.to_string(),
        time: times.get(&height).copied().unwrap_or_else(now),
        amount: received as i128 - spent as i128,
        pending: height <= 0,
        failed: false,
        counterparty: String::new(),
    }
}

async fn history(client: &mut Electrum, network: &Network, used: &[Used]) -> Result<Vec<Activity>> {
    let mut all: HashMap<String, i64> = HashMap::new();
    for owner in used {
        all.extend(owner.history.iter().cloned());
    }

    let mut recent: Vec<(String, i64)> = all.iter().map(|(k, v)| (k.clone(), *v)).collect();
    recent.sort_by_key(|(_, height)| std::cmp::Reverse(if_pending(*height)));
    recent.truncate(20);

    let scripts: HashSet<String> = used.iter().map(|u| u.account.script.clone()).collect();
    let mut txs = fetch_txs(client, recent.iter().map(|(id, _)| id.clone()).collect()).await?;
    let mut prev: Vec<String> = txs.values().flat_map(|t| t.inputs.iter().map(|i| i.txid.clone())).filter(|id| all.contains_key(id) && !txs.contains_key(id)).collect();
    prev.sort();
    prev.dedup();
    txs.extend(fetch_txs(client, prev).await?);

    let heights: Vec<i64> = recent.iter().map(|(_, h)| *h).filter(|h| *h > 0).collect::<HashSet<_>>().into_iter().collect();
    let times = block_times(client, heights).await;

    Ok(recent
        .iter()
        .filter_map(|(id, height)| txs.get(id).map(|tx| to_activity(network.native, id, *height, tx, &txs, &scripts, &times)))
        .collect())
}

fn if_pending(height: i64) -> i64 {
    match height <= 0 {
        true => i64::MAX,
        false => height,
    }
}

pub async fn sync(seed: SeedSpec, network: &'static Network, imported: bool) -> Result<ChainState> {
    let mut client = Electrum::connect(network.endpoints).await?;
    let (mut used, _) = scan(&mut client, &seed, network, 0, imported).await?;
    let mut change_index = 0;
    if !imported {
        let (change_used, next) = scan(&mut client, &seed, network, 1, false).await?;
        used.extend(change_used);
        change_index = next;
    }

    let utxos = list_unspent(&mut client, &used).await?;
    let balance: u128 = utxos.iter().map(|u| u.value as u128).sum();
    let activity = history(&mut client, network, &used).await.unwrap_or_default();

    Ok(ChainState {
        network: network.id,
        address: primary_address(&seed, network)?,
        balances: vec![(network.native, balance)],
        activity,
        utxo: Some(UtxoState { utxos, change_index }),
    })
}

fn per_vbyte(value: &Value) -> Option<f64> {
    let per_kb = value.as_f64()?;
    match per_kb > 0.0 {
        true => Some(per_kb * 1e8 / 1000.0),
        false => None,
    }
}

async fn fee_rates(network: &Network) -> Result<[f64; 3]> {
    let mut client = Electrum::connect(network.endpoints).await?;
    let calls = [
        ("blockchain.estimatefee", json!([25])),
        ("blockchain.estimatefee", json!([6])),
        ("blockchain.estimatefee", json!([2])),
        ("blockchain.relayfee", json!([])),
    ];
    let replies: Vec<Option<f64>> = client.batch(&calls).await?.into_iter().map(|r| r.ok().as_ref().and_then(per_vbyte)).collect();

    let floor = replies[3].unwrap_or(1.0).max(1.0);
    let slow = replies[0].unwrap_or(floor).max(floor);
    let normal = replies[1].unwrap_or(slow * 1.5).max(slow);
    let fast = replies[2].unwrap_or(normal * 1.5).max(normal);

    Ok([slow, normal, fast])
}

fn plan(req: &SendRequest, rate: f64, send_all: bool, sign: bool) -> Result<vale_core::UtxoPlan> {
    let state = req.utxo.clone().unwrap_or_default();
    vale_core::utxo_plan(&req.seed, req.asset.network, &state.utxos, &req.to, req.amount as u64, rate, state.change_index, send_all, sign).map_err(core_err)
}

pub async fn quote(req: &SendRequest) -> Result<Vec<FeeOption>> {
    let rates = fee_rates(req.asset.net()).await?;
    let labels = ["Slow", "Normal", "Fast"];

    let mut options = Vec::new();
    for (label, rate) in labels.into_iter().zip(rates) {
        let max = plan(req, rate, true, false).map(|p| p.sent as u128).unwrap_or(0);
        let fee = match req.send_all || req.amount == 0 {
            true => plan(req, rate, true, false).map(|p| p.fee as u128),
            false => plan(req, rate, false, false).map(|p| p.fee as u128),
        };

        options.push(FeeOption { label, fee: fee.unwrap_or(0), max, param: FeeParam::Utxo { rate } });
    }

    if options.iter().all(|o| o.max == 0) {
        bail!("Not enough funds to cover the network fee");
    }

    Ok(options)
}

pub async fn send(req: &SendRequest, fee: &FeeParam) -> Result<Receipt> {
    let rate = match fee {
        FeeParam::Utxo { rate } => *rate,
        _ => return Err(anyhow!("Wrong fee type")),
    };

    let signed = plan(req, rate, req.send_all, true)?;
    let mut client = Electrum::connect(req.asset.net().endpoints).await?;
    let reply = match client.batch(&[("blockchain.transaction.broadcast", json!([signed.raw]))]).await {
        Ok(mut replies) => replies.remove(0)?,
        Err(_) => return Ok(Receipt::Unanswered(signed.txid)),
    };

    Ok(Receipt::Accepted(reply.as_str().map(str::to_string).unwrap_or(signed.txid)))
}
