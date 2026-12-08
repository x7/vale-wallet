use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use rustls::pki_types::ServerName;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

type Stream = TlsStream<TcpStream>;

pub struct Electrum {
    reader: BufReader<ReadHalf<Stream>>,
    writer: WriteHalf<Stream>,
    next_id: u64,
}

#[allow(deprecated)]
fn connector() -> TlsConnector {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("tls versions")
            .with_root_certificates(roots)
            .with_no_client_auth();

        Arc::new(config)
    });

    TlsConnector::from(config.clone())
}

async fn open(endpoint: &str) -> Result<Electrum> {
    let (host, port) = endpoint.rsplit_once(':').ok_or_else(|| anyhow!("Bad endpoint {endpoint}"))?;
    let tcp = TcpStream::connect((host, port.parse::<u16>()?)).await?;
    let name = ServerName::try_from(host.to_string())?;
    let tls = connector().connect(name, tcp).await?;
    let (read, write) = tokio::io::split(tls);

    let mut client = Electrum { reader: BufReader::new(read), writer: write, next_id: 0 };
    client.call("server.version", json!(["Vale 0.1", "1.4"])).await?;

    Ok(client)
}

impl Electrum {
    pub async fn connect(endpoints: &[&str]) -> Result<Electrum> {
        let mut last = anyhow!("No Electrum servers configured");
        for endpoint in endpoints {
            match timeout(Duration::from_secs(10), open(endpoint)).await {
                Ok(Ok(client)) => return Ok(client),
                Ok(Err(err)) => last = err.context(format!("Couldn't reach {endpoint}")),
                Err(_) => last = anyhow!("{endpoint} timed out"),
            }
        }

        Err(last)
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let mut replies = self.batch(&[(method, params)]).await?;
        replies.remove(0)
    }

    pub async fn batch(&mut self, calls: &[(&str, Value)]) -> Result<Vec<Result<Value>>> {
        if calls.is_empty() {
            return Ok(Vec::new());
        }

        let first = self.next_id;
        let mut out = String::new();
        for (method, params) in calls {
            out.push_str(&json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}).to_string());
            out.push('\n');
            self.next_id += 1;
        }

        self.writer.write_all(out.as_bytes()).await?;
        self.writer.flush().await?;

        let mut replies: HashMap<u64, Result<Value>> = HashMap::new();
        while replies.len() < calls.len() {
            let line = timeout(Duration::from_secs(30), self.read_line()).await.context("Electrum server stopped answering")??;
            take_reply(&line, first, &mut replies);
        }

        Ok((first..self.next_id).map(|id| replies.remove(&id).unwrap_or_else(|| Err(anyhow!("Missing reply")))).collect())
    }

    async fn read_line(&mut self) -> Result<String> {
        let mut line = String::new();
        let n = self.reader.read_line(&mut line).await?;
        if n == 0 {
            bail!("Electrum connection closed");
        }

        Ok(line)
    }
}

fn take_reply(line: &str, first: u64, replies: &mut HashMap<u64, Result<Value>>) {
    let reply: Value = match serde_json::from_str(line.trim()) {
        Ok(value) => value,
        Err(_) => return,
    };

    let id = match reply.get("id").and_then(Value::as_u64) {
        Some(id) if id >= first => id,
        _ => return,
    };

    let result = match reply.get("error").filter(|e| !e.is_null()) {
        Some(err) => Err(anyhow!(err.get("message").and_then(Value::as_str).unwrap_or("Electrum error").to_string())),
        None => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
    };

    replies.insert(id, result);
}

pub async fn chunked(client: &mut Electrum, calls: Vec<(&str, Value)>) -> Result<Vec<Result<Value>>> {
    let mut out = Vec::with_capacity(calls.len());
    for chunk in calls.chunks(50) {
        out.extend(client.batch(chunk).await?);
    }

    Ok(out)
}
