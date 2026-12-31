pub mod cosmos;
pub mod electrum;
pub mod evm;
pub mod prices;
pub mod solana;
pub mod tron;
pub mod utxo;

use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use vale_core::{SeedSpec, UtxoIn};
use serde_json::{Value, json};

use crate::registry::{Family, Network};

#[derive(Clone, Debug)]
pub struct Activity {
    pub asset: &'static str,
    pub hash: String,
    pub time: i64,
    pub amount: i128,
    pub pending: bool,
    pub failed: bool,
    pub counterparty: String,
}

#[derive(Clone, Debug, Default)]
pub struct UtxoState {
    pub utxos: Vec<UtxoIn>,
    pub change_index: u32,
}

#[derive(Clone, Debug)]
pub struct ChainState {
    pub network: &'static str,
    pub address: String,
    pub balances: Vec<(&'static str, u128)>,
    pub activity: Vec<Activity>,
    pub utxo: Option<UtxoState>,
}

#[derive(Clone, Debug)]
pub enum FeeParam {
    Utxo { rate: f64 },
    Evm { gas_limit: u64, max_fee: u128, priority: u128, gas_price: u128, l1_fee: u128 },
    Flat { fee: u128, limit: u128 },
}

#[derive(Clone, Debug)]
pub struct FeeOption {
    pub label: &'static str,
    pub fee: u128,
    pub max: u128,
    pub param: FeeParam,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Receipt {
    Accepted(String),
    Unanswered(String),
}

#[derive(Clone, Debug)]
pub struct SendRequest {
    pub seed: SeedSpec,
    pub asset: &'static crate::registry::Asset,
    pub from: String,
    pub to: String,
    pub amount: u128,
    pub send_all: bool,
    pub balance: u128,
    pub native_balance: u128,
    pub utxo: Option<UtxoState>,
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (compatible; Vale/0.1)")
            .timeout(Duration::from_secs(20))
            .build()
            .expect("http client")
    })
}

async fn read(resp: reqwest::Response) -> Result<Value> {
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        let short: String = text.chars().take(160).collect();
        bail!("HTTP {status}: {short}");
    }

    Ok(serde_json::from_str(&text)?)
}

async fn send_with_retry(req: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
    for attempt in 1..=3u64 {
        let resp = req.try_clone().expect("cloneable request").send().await?;
        if resp.status() != reqwest::StatusCode::TOO_MANY_REQUESTS || attempt == 3 {
            return Ok(resp);
        }

        tokio::time::sleep(Duration::from_millis(1500 * attempt)).await;
    }

    unreachable!()
}

pub async fn get(url: &str) -> Result<Value> {
    read(send_with_retry(client().get(url)).await?).await
}

pub async fn post(url: &str, body: &Value) -> Result<Value> {
    read(send_with_retry(client().post(url).json(body)).await?).await
}

pub async fn broadcast(url: &str, body: &Value) -> Result<Option<Value>> {
    let resp = match send_with_retry(client().post(url).json(body)).await {
        Ok(resp) => resp,
        Err(err) if err.is_connect() => return Err(err.into()),
        Err(_) => return Ok(None),
    };

    let status = resp.status();
    if status.is_server_error() {
        return Ok(None);
    }

    match read(resp).await {
        Err(_) if status.is_success() => Ok(None),
        reply => reply.map(Some),
    }
}

fn rpc_result(reply: &Value) -> Result<Value> {
    if let Some(err) = reply.get("error").filter(|e| !e.is_null()) {
        let msg = err.get("message").and_then(Value::as_str).unwrap_or("RPC error");
        bail!("{msg}");
    }

    Ok(reply.get("result").cloned().unwrap_or(Value::Null))
}

fn rpc_body(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
}

pub async fn rpc(url: &str, method: &str, params: Value) -> Result<Value> {
    let reply = post(url, &rpc_body(method, params)).await?;
    rpc_result(&reply)
}

pub async fn rpc_broadcast(url: &str, method: &str, params: Value, hash: String) -> Result<Receipt> {
    let reply = match broadcast(url, &rpc_body(method, params)).await? {
        Some(reply) => rpc_result(&reply)?,
        None => return Ok(Receipt::Unanswered(hash)),
    };

    Ok(Receipt::Accepted(reply.as_str().map(str::to_string).unwrap_or(hash)))
}

// Only safe when a node drops a repeat of the same signed transaction, as Solana does.
pub async fn rpc_broadcast_any(urls: &[&str], method: &str, params: Value, hash: String) -> Result<Receipt> {
    let mut unanswered = false;
    let mut failure = None;
    for url in urls {
        match rpc_broadcast(url, method, params.clone(), hash.clone()).await {
            Ok(Receipt::Accepted(hash)) => return Ok(Receipt::Accepted(hash)),
            Ok(Receipt::Unanswered(_)) => unanswered = true,
            Err(err) => failure = failure.or(Some(err)),
        }
    }

    match failure {
        Some(err) if !unanswered => Err(err),
        _ => Ok(Receipt::Unanswered(hash)),
    }
}

pub async fn rpc_batch(url: &str, calls: &[(&str, Value)]) -> Result<Vec<Result<Value>>> {
    if calls.is_empty() {
        return Ok(Vec::new());
    }

    let body: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(i, (method, params))| json!({"jsonrpc": "2.0", "id": i, "method": method, "params": params}))
        .collect();
    let reply = post(url, &Value::Array(body)).await?;
    let items = reply.as_array().ok_or_else(|| anyhow!("Batch reply wasn't a list"))?;

    let mut out: Vec<Result<Value>> = calls.iter().map(|_| Err(anyhow!("Missing reply"))).collect();
    for item in items {
        let idx = item.get("id").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
        if idx < out.len() {
            out[idx] = rpc_result(item);
        }
    }

    Ok(out)
}

pub async fn first_ok<T, F, Fut>(endpoints: &[&str], f: F) -> Result<T>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let mut last = anyhow!("No endpoints configured");
    for endpoint in endpoints {
        match f(endpoint.to_string()).await {
            Ok(value) => return Ok(value),
            Err(err) => last = err,
        }
    }

    Err(last)
}

pub fn str_u128(value: &Value) -> u128 {
    match value {
        Value::String(s) => s.parse().unwrap_or(0),
        Value::Number(n) => n.as_u64().map(u128::from).unwrap_or(0),
        _ => 0,
    }
}

pub fn hex_u128(value: &Value) -> u128 {
    let text = value.as_str().unwrap_or("0x0").trim_start_matches("0x");
    match text.is_empty() {
        true => 0,
        false => u128::from_str_radix(&text[text.len().saturating_sub(32)..], 16).unwrap_or(0),
    }
}

pub fn iso_time(text: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(text).map(|t| t.timestamp()).unwrap_or(0)
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn core_err(err: vale_core::Exception) -> anyhow::Error {
    anyhow!(err.what().to_string())
}

pub async fn sync(seed: SeedSpec, network: &'static Network, imported: bool) -> Result<ChainState> {
    match network.family {
        Family::Utxo => utxo::sync(seed, network, imported).await,
        Family::Evm => evm::sync(seed, network).await,
        Family::Solana => solana::sync(seed, network).await,
        Family::Tron => tron::sync(seed, network).await,
        Family::Cosmos => cosmos::sync(seed, network).await,
    }
}

pub async fn quote(req: SendRequest) -> Result<Vec<FeeOption>> {
    match req.asset.net().family {
        Family::Utxo => utxo::quote(&req).await,
        Family::Evm => evm::quote(&req).await,
        Family::Solana => solana::quote(&req).await,
        Family::Tron => tron::quote(&req).await,
        Family::Cosmos => cosmos::quote(&req).await,
    }
}

pub async fn send(req: SendRequest, fee: FeeParam) -> Result<Receipt> {
    match req.asset.net().family {
        Family::Utxo => utxo::send(&req, &fee).await,
        Family::Evm => evm::send(&req, &fee).await,
        Family::Solana => solana::send(&req, &fee).await,
        Family::Tron => tron::send(&req, &fee).await,
        Family::Cosmos => cosmos::send(&req, &fee).await,
    }
}

pub fn primary_address(seed: &SeedSpec, network: &Network) -> Result<String> {
    let accounts = vale_core::derive_accounts(seed, network.id, 0, 0, 1).map_err(core_err)?;
    accounts.into_iter().next().map(|a| a.address).ok_or_else(|| anyhow!("No address"))
}

pub fn check_amount(req: &SendRequest, fee: u128) -> Result<u128> {
    let max = match req.asset.is_token() {
        true => req.balance,
        false => req.balance.saturating_sub(fee),
    };

    if req.asset.is_token() && req.native_balance < fee {
        bail!("Not enough {} to pay the network fee", req.asset.native().symbol);
    }

    Ok(max)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;

    fn node(reply: &'static str) -> (String, std::thread::JoinHandle<()>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut conn, _) = server.accept().unwrap();
            let mut seen = Vec::new();
            let mut buf = [0u8; 1024];
            while !seen.ends_with(b"}") {
                let n = conn.read(&mut buf).unwrap();
                assert!(n > 0, "request ended early");
                seen.extend_from_slice(&buf[..n]);
            }

            conn.write_all(reply.as_bytes()).unwrap();
        });

        (url, thread)
    }

    fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    fn answer(reply: &'static str) -> Result<Receipt> {
        let (url, thread) = node(reply);
        let result = block_on(rpc_broadcast(&url, "eth_sendRawTransaction", json!(["0x02"]), "0xmine".to_string()));
        thread.join().unwrap();

        result
    }

    fn answers(first: &'static str, second: &'static str) -> Result<Receipt> {
        let urls = [node(first).0, node(second).0];

        block_on(rpc_broadcast_any(&[&urls[0], &urls[1]], "sendTransaction", json!(["AQ=="]), "mine".to_string()))
    }

    #[test]
    fn lost_broadcast_reply_is_not_a_failed_send() {
        let unanswered = Receipt::Unanswered("0xmine".to_string());
        assert_eq!(answer("").unwrap(), unanswered);
        assert_eq!(answer("HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap(), unanswered);
        assert_eq!(answer("HTTP/1.1 200 OK\r\nContent-Length: 40\r\nConnection: close\r\n\r\n{\"jsonrpc\"").unwrap(), unanswered);

        let accepted = answer("HTTP/1.1 200 OK\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{\"result\":\"0xab\"}");
        assert_eq!(accepted.unwrap(), Receipt::Accepted("0xab".to_string()));
    }

    #[test]
    fn refused_broadcast_still_fails() {
        let refused = answer("HTTP/1.1 200 OK\r\nContent-Length: 31\r\nConnection: close\r\n\r\n{\"error\":{\"message\":\"too low\"}}");
        assert_eq!(refused.unwrap_err().to_string(), "too low");
        assert!(answer("HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").is_err());
    }

    #[test]
    fn broadcast_moves_on_to_the_next_server() {
        const DOWN: &str = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        const TAKEN: &str = "HTTP/1.1 200 OK\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{\"result\":\"mine\"}";
        const REFUSED: &str = "HTTP/1.1 200 OK\r\nContent-Length: 31\r\nConnection: close\r\n\r\n{\"error\":{\"message\":\"too low\"}}";
        let accepted = Receipt::Accepted("mine".to_string());
        let unanswered = Receipt::Unanswered("mine".to_string());

        assert_eq!(answers(DOWN, TAKEN).unwrap(), accepted);
        assert_eq!(answers("", TAKEN).unwrap(), accepted);
        assert_eq!(answers("", REFUSED).unwrap(), unanswered);
        assert_eq!(answers(REFUSED, "").unwrap(), unanswered);
        assert_eq!(answers(REFUSED, DOWN).unwrap_err().to_string(), "too low");
        assert!(answers(DOWN, DOWN).is_err());
    }
}
