use anyhow::{Result, bail};
use vale_core::{CosmosSend, SeedSpec};
use serde_json::{Value, json};

use super::{Activity, ChainState, FeeOption, FeeParam, Receipt, SendRequest, broadcast, check_amount, core_err, get, iso_time, primary_address, str_u128};
use crate::registry::Network;

const GAS: u64 = 150_000;

pub async fn sync(seed: SeedSpec, network: &'static Network) -> Result<ChainState> {
    let address = primary_address(&seed, network)?;
    let base = network.endpoints[0];
    let reply = get(&format!("{base}/cosmos/bank/v1beta1/balances/{address}")).await?;
    let balance = reply["balances"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["denom"].as_str() == Some(network.denom))
        .map(|b| str_u128(&b["amount"]))
        .unwrap_or(0);

    let activity = history(network, &address).await.unwrap_or_default();

    Ok(ChainState { network: network.id, address, balances: vec![(network.native, balance)], activity, utxo: None })
}

fn send_amount(msg: &Value, denom: &str) -> u128 {
    msg["amount"].as_array().into_iter().flatten().filter(|c| c["denom"].as_str() == Some(denom)).map(|c| str_u128(&c["amount"])).sum()
}

fn entries(network: &Network, reply: &Value, me: &str) -> Vec<Activity> {
    let mut out = Vec::new();
    for tx in reply["tx_responses"].as_array().into_iter().flatten() {
        let messages = tx["tx"]["body"]["messages"].as_array().cloned().unwrap_or_default();
        let sends = messages.iter().filter(|m| m["@type"].as_str() == Some("/cosmos.bank.v1beta1.MsgSend"));
        out.extend(sends.map(|msg| message_entry(network, tx, msg, me)));
    }

    out
}

fn message_entry(network: &Network, tx: &Value, msg: &Value, me: &str) -> Activity {
    let from_me = msg["from_address"].as_str() == Some(me);
    let amount = send_amount(msg, network.denom) as i128;
    let other = match from_me {
        true => msg["to_address"].as_str(),
        false => msg["from_address"].as_str(),
    };

    Activity {
        asset: network.native,
        hash: tx["txhash"].as_str().unwrap_or_default().to_string(),
        time: iso_time(tx["timestamp"].as_str().unwrap_or_default()),
        amount: match from_me {
            true => -amount,
            false => amount,
        },
        pending: false,
        failed: tx["code"].as_u64().unwrap_or(0) != 0,
        counterparty: other.unwrap_or_default().to_string(),
    }
}

async fn history(network: &Network, address: &str) -> Result<Vec<Activity>> {
    let base = network.endpoints[0];
    let mut out = Vec::new();
    for event in ["message.sender", "transfer.recipient"] {
        let url = format!("{base}/cosmos/tx/v1beta1/txs?query={event}%3D%27{address}%27&order_by=ORDER_BY_DESC&pagination.limit=10");
        if let Ok(reply) = get(&url).await {
            out.extend(entries(network, &reply, address));
        }
    }

    out.sort_by(|a, b| a.hash.cmp(&b.hash));
    out.dedup_by(|a, b| a.hash == b.hash && a.amount == b.amount);

    Ok(out)
}

fn fee_for(network: &Network) -> u128 {
    (GAS as f64 * network.gas_price).ceil() as u128
}

pub async fn quote(req: &SendRequest) -> Result<Vec<FeeOption>> {
    let fee = fee_for(req.asset.net());
    let max = check_amount(req, fee)?;

    Ok(vec![FeeOption { label: "Normal", fee, max, param: FeeParam::Flat { fee, limit: 0 } }])
}

pub async fn send(req: &SendRequest, fee: &FeeParam) -> Result<Receipt> {
    let network = req.asset.net();
    let fee = match fee {
        FeeParam::Flat { fee, .. } => *fee,
        _ => fee_for(network),
    };

    let amount = match req.send_all {
        true => check_amount(req, fee)?,
        false => req.amount,
    };

    let base = network.endpoints[0];
    let account = get(&format!("{base}/cosmos/auth/v1beta1/accounts/{}", req.from)).await?;
    let info = &account["account"];
    let send = CosmosSend {
        chain_id: network.chain_id.to_string(),
        account_number: info["account_number"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0),
        sequence: info["sequence"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0),
        to: req.to.clone(),
        amount: amount.to_string(),
        denom: network.denom.to_string(),
        fee: fee.to_string(),
        gas: GAS,
        memo: String::new(),
    };

    let signed = vale_core::cosmos_sign(&req.seed, network.id, &send).map_err(core_err)?;
    let reply = match broadcast(&format!("{base}/cosmos/tx/v1beta1/txs"), &json!({"tx_bytes": signed.raw, "mode": "BROADCAST_MODE_SYNC"})).await? {
        Some(reply) => reply,
        None => return Ok(Receipt::Unanswered(signed.hash)),
    };

    let response = &reply["tx_response"];
    if response["code"].as_u64().unwrap_or(0) != 0 {
        bail!("{}", response["raw_log"].as_str().unwrap_or("Transaction was rejected"));
    }

    Ok(Receipt::Accepted(response["txhash"].as_str().map(str::to_string).unwrap_or(signed.hash)))
}
