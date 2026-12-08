#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Utxo,
    Evm,
    Solana,
    Tron,
    Cosmos,
}

#[derive(Debug)]
pub struct Network {
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub native: &'static str,
    pub badge: &'static str,
    pub explorer_tx: &'static str,
    pub explorer_address: &'static str,
    pub endpoints: &'static [&'static str],
    pub history: Option<&'static str>,
    pub chain_id: &'static str,
    pub denom: &'static str,
    pub gas_price: f64,
}

#[derive(Debug)]
pub struct Asset {
    pub id: &'static str,
    pub symbol: &'static str,
    pub name: &'static str,
    pub network: &'static str,
    pub decimals: u8,
    pub contract: Option<&'static str>,
    pub gecko: &'static str,
    pub icon: &'static str,
    pub color: [u8; 3],
}

impl Asset {
    pub fn net(&self) -> &'static Network {
        network(self.network)
    }

    pub fn is_token(&self) -> bool {
        self.contract.is_some()
    }

    pub fn native(&self) -> &'static Asset {
        asset(self.net().native)
    }

    pub fn needs_badge(&self) -> bool {
        self.is_token() || self.id.contains('-')
    }
}

const fn utxo(id: &'static str, name: &'static str, native: &'static str, icon: &'static str, explorer: [&'static str; 2], endpoints: &'static [&'static str]) -> Network {
    Network {
        id,
        name,
        family: Family::Utxo,
        native,
        badge: icon,
        explorer_tx: explorer[0],
        explorer_address: explorer[1],
        endpoints,
        history: None,
        chain_id: "",
        denom: "",
        gas_price: 0.0,
    }
}

const fn evm(id: &'static str, name: &'static str, native: &'static str, badge: &'static str, explorer: &'static str, rpc: &'static [&'static str], history: Option<&'static str>) -> Network {
    Network {
        id,
        name,
        family: Family::Evm,
        native,
        badge,
        explorer_tx: explorer,
        explorer_address: explorer,
        endpoints: rpc,
        history,
        chain_id: "",
        denom: "",
        gas_price: 0.0,
    }
}

pub static NETWORKS: &[Network] = &[
    utxo("bitcoin", "Bitcoin", "btc", "btc", ["https://mempool.space/tx/{}", "https://mempool.space/address/{}"], &["electrum.blockstream.info:50002", "electrum1.cipig.net:20000", "electrum2.cipig.net:20000"]),
    utxo("litecoin", "Litecoin", "ltc", "ltc", ["https://litecoinspace.org/tx/{}", "https://litecoinspace.org/address/{}"], &["electrum1.cipig.net:20063", "electrum2.cipig.net:20063"]),
    utxo("dogecoin", "Dogecoin", "doge", "doge", ["https://dogechain.info/tx/{}", "https://dogechain.info/address/{}"], &["electrum1.cipig.net:20060", "electrum2.cipig.net:20060"]),
    utxo("bitcoincash", "Bitcoin Cash", "bch", "bch", ["https://blockchair.com/bitcoin-cash/transaction/{}", "https://blockchair.com/bitcoin-cash/address/{}"], &["bch.imaginary.cash:50002", "electrum1.cipig.net:20055", "electrum2.cipig.net:20055"]),
    utxo("dash", "Dash", "dash", "dash", ["https://insight.dash.org/insight/tx/{}", "https://insight.dash.org/insight/address/{}"], &["electrum1.cipig.net:20061", "electrum2.cipig.net:20061"]),
    evm("ethereum", "Ethereum", "eth", "eth", "https://etherscan.io/{}", &["https://ethereum-rpc.publicnode.com"], Some("https://eth.blockscout.com")),
    evm("bsc", "BNB Smart Chain", "bnb", "net-bsc", "https://bscscan.com/{}", &["https://bsc-rpc.publicnode.com"], None),
    evm("polygon", "Polygon", "pol", "net-polygon", "https://polygonscan.com/{}", &["https://polygon-bor-rpc.publicnode.com"], Some("https://polygon.blockscout.com")),
    evm("arbitrum", "Arbitrum", "eth-arbitrum", "net-arbitrum", "https://arbiscan.io/{}", &["https://arbitrum-one-rpc.publicnode.com"], Some("https://arbitrum.blockscout.com")),
    evm("optimism", "Optimism", "eth-optimism", "net-optimism", "https://optimistic.etherscan.io/{}", &["https://optimism-rpc.publicnode.com"], None),
    evm("base", "Base", "eth-base", "net-base", "https://basescan.org/{}", &["https://base-rpc.publicnode.com"], Some("https://base.blockscout.com")),
    evm("avalanche", "Avalanche C-Chain", "avax", "net-avalanche", "https://snowtrace.io/{}", &["https://avalanche-c-chain-rpc.publicnode.com"], None),
    Network {
        id: "solana",
        name: "Solana",
        family: Family::Solana,
        native: "sol",
        badge: "sol",
        explorer_tx: "https://solscan.io/tx/{}",
        explorer_address: "https://solscan.io/account/{}",
        endpoints: &["https://api.mainnet-beta.solana.com", "https://solana-rpc.publicnode.com"],
        history: None,
        chain_id: "",
        denom: "",
        gas_price: 0.0,
    },
    Network {
        id: "tron",
        name: "Tron",
        family: Family::Tron,
        native: "trx",
        badge: "trx",
        explorer_tx: "https://tronscan.org/#/transaction/{}",
        explorer_address: "https://tronscan.org/#/address/{}",
        endpoints: &["https://api.trongrid.io"],
        history: None,
        chain_id: "",
        denom: "",
        gas_price: 0.0,
    },
    Network {
        id: "cosmos",
        name: "Cosmos Hub",
        family: Family::Cosmos,
        native: "atom",
        badge: "atom",
        explorer_tx: "https://www.mintscan.io/cosmos/tx/{}",
        explorer_address: "https://www.mintscan.io/cosmos/address/{}",
        endpoints: &["https://cosmos-rest.publicnode.com"],
        history: None,
        chain_id: "cosmoshub-4",
        denom: "uatom",
        gas_price: 0.01,
    },
    Network {
        id: "osmosis",
        name: "Osmosis",
        family: Family::Cosmos,
        native: "osmo",
        badge: "osmo",
        explorer_tx: "https://www.mintscan.io/osmosis/tx/{}",
        explorer_address: "https://www.mintscan.io/osmosis/address/{}",
        endpoints: &["https://osmosis-rest.publicnode.com"],
        history: None,
        chain_id: "osmosis-1",
        denom: "uosmo",
        gas_price: 0.03,
    },
];

const fn coin(id: &'static str, symbol: &'static str, name: &'static str, network: &'static str, decimals: u8, gecko: &'static str, icon: &'static str, color: [u8; 3]) -> Asset {
    Asset { id, symbol, name, network, decimals, contract: None, gecko, icon, color }
}

const fn token(id: &'static str, symbol: &'static str, name: &'static str, network: &'static str, decimals: u8, contract: &'static str, gecko: &'static str, icon: &'static str, color: [u8; 3]) -> Asset {
    Asset { id, symbol, name, network, decimals, contract: Some(contract), gecko, icon, color }
}

const USDT: [u8; 3] = [0x26, 0xa1, 0x7b];
const USDC: [u8; 3] = [0x27, 0x75, 0xca];
const ETH: [u8; 3] = [0x7b, 0x8c, 0xe8];

pub static ASSETS: &[Asset] = &[
    coin("btc", "BTC", "Bitcoin", "bitcoin", 8, "bitcoin", "btc", [0xf7, 0x93, 0x1a]),
    coin("eth", "ETH", "Ethereum", "ethereum", 18, "ethereum", "eth", ETH),
    coin("sol", "SOL", "Solana", "solana", 9, "solana", "sol", [0x9b, 0x5c, 0xf6]),
    coin("bnb", "BNB", "BNB", "bsc", 18, "binancecoin", "bnb", [0xf0, 0xb9, 0x0b]),
    coin("trx", "TRX", "Tron", "tron", 6, "tron", "trx", [0xeb, 0x2f, 0x32]),
    coin("ltc", "LTC", "Litecoin", "litecoin", 8, "litecoin", "ltc", [0x5a, 0x7c, 0xc0]),
    coin("doge", "DOGE", "Dogecoin", "dogecoin", 8, "dogecoin", "doge", [0xc2, 0xa6, 0x33]),
    coin("bch", "BCH", "Bitcoin Cash", "bitcoincash", 8, "bitcoin-cash", "bch", [0x0a, 0xc1, 0x8e]),
    coin("avax", "AVAX", "Avalanche", "avalanche", 18, "avalanche-2", "avax", [0xe8, 0x41, 0x42]),
    coin("pol", "POL", "Polygon", "polygon", 18, "polygon-ecosystem-token", "pol", [0x82, 0x47, 0xe5]),
    coin("atom", "ATOM", "Cosmos", "cosmos", 6, "cosmos", "atom", [0x6f, 0x73, 0x90]),
    coin("osmo", "OSMO", "Osmosis", "osmosis", 6, "osmosis", "osmo", [0x75, 0x0b, 0xbb]),
    coin("dash", "DASH", "Dash", "dash", 8, "dash", "dash", [0x00, 0x8c, 0xe7]),
    coin("eth-arbitrum", "ETH", "Ethereum", "arbitrum", 18, "ethereum", "eth", ETH),
    coin("eth-optimism", "ETH", "Ethereum", "optimism", 18, "ethereum", "eth", ETH),
    coin("eth-base", "ETH", "Ethereum", "base", 18, "ethereum", "eth", ETH),
    token("usdt-eth", "USDT", "Tether", "ethereum", 6, "0xdAC17F958D2ee523a2206206994597C13D831ec7", "tether", "usdt", USDT),
    token("usdc-eth", "USDC", "USD Coin", "ethereum", 6, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", "usd-coin", "usdc", USDC),
    token("dai-eth", "DAI", "Dai", "ethereum", 18, "0x6B175474E89094C44Da98b954EedeAC495271d0F", "dai", "dai", [0xf5, 0xac, 0x37]),
    token("wbtc-eth", "WBTC", "Wrapped Bitcoin", "ethereum", 8, "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", "wrapped-bitcoin", "wbtc", [0xf0, 0x92, 0x42]),
    token("link-eth", "LINK", "Chainlink", "ethereum", 18, "0x514910771AF9Ca656af840dff83E8264EcF986CA", "chainlink", "link", [0x2a, 0x5a, 0xda]),
    token("uni-eth", "UNI", "Uniswap", "ethereum", 18, "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984", "uniswap", "uni", [0xff, 0x00, 0x7a]),
    token("shib-eth", "SHIB", "Shiba Inu", "ethereum", 18, "0x95aD61b0a150d79219dCF64E1E6Cc01f0B64C4cE", "shiba-inu", "shib", [0xe4, 0x2d, 0x04]),
    token("pepe-eth", "PEPE", "Pepe", "ethereum", 18, "0x6982508145454Ce325dDbE47a25d4ec3d2311933", "pepe", "pepe", [0x4c, 0x9a, 0x2a]),
    token("usdt-tron", "USDT", "Tether", "tron", 6, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "tether", "usdt", USDT),
    token("usdc-solana", "USDC", "USD Coin", "solana", 6, "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "usd-coin", "usdc", USDC),
    token("usdt-solana", "USDT", "Tether", "solana", 6, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB", "tether", "usdt", USDT),
    token("usdt-bsc", "USDT", "Tether", "bsc", 18, "0x55d398326f99059fF775485246999027B3197955", "tether", "usdt", USDT),
    token("usdc-bsc", "USDC", "USD Coin", "bsc", 18, "0x8AC76a51cc950d9822D68b83fE1Ad97B32Cd580d", "usd-coin", "usdc", USDC),
    token("usdt-polygon", "USDT", "Tether", "polygon", 6, "0xc2132D05D31c914a87C6611C10748AEb04B58e8F", "tether", "usdt", USDT),
    token("usdc-polygon", "USDC", "USD Coin", "polygon", 6, "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359", "usd-coin", "usdc", USDC),
    token("usdc-arbitrum", "USDC", "USD Coin", "arbitrum", 6, "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", "usd-coin", "usdc", USDC),
    token("usdt-arbitrum", "USDT", "Tether", "arbitrum", 6, "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", "tether", "usdt", USDT),
    token("arb-arbitrum", "ARB", "Arbitrum", "arbitrum", 18, "0x912CE59144191C1204E64559FE8253a0e49E6548", "arbitrum", "arb", [0x28, 0xa0, 0xf0]),
    token("usdc-optimism", "USDC", "USD Coin", "optimism", 6, "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", "usd-coin", "usdc", USDC),
    token("op-optimism", "OP", "Optimism", "optimism", 18, "0x4200000000000000000000000000000000000042", "optimism", "op", [0xff, 0x04, 0x20]),
    token("usdc-base", "USDC", "USD Coin", "base", 6, "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", "usd-coin", "usdc", USDC),
    token("usdc-avalanche", "USDC", "USD Coin", "avalanche", 6, "0xB97EF9Ef8734C71904D8002F8b6Bc66Dd9c48a6E", "usd-coin", "usdc", USDC),
    token("usdt-avalanche", "USDT", "Tether", "avalanche", 6, "0x9702230A8Ea53601f5cD2dc00fDBc13d4dF4A8c7", "tether", "usdt", USDT),
];

pub fn network(id: &str) -> &'static Network {
    NETWORKS.iter().find(|n| n.id == id).unwrap_or(&NETWORKS[0])
}

pub fn asset(id: &str) -> &'static Asset {
    ASSETS.iter().find(|a| a.id == id).unwrap_or(&ASSETS[0])
}

pub fn assets_on(network: &str) -> impl Iterator<Item = &'static Asset> + '_ {
    ASSETS.iter().filter(move |a| a.network == network)
}

pub fn gecko_ids() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = ASSETS.iter().map(|a| a.gecko).collect();
    ids.sort();
    ids.dedup();

    ids
}

pub fn explorer_tx(network: &Network, hash: &str) -> String {
    match network.family {
        Family::Evm => network.explorer_tx.replace("{}", &format!("tx/{hash}")),
        _ => network.explorer_tx.replace("{}", hash),
    }
}

pub fn explorer_address(network: &Network, address: &str) -> String {
    match network.family {
        Family::Evm => network.explorer_address.replace("{}", &format!("address/{address}")),
        _ => network.explorer_address.replace("{}", address),
    }
}
