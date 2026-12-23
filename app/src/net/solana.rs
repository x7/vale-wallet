use std::collections::HashMap;

use anyhow::{Context, Result, anyhow, bail};
use vale_core::{SeedSpec, SolTransfer};
use serde_json::{Value, json};

use super::{Activity, ChainState, FeeOption, FeeParam, SendRequest, check_amount, core_err, first_ok, now, primary_address, rpc, rpc_batch, str_u128};
use crate::registry::{self, Network};

const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const BASE_FEE: u128 = 5_000;
const ATA_RENT: u128 = 2_039_280;
const MIN_RENT: u128 = 890_880;

fn token_amounts(value: &Value) -> HashMap<String, u128> {
    let mut out = HashMap::new();
    for item in value["value"].as_array().into_iter().flatten() {
        let info = &item["account"]["data"]["parsed"]["info"];
        let mint = info["mint"].as_str().unwrap_or_default().to_string();
        *out.entry(mint).or_insert(0) += str_u128(&info["tokenAmount"]["amount"]);
    }

    out
}

fn read_balances(network: &Network, replies: Vec<Result<Value>>) -> Result<Vec<(&'static str, u128)>> {
    let mut replies = replies.into_iter();
    let mut next = || replies.next().unwrap_or_else(|| Err(anyhow!("Missing reply")));
    let native = next()?;
    let tokens = token_amounts(&next().context("Couldn't read the token balances")?);

    let mut balances = vec![(network.native, str_u128(&native["value"]))];
    for asset in registry::assets_on(network.id).filter(|a| a.is_token()) {
        let mint = asset.contract.unwrap_or_default();
        balances.push((asset.id, tokens.get(mint).copied().unwrap_or(0)));
    }

    Ok(balances)
}

pub async fn sync(seed: SeedSpec, network: &'static Network) -> Result<ChainState> {
    let address = primary_address(&seed, network)?;
    let calls = [
        ("getBalance", json!([address])),
        ("getTokenAccountsByOwner", json!([address, {"programId": TOKEN_PROGRAM}, {"encoding": "jsonParsed"}])),
    ];

    let (balances, url) = first_ok(network.endpoints, |url| {
        let calls = calls.clone();
        async move { Ok((read_balances(network, rpc_batch(&url, &calls).await?)?, url)) }
    })
    .await?;

    let activity = history(&url, &address).await.unwrap_or_default();

    Ok(ChainState { network: network.id, address, balances, activity, utxo: None })
}

fn owner_tokens(list: &Value, owner: &str) -> HashMap<String, i128> {
    let mut out = HashMap::new();
    for item in list.as_array().into_iter().flatten().filter(|i| i["owner"].as_str() == Some(owner)) {
        let mint = item["mint"].as_str().unwrap_or_default().to_string();
        *out.entry(mint).or_insert(0) += str_u128(&item["uiTokenAmount"]["amount"]) as i128;
    }

    out
}

fn counterparty(tx: &Value, me: &str) -> String {
    let instructions = tx["transaction"]["message"]["instructions"].as_array().cloned().unwrap_or_default();
    for ix in instructions {
        let info = &ix["parsed"]["info"];
        if info["source"].as_str() == Some(me) {
            return info["destination"].as_str().unwrap_or_default().to_string();
        }

        if info["destination"].as_str() == Some(me) {
            return info["source"].as_str().unwrap_or_default().to_string();
        }
    }

    String::new()
}

fn tx_entries(sig: &Value, tx: &Value, me: &str) -> Vec<Activity> {
    let meta = &tx["meta"];
    let keys = tx["transaction"]["message"]["accountKeys"].as_array().cloned().unwrap_or_default();
    let idx = keys.iter().position(|k| k["pubkey"].as_str() == Some(me) || k.as_str() == Some(me));
    let hash = sig["signature"].as_str().unwrap_or_default().to_string();
    let time = sig["blockTime"].as_i64().unwrap_or_else(now);
    let failed = !sig["err"].is_null();
    let other = counterparty(tx, me);
    let entry = |asset: &'static str, amount: i128| Activity { asset, hash: hash.clone(), time, amount, pending: false, failed, counterparty: other.clone() };

    let mut out = Vec::new();
    if let Some(i) = idx {
        let delta = meta["postBalances"][i].as_i64().unwrap_or(0) as i128 - meta["preBalances"][i].as_i64().unwrap_or(0) as i128;
        if delta != 0 {
            out.push(entry("sol", delta));
        }
    }

    let pre = owner_tokens(&meta["preTokenBalances"], me);
    let post = owner_tokens(&meta["postTokenBalances"], me);
    for asset in registry::assets_on("solana").filter(|a| a.is_token()) {
        let mint = asset.contract.unwrap_or_default();
        let delta = post.get(mint).copied().unwrap_or(0) - pre.get(mint).copied().unwrap_or(0);
        if delta != 0 {
            out.push(entry(asset.id, delta));
        }
    }

    out
}

async fn history(url: &str, address: &str) -> Result<Vec<Activity>> {
    let sigs = rpc(url, "getSignaturesForAddress", json!([address, {"limit": 12}])).await?;
    let sigs = sigs.as_array().cloned().unwrap_or_default();
    let calls: Vec<(&str, Value)> = sigs
        .iter()
        .map(|s| ("getTransaction", json!([s["signature"], {"encoding": "jsonParsed", "maxSupportedTransactionVersion": 0}])))
        .collect();
    let replies = rpc_batch(url, &calls).await?;

    let mut out = Vec::new();
    for (sig, reply) in sigs.iter().zip(replies) {
        if let Ok(tx) = reply {
            out.extend(tx_entries(sig, &tx, address));
        }
    }

    Ok(out)
}

async fn needs_account(req: &SendRequest) -> bool {
    let mint = match req.asset.contract {
        Some(mint) => mint,
        None => return false,
    };

    let ata = match vale_core::sol_token_account(&req.to, mint) {
        Ok(ata) => ata,
        Err(_) => return false,
    };

    let info = rpc(req.asset.net().endpoints[0], "getAccountInfo", json!([ata, {"encoding": "base64"}])).await;

    info.map(|v| v["value"].is_null()).unwrap_or(false)
}

fn check_rent(req: &SendRequest, fee: u128) -> Result<()> {
    if req.asset.is_token() || req.send_all || req.amount == 0 {
        return Ok(());
    }

    let left = req.balance.saturating_sub(req.amount + fee);
    if left > 0 && left < MIN_RENT {
        bail!("Solana accounts must keep at least 0.00089088 SOL, or send the full balance");
    }

    Ok(())
}

pub async fn quote(req: &SendRequest) -> Result<Vec<FeeOption>> {
    let mut fee = BASE_FEE;
    if needs_account(req).await {
        fee += ATA_RENT;
    }

    check_rent(req, fee)?;
    let max = check_amount(req, fee)?;

    Ok(vec![FeeOption { label: "Normal", fee, max, param: FeeParam::Flat { fee, limit: 0 } }])
}

pub async fn send(req: &SendRequest, fee: &FeeParam) -> Result<String> {
    let fee = match fee {
        FeeParam::Flat { fee, .. } => *fee,
        _ => BASE_FEE,
    };

    check_rent(req, fee)?;
    let amount = match req.send_all {
        true => check_amount(req, BASE_FEE)?,
        false => req.amount,
    };

    let url = req.asset.net().endpoints[0];
    let latest = rpc(url, "getLatestBlockhash", json!([{"commitment": "finalized"}])).await?;
    let transfer = SolTransfer {
        blockhash: latest["value"]["blockhash"].as_str().unwrap_or_default().to_string(),
        to: req.to.clone(),
        amount: amount as u64,
        mint: req.asset.contract.unwrap_or_default().to_string(),
        decimals: req.asset.decimals,
    };

    let signed = vale_core::sol_sign(&req.seed, &transfer).map_err(core_err)?;
    let sig = rpc(url, "sendTransaction", json!([signed.raw, {"encoding": "base64", "preflightCommitment": "confirmed"}])).await?;

    Ok(sig.as_str().map(str::to_string).unwrap_or(signed.hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_token_lookup_is_not_a_zero_balance() {
        let network = registry::network("solana");
        let usdc = registry::asset("usdc-solana").contract;
        let native = || Ok(json!({"value": 5_000}));
        let accounts = json!({"value": [{"account": {"data": {"parsed": {"info": {"mint": usdc, "tokenAmount": {"amount": "2500000"}}}}}}]});

        let good = read_balances(network, vec![native(), Ok(accounts)]).unwrap();
        assert_eq!(good, vec![("sol", 5_000), ("usdc-solana", 2_500_000), ("usdt-solana", 0)]);

        let none = read_balances(network, vec![native(), Ok(json!({"value": []}))]).unwrap();
        assert_eq!(none, vec![("sol", 5_000), ("usdc-solana", 0), ("usdt-solana", 0)]);

        let limited = read_balances(network, vec![native(), Err(anyhow!("Too many requests"))]);
        assert_eq!(format!("{:#}", limited.unwrap_err()), "Couldn't read the token balances: Too many requests");
    }
}
