#pragma once

#include "rust/cxx.h"

namespace vale::ffi {

struct SeedSpec;
struct Account;
struct UtxoIn;
struct UtxoPlan;
struct ParsedTx;
struct EvmTx;
struct SignedTx;
struct SolTransfer;
struct CosmosSend;

rust::String core_version();
rust::String generate_mnemonic(rust::Slice<const uint8_t> entropy);
bool validate_mnemonic(rust::Str phrase);
rust::String normalize_mnemonic(rust::Str phrase);
rust::Vec<rust::String> suggest_words(rust::Str prefix, size_t limit);
bool is_word(rust::Str word);

rust::Vec<Account> derive_accounts(const SeedSpec& seed, rust::Str chain, uint32_t change, uint32_t start, uint32_t count);
bool private_key_valid(rust::Str chain, rust::Str key);
bool validate_address(rust::Str chain, rust::Str address);

UtxoPlan utxo_plan(const SeedSpec& seed, rust::Str chain, rust::Slice<const UtxoIn> utxos, rust::Str to, uint64_t amount,
                   double fee_rate, uint32_t change_index, bool send_all, bool sign);
ParsedTx utxo_parse(rust::Str raw);

SignedTx evm_sign(const SeedSpec& seed, rust::Str chain, const EvmTx& tx);
rust::String erc20_transfer(rust::Str to, rust::Str amount);

SignedTx sol_sign(const SeedSpec& seed, const SolTransfer& transfer);
rust::String sol_token_account(rust::Str owner, rust::Str mint);

rust::String tron_sign(const SeedSpec& seed, rust::Str txid, rust::Str raw_data_hex, rust::Str expect_hex);
rust::String tron_trc20_parameter(rust::Str to, rust::Str amount);
rust::String tron_hex_address(rust::Str address);

SignedTx cosmos_sign(const SeedSpec& seed, rust::Str chain, const CosmosSend& send);

rust::Vec<uint8_t> vault_seal(rust::Str password, rust::Slice<const uint8_t> plain, rust::Slice<const uint8_t> salt,
                              rust::Slice<const uint8_t> nonce);
rust::Vec<uint8_t> vault_open(rust::Str password, rust::Slice<const uint8_t> blob);

}
