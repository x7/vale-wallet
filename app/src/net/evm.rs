use anyhow::{Context, Result, anyhow};
use vale_core::{EvmTx, SeedSpec};
use serde_json::{Value, json};

use super::{Activity, ChainState, FeeOption, FeeParam, SendRequest, check_amount, core_err, get, hex_u128, iso_time, primary_address, rpc, rpc_batch, str_u128};
use crate::registry::{self, Asset, Network};

const BALANCE_OF: &str = "0x70a08231";
const GAS_ORACLE: &str = "0x420000000000000000000000000000000000000F";
const L1_FEE_UPPER_BOUND: &str = "0xf1c7a58b";

fn uses_1559(network: &Network) -> bool {
    network.id != "bsc"
}

fn pays_l1_fee(network: &Network) -> bool {
    matches!(network.id, "optimism" | "base")
}

fn unsigned_size(token: bool) -> u128 {
    match token {
        true => 200,
        false => 130,
    }
}

async fn l1_fee_bound(req: &SendRequest) -> Result<u128> {
    let network = req.asset.net();
    if !pays_l1_fee(network) {
        return Ok(0);
    }

    let data = format!("{L1_FEE_UPPER_BOUND}{:064x}", unsigned_size(req.asset.is_token()));
    let reply = rpc(network.endpoints[0], "eth_call", json!([{"to": GAS_ORACLE, "data": data}, "latest"])).await?;

    Ok(hex_u128(&reply))
}

fn padded(address: &str) -> String {
    format!("{:0>64}", address.trim_start_matches("0x").to_lowercase())
}

fn hex(value: u128) -> String {
    format!("0x{value:x}")
}

fn read_balances(network: &Network, tokens: &[&'static Asset], replies: Vec<Result<Value>>) -> Result<Vec<(&'static str, u128)>> {
    let mut replies = replies.into_iter();
    let native = replies.next().ok_or_else(|| anyhow!("Empty reply"))??;
    let mut balances = vec![(network.native, hex_u128(&native))];
    for (token, reply) in tokens.iter().zip(replies) {
        let reply = reply.with_context(|| format!("Couldn't read the {} balance", token.symbol))?;
        balances.push((token.id, hex_u128(&reply)));
    }

    Ok(balances)
}

pub async fn sync(seed: SeedSpec, network: &'static Network) -> Result<ChainState> {
    let address = primary_address(&seed, network)?;
    let tokens: Vec<&'static Asset> = registry::assets_on(network.id).filter(|a| a.is_token()).collect();

    let mut calls: Vec<(&str, Value)> = vec![("eth_getBalance", json!([address, "latest"]))];
    for token in &tokens {
        let data = format!("{BALANCE_OF}{}", padded(&address));
        calls.push(("eth_call", json!([{"to": token.contract, "data": data}, "latest"])));
    }

    let balances = read_balances(network, &tokens, rpc_batch(network.endpoints[0], &calls).await?)?;
    let activity = match network.history {
        Some(base) => history(base, network, &address).await.unwrap_or_default(),
        None => Vec::new(),
    };

    Ok(ChainState { network: network.id, address, balances, activity, utxo: None })
}

fn same(a: &Value, me: &str) -> bool {
    a.as_str().is_some_and(|s| s.eq_ignore_ascii_case(me))
}

fn native_entry(network: &Network, item: &Value, me: &str) -> Option<Activity> {
    let value = str_u128(&item["value"]) as i128;
    if value == 0 {
        return None;
    }

    let from_me = same(&item["from"]["hash"], me);
    let to_me = same(&item["to"]["hash"], me);
    let fee = str_u128(&item["fee"]["value"]) as i128;
    let amount = match (from_me, to_me) {
        (true, true) => -fee,
        (true, false) => -(value + fee),
        _ => value,
    };

    let other = match from_me {
        true => &item["to"]["hash"],
        false => &item["from"]["hash"],
    };

    Some(Activity {
        asset: network.native,
        hash: item["hash"].as_str()?.to_string(),
        time: iso_time(item["timestamp"].as_str().unwrap_or_default()),
        amount,
        pending: item["status"].is_null() || item["block_number"].is_null(),
        failed: item["status"].as_str() == Some("error"),
        counterparty: other.as_str().unwrap_or_default().to_string(),
    })
}

fn token_entry(network: &Network, item: &Value, me: &str) -> Option<Activity> {
    let token = &item["token"];
    let contract = token["address_hash"].as_str().or(token["address"].as_str())?;
    let asset = registry::assets_on(network.id).find(|a| a.contract.is_some_and(|c| c.eq_ignore_ascii_case(contract)))?;

    let value = str_u128(&item["total"]["value"]) as i128;
    let from_me = same(&item["from"]["hash"], me);
    let other = match from_me {
        true => &item["to"]["hash"],
        false => &item["from"]["hash"],
    };

    let hash = item["transaction_hash"].as_str().or(item["tx_hash"].as_str())?;

    Some(Activity {
        asset: asset.id,
        hash: hash.to_string(),
        time: iso_time(item["timestamp"].as_str().unwrap_or_default()),
        amount: match from_me {
            true => -value,
            false => value,
        },
        pending: false,
        failed: false,
        counterparty: other.as_str().unwrap_or_default().to_string(),
    })
}

async fn history(base: &str, network: &Network, address: &str) -> Result<Vec<Activity>> {
    let txs = get(&format!("{base}/api/v2/addresses/{address}/transactions")).await?;
    let transfers = get(&format!("{base}/api/v2/addresses/{address}/token-transfers?type=ERC-20")).await.unwrap_or(Value::Null);

    let mut out: Vec<Activity> = txs["items"].as_array().into_iter().flatten().filter_map(|item| native_entry(network, item, address)).collect();
    out.extend(transfers["items"].as_array().into_iter().flatten().filter_map(|item| token_entry(network, item, address)));

    Ok(out)
}

fn call_target(req: &SendRequest, amount: u128) -> Result<(String, u128, String)> {
    match req.asset.contract {
        Some(contract) => {
            let data = vale_core::erc20_transfer(&req.to, &amount.to_string()).map_err(core_err)?;
            Ok((contract.to_string(), 0, data))
        }
        None => Ok((req.to.clone(), amount, String::new())),
    }
}

async fn gas_limit(req: &SendRequest) -> u64 {
    let probe = match req.amount > 0 && req.amount <= req.balance {
        true => req.amount,
        false => 0,
    };

    let (to, value, data) = match call_target(req, probe) {
        Ok(parts) => parts,
        Err(_) => return 100_000,
    };

    let estimate = rpc(req.asset.net().endpoints[0], "eth_estimateGas", json!([{"from": req.from, "to": to, "value": hex(value), "data": data}])).await;
    let gas = estimate.map(|v| hex_u128(&v) as u64).unwrap_or(0);

    match (req.asset.is_token(), gas) {
        (true, 0) => 100_000,
        (true, g) => g * 13 / 10,
        (false, 0) | (false, 21_000) => 21_000,
        (false, g) => g * 12 / 10,
    }
}

pub async fn quote(req: &SendRequest) -> Result<Vec<FeeOption>> {
    let network = req.asset.net();
    let url = network.endpoints[0];
    let gas = gas_limit(req).await;
    let l1 = l1_fee_bound(req).await?;
    let labels = ["Slow", "Normal", "Fast"];

    let mut options = Vec::new();
    if !uses_1559(network) {
        let price = hex_u128(&rpc(url, "eth_gasPrice", json!([])).await?);
        for (label, mult) in labels.into_iter().zip([100u128, 110, 125]) {
            let gas_price = price * mult / 100;
            let fee = gas as u128 * gas_price + l1;
            options.push(FeeOption { label, fee, max: check_amount(req, fee)?, param: FeeParam::Evm { gas_limit: gas, max_fee: 0, priority: 0, gas_price, l1_fee: l1 } });
        }

        return Ok(options);
    }

    let block = rpc(url, "eth_getBlockByNumber", json!(["latest", false])).await?;
    let base = hex_u128(&block["baseFeePerGas"]);
    let tip = rpc(url, "eth_maxPriorityFeePerGas", json!([])).await.map(|v| hex_u128(&v)).unwrap_or(1_000_000);
    for (label, mult) in labels.into_iter().zip([100u128, 125, 160]) {
        let priority = (tip * mult / 100).max(1);
        let max_fee = base * 2 + priority;
        let fee = gas as u128 * (base + priority) + l1;
        let worst = gas as u128 * max_fee + l1;
        options.push(FeeOption { label, fee, max: check_amount(req, worst)?, param: FeeParam::Evm { gas_limit: gas, max_fee, priority, gas_price: 0, l1_fee: l1 } });
    }

    Ok(options)
}

pub async fn send(req: &SendRequest, fee: &FeeParam) -> Result<String> {
    let (gas_limit, max_fee, priority, gas_price, l1_fee) = match fee {
        FeeParam::Evm { gas_limit, max_fee, priority, gas_price, l1_fee } => (*gas_limit, *max_fee, *priority, *gas_price, *l1_fee),
        _ => return Err(anyhow!("Wrong fee type")),
    };

    let network = req.asset.net();
    let url = network.endpoints[0];
    let worst = gas_limit as u128 * max_fee.max(gas_price) + l1_fee;
    let amount = match req.send_all {
        true => check_amount(req, worst)?,
        false => req.amount,
    };

    let nonce = hex_u128(&rpc(url, "eth_getTransactionCount", json!([req.from, "pending"])).await?) as u64;
    let (to, value, data) = call_target(req, amount)?;
    let tx = EvmTx {
        nonce,
        gas_limit,
        max_fee: max_fee.to_string(),
        max_priority: priority.to_string(),
        gas_price: gas_price.to_string(),
        to,
        value: value.to_string(),
        data,
    };

    let signed = vale_core::evm_sign(&req.seed, network.id, &tx).map_err(core_err)?;
    let hash = rpc(url, "eth_sendRawTransaction", json!([signed.raw])).await?;

    Ok(hash.as_str().map(str::to_string).unwrap_or(signed.hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_token_lookup_is_not_a_zero_balance() {
        let network = registry::network("base");
        let tokens: Vec<&'static Asset> = registry::assets_on("base").filter(|a| a.is_token()).collect();
        assert_eq!(tokens.len(), 1);

        let good = read_balances(network, &tokens, vec![Ok(json!("0x64")), Ok(json!("0x0f4240"))]).unwrap();
        assert_eq!(good, vec![("eth-base", 100), ("usdc-base", 1_000_000)]);

        let limited = read_balances(network, &tokens, vec![Ok(json!("0x64")), Err(anyhow!("rate limited"))]);
        assert_eq!(format!("{:#}", limited.unwrap_err()), "Couldn't read the USDC balance: rate limited");
    }
}
