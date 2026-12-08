#[cxx::bridge(namespace = "vale::ffi")]
mod ffi {
    #[derive(Clone, Debug, Default)]
    struct SeedSpec {
        phrase: String,
        passphrase: String,
        key: String,
    }

    #[derive(Clone, Debug)]
    struct Account {
        chain: String,
        address: String,
        path: String,
        script: String,
        scripthash: String,
        change: u32,
        index: u32,
    }

    #[derive(Clone, Debug)]
    struct UtxoIn {
        txid: String,
        vout: u32,
        value: u64,
        change: u32,
        index: u32,
    }

    #[derive(Clone, Debug, Default)]
    struct UtxoPlan {
        raw: String,
        txid: String,
        fee: u64,
        sent: u64,
        change: u64,
        vsize: u64,
    }

    #[derive(Clone, Debug)]
    struct TxIo {
        txid: String,
        vout: u32,
        value: u64,
        script: String,
    }

    #[derive(Clone, Debug)]
    struct ParsedTx {
        txid: String,
        inputs: Vec<TxIo>,
        outputs: Vec<TxIo>,
    }

    #[derive(Clone, Debug, Default)]
    struct EvmTx {
        nonce: u64,
        gas_limit: u64,
        max_fee: String,
        max_priority: String,
        gas_price: String,
        to: String,
        value: String,
        data: String,
    }

    #[derive(Clone, Debug, Default)]
    struct SignedTx {
        raw: String,
        hash: String,
    }

    #[derive(Clone, Debug, Default)]
    struct SolTransfer {
        blockhash: String,
        to: String,
        amount: u64,
        mint: String,
        decimals: u8,
    }

    #[derive(Clone, Debug, Default)]
    struct CosmosSend {
        chain_id: String,
        account_number: u64,
        sequence: u64,
        to: String,
        amount: String,
        denom: String,
        fee: String,
        gas: u64,
        memo: String,
    }

    unsafe extern "C++" {
        include!("vale-core/cpp/ffi.hpp");

        fn core_version() -> String;
        fn generate_mnemonic(entropy: &[u8]) -> Result<String>;
        fn validate_mnemonic(phrase: &str) -> bool;
        fn normalize_mnemonic(phrase: &str) -> String;
        fn suggest_words(prefix: &str, limit: usize) -> Vec<String>;
        fn is_word(word: &str) -> bool;

        fn derive_accounts(seed: &SeedSpec, chain: &str, change: u32, start: u32, count: u32) -> Result<Vec<Account>>;
        fn private_key_valid(chain: &str, key: &str) -> bool;
        fn validate_address(chain: &str, address: &str) -> bool;

        #[allow(clippy::too_many_arguments)]
        fn utxo_plan(
            seed: &SeedSpec,
            chain: &str,
            utxos: &[UtxoIn],
            to: &str,
            amount: u64,
            fee_rate: f64,
            change_index: u32,
            send_all: bool,
            sign: bool,
        ) -> Result<UtxoPlan>;
        fn utxo_parse(raw: &str) -> Result<ParsedTx>;

        fn evm_sign(seed: &SeedSpec, chain: &str, tx: &EvmTx) -> Result<SignedTx>;
        fn erc20_transfer(to: &str, amount: &str) -> Result<String>;

        fn sol_sign(seed: &SeedSpec, transfer: &SolTransfer) -> Result<SignedTx>;
        fn sol_token_account(owner: &str, mint: &str) -> Result<String>;

        fn tron_sign(seed: &SeedSpec, txid: &str, raw_data_hex: &str, expect_hex: &str) -> Result<String>;
        fn tron_trc20_parameter(to: &str, amount: &str) -> Result<String>;
        fn tron_hex_address(address: &str) -> Result<String>;

        fn cosmos_sign(seed: &SeedSpec, chain: &str, send: &CosmosSend) -> Result<SignedTx>;

        fn vault_seal(password: &str, plain: &[u8], salt: &[u8], nonce: &[u8]) -> Result<Vec<u8>>;
        fn vault_open(password: &str, blob: &[u8]) -> Result<Vec<u8>>;
    }
}

pub use ffi::*;
pub use cxx::Exception;
