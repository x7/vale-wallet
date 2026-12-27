use anyhow::{Result, bail};
use vale_core::SeedSpec;
use serde_json::{Value, json};

use super::{Activity, ChainState, FeeOption, FeeParam, Receipt, SendRequest, broadcast, check_amount, core_err, get, post, primary_address, str_u128};
use crate::registry::{self, Network};

const TRANSFER: &str = "transfer(address,uint256)";
const SUN: u128 = 1_000_000;

fn trc20_balance(data: &Value, contract: &str) -> u128 {
    data["trc20"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get(contract))
        .map(str_u128)
        .sum()
}

pub async fn sync(seed: SeedSpec, network: &'static Network) -> Result<ChainState> {
    let address = primary_address(&seed, network)?;
    let base = network.endpoints[0];
    let account = get(&format!("{base}/v1/accounts/{address}")).await?;
    let data = &account["data"][0];

    let mut balances = vec![(network.native, str_u128(&data["balance"]))];
    for asset in registry::assets_on(network.id).filter(|a| a.is_token()) {
        balances.push((asset.id, trc20_balance(data, asset.contract.unwrap_or_default())));
    }

    let activity = history(base, &address).await.unwrap_or_default();

    Ok(ChainState { network: network.id, address, balances, activity, utxo: None })
}

fn native_entry(item: &Value, my_hex: &str) -> Option<Activity> {
    let contract = &item["raw_data"]["contract"][0];
    if contract["type"].as_str() != Some("TransferContract") {
        return None;
    }

    let value = &contract["parameter"]["value"];
    let amount = str_u128(&value["amount"]) as i128;
    let from_me = value["owner_address"].as_str().is_some_and(|o| o.eq_ignore_ascii_case(my_hex));

    Some(Activity {
        asset: "trx",
        hash: item["txID"].as_str()?.to_string(),
        time: item["block_timestamp"].as_i64().unwrap_or(0) / 1000,
        amount: match from_me {
            true => -amount,
            false => amount,
        },
        pending: false,
        failed: item["ret"][0]["contractRet"].as_str().is_some_and(|r| r != "SUCCESS"),
        counterparty: String::new(),
    })
}

fn token_entry(item: &Value, me: &str) -> Option<Activity> {
    let contract = item["token_info"]["address"].as_str()?;
    let asset = registry::assets_on("tron").find(|a| a.contract == Some(contract))?;
    let amount = str_u128(&item["value"]) as i128;
    let from_me = item["from"].as_str() == Some(me);
    let other = match from_me {
        true => item["to"].as_str(),
        false => item["from"].as_str(),
    };

    Some(Activity {
        asset: asset.id,
        hash: item["transaction_id"].as_str()?.to_string(),
        time: item["block_timestamp"].as_i64().unwrap_or(0) / 1000,
        amount: match from_me {
            true => -amount,
            false => amount,
        },
        pending: false,
        failed: false,
        counterparty: other.unwrap_or_default().to_string(),
    })
}

async fn history(base: &str, address: &str) -> Result<Vec<Activity>> {
    let my_hex = vale_core::tron_hex_address(address).map_err(core_err)?;
    let txs = get(&format!("{base}/v1/accounts/{address}/transactions?limit=15")).await?;
    let tokens = get(&format!("{base}/v1/accounts/{address}/transactions/trc20?limit=15")).await.unwrap_or(Value::Null);

    let mut out: Vec<Activity> = txs["data"].as_array().into_iter().flatten().filter_map(|item| native_entry(item, &my_hex)).collect();
    out.extend(tokens["data"].as_array().into_iter().flatten().filter_map(|item| token_entry(item, address)));

    Ok(out)
}

async fn resources(base: &str, address: &str) -> (u128, u128) {
    let reply = post(&format!("{base}/wallet/getaccountresource"), &json!({"address": address, "visible": true})).await.unwrap_or(Value::Null);
    let num = |key: &str| reply[key].as_u64().unwrap_or(0) as u128;
    let bandwidth = (num("freeNetLimit") + num("NetLimit")).saturating_sub(num("freeNetUsed") + num("NetUsed"));
    let energy = num("EnergyLimit").saturating_sub(num("EnergyUsed"));

    (bandwidth, energy)
}

async fn energy_price(base: &str) -> u128 {
    let reply = get(&format!("{base}/wallet/getchainparameters")).await.unwrap_or(Value::Null);
    reply["chainParameter"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["key"].as_str() == Some("getEnergyFee"))
        .and_then(|p| p["value"].as_u64())
        .map(u128::from)
        .unwrap_or(100)
}

fn trc20_parameter(req: &SendRequest, amount: u128) -> Result<String> {
    vale_core::tron_trc20_parameter(&req.to, &amount.to_string()).map_err(core_err)
}

fn token_cost(used: u128, energy: u128, price: u128, bandwidth: u128) -> (u128, u128) {
    let net = match bandwidth >= 350 {
        true => 0,
        false => 350_000,
    };

    // The network caps staked energy by the fee limit too, so the limit covers all of it, not just what gets burned
    let limit = ((used * price + net) * 2 + 10 * SUN).min(200 * SUN);

    (used.saturating_sub(energy) * price + net, limit)
}

async fn token_fee(req: &SendRequest, base: &str, bandwidth: u128, energy: u128) -> Result<(u128, u128)> {
    let body = json!({
        "owner_address": req.from,
        "contract_address": req.asset.contract,
        "function_selector": TRANSFER,
        "parameter": trc20_parameter(req, req.amount.max(1).min(req.balance.max(1)))?,
        "visible": true,
    });
    let reply = post(&format!("{base}/wallet/triggerconstantcontract"), &body).await?;
    let used = reply["energy_used"].as_u64().unwrap_or(65_000) as u128;

    Ok(token_cost(used, energy, energy_price(base).await, bandwidth))
}

async fn native_fee(req: &SendRequest, base: &str, bandwidth: u128) -> u128 {
    let target = get(&format!("{base}/v1/accounts/{}", req.to)).await.unwrap_or(Value::Null);
    let inactive = target["data"].as_array().is_some_and(|d| d.is_empty());
    let mut fee = match bandwidth >= 270 {
        true => 0,
        false => 270_000,
    };

    if inactive {
        fee += 1_100_000;
    }

    fee
}

pub async fn quote(req: &SendRequest) -> Result<Vec<FeeOption>> {
    let base = req.asset.net().endpoints[0];
    let (bandwidth, energy) = resources(base, &req.from).await;
    let (fee, limit) = match req.asset.is_token() {
        true => token_fee(req, base, bandwidth, energy).await?,
        false => (native_fee(req, base, bandwidth).await, 0),
    };

    let max = check_amount(req, fee)?;

    Ok(vec![FeeOption { label: "Normal", fee, max, param: FeeParam::Flat { fee, limit } }])
}

fn decode_message(reply: &Value) -> String {
    let raw = reply["message"].as_str().or(reply["Error"].as_str()).unwrap_or("Tron rejected the transaction");
    let bytes: Option<Vec<u8>> = (0..raw.len() / 2).map(|i| u8::from_str_radix(raw.get(i * 2..i * 2 + 2)?, 16).ok()).collect();

    bytes.and_then(|b| String::from_utf8(b).ok()).filter(|s| !s.is_empty()).unwrap_or_else(|| raw.to_string())
}

async fn build(req: &SendRequest, base: &str, amount: u128, limit: u128) -> Result<(Value, String)> {
    if req.asset.is_token() {
        let parameter = trc20_parameter(req, amount)?;
        let body = json!({
            "owner_address": req.from,
            "contract_address": req.asset.contract,
            "function_selector": TRANSFER,
            "parameter": parameter,
            "fee_limit": limit as u64,
            "call_value": 0,
            "visible": true,
        });
        let reply = post(&format!("{base}/wallet/triggersmartcontract"), &body).await?;
        let token = vale_core::tron_hex_address(req.asset.contract.unwrap_or_default()).map_err(core_err)?;

        return Ok((reply["transaction"].clone(), format!("trc20:{token}:{parameter}:{}", limit as u64)));
    }

    let body = json!({"owner_address": req.from, "to_address": req.to, "amount": amount as u64, "visible": true});
    let reply = post(&format!("{base}/wallet/createtransaction"), &body).await?;
    let to = vale_core::tron_hex_address(&req.to).map_err(core_err)?;

    Ok((reply, format!("trx:{to}:{}", amount as u64)))
}

pub async fn send(req: &SendRequest, fee: &FeeParam) -> Result<Receipt> {
    let (fee, limit) = match fee {
        FeeParam::Flat { fee, limit } => (*fee, *limit),
        _ => (0, 100 * SUN),
    };

    let amount = match req.send_all {
        true => check_amount(req, fee)?,
        false => req.amount,
    };

    let base = req.asset.net().endpoints[0];
    let (mut tx, expect) = build(req, base, amount, limit).await?;
    let (txid, raw) = (tx["txID"].as_str().unwrap_or_default().to_string(), tx["raw_data_hex"].as_str().unwrap_or_default().to_string());
    if txid.is_empty() || raw.is_empty() {
        bail!("{}", decode_message(&tx));
    }

    let sig = vale_core::tron_sign(&req.seed, &txid, &raw, &expect).map_err(core_err)?;
    tx["signature"] = json!([sig]);
    let reply = match broadcast(&format!("{base}/wallet/broadcasttransaction"), &tx).await? {
        Some(reply) => reply,
        None => return Ok(Receipt::Unanswered(txid)),
    };

    if reply["result"].as_bool() != Some(true) {
        bail!("{}", decode_message(&reply));
    }

    Ok(Receipt::Accepted(txid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_limit_covers_staked_energy() {
        let (used, price) = (130_285, 100);
        for energy in [0, 65_000, 120_000, 131_000, 5_000_000] {
            let (fee, limit) = token_cost(used, energy, price, 600);
            assert_eq!(fee, used.saturating_sub(energy) * price);
            assert!(limit / price >= used, "{energy} staked energy leaves a limit of {limit}");
        }

        assert_eq!(token_cost(used, 131_000, price, 0).0, 350_000);
    }
}
