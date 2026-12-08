use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use vale_core::SeedSpec;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::registry::{self, Family, Network};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WalletKind {
    Phrase { phrase: String, passphrase: String },
    Key { network: String, key: String },
}

impl Drop for WalletKind {
    fn drop(&mut self) {
        match self {
            WalletKind::Phrase { phrase, passphrase } => {
                phrase.zeroize();
                passphrase.zeroize();
            }
            WalletKind::Key { key, .. } => key.zeroize(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct WalletRecord {
    pub id: String,
    pub name: String,
    pub kind: WalletKind,
    pub created: i64,
}

impl WalletRecord {
    pub fn seed(&self) -> SeedSpec {
        match &self.kind {
            WalletKind::Phrase { phrase, passphrase } => SeedSpec { phrase: phrase.clone(), passphrase: passphrase.clone(), key: String::new() },
            WalletKind::Key { key, .. } => SeedSpec { phrase: String::new(), passphrase: String::new(), key: key.clone() },
        }
    }

    pub fn is_imported_key(&self) -> bool {
        matches!(self.kind, WalletKind::Key { .. })
    }

    pub fn networks(&self) -> Vec<&'static Network> {
        let home = match &self.kind {
            WalletKind::Key { network, .. } => registry::network(network),
            WalletKind::Phrase { .. } => return registry::NETWORKS.iter().collect(),
        };

        let shares_key = |n: &&Network| match home.family {
            Family::Evm | Family::Cosmos => n.family == home.family,
            _ => n.id == home.id,
        };

        registry::NETWORKS.iter().filter(shares_key).collect()
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct VaultData {
    pub wallets: Vec<WalletRecord>,
    pub active: String,
}

pub struct Vault {
    password: Zeroizing<String>,
    pub data: VaultData,
}

pub fn home() -> PathBuf {
    if let Ok(dir) = std::env::var("VALE_HOME") {
        return PathBuf::from(dir);
    }

    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("vale")
}

fn vault_path() -> PathBuf {
    home().join("vault.vale")
}

pub fn exists() -> bool {
    vault_path().exists()
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    getrandom::fill(&mut buf).expect("os randomness unavailable");

    buf
}

pub fn new_id() -> String {
    random_bytes(8).iter().map(|b| format!("{b:02x}")).collect()
}

impl Vault {
    pub fn create(password: &str, data: VaultData) -> Result<Vault> {
        let vault = Vault { password: Zeroizing::new(password.to_string()), data };
        vault.save()?;

        Ok(vault)
    }

    pub fn unlock(password: &str) -> Result<Vault> {
        let blob = fs::read(vault_path()).context("Couldn't read the vault file")?;
        let plain = Zeroizing::new(vale_core::vault_open(password, &blob).map_err(|e| anyhow!(e.what().to_string()))?);
        let data: VaultData = serde_json::from_slice(&plain).context("Vault contents are damaged")?;

        Ok(Vault { password: Zeroizing::new(password.to_string()), data })
    }

    pub fn save(&self) -> Result<()> {
        let plain = Zeroizing::new(serde_json::to_vec(&self.data)?);
        let blob = vale_core::vault_seal(&self.password, &plain, &random_bytes(16), &random_bytes(24)).map_err(|e| anyhow!(e.what().to_string()))?;

        let dir = home();
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("vault.vale.tmp");
        fs::write(&tmp, &blob)?;
        fs::rename(&tmp, vault_path())?;

        Ok(())
    }

    pub fn check_password(&self, password: &str) -> bool {
        *self.password == password
    }

    pub fn set_password(&mut self, password: &str) -> Result<()> {
        self.password = Zeroizing::new(password.to_string());
        self.save()
    }

    pub fn active(&self) -> Option<&WalletRecord> {
        self.data.wallets.iter().find(|w| w.id == self.data.active).or(self.data.wallets.first())
    }

    pub fn add(&mut self, record: WalletRecord) -> Result<()> {
        self.data.active = record.id.clone();
        self.data.wallets.push(record);

        self.save()
    }
}

pub fn erase() -> Result<()> {
    let path = vault_path();
    if path.exists() {
        fs::remove_file(path)?;
    }

    Ok(())
}
