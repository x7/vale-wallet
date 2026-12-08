#include "vale-core/cpp/ffi.hpp"
#include "vale-core/src/lib.rs.h"

#include "vale/address.hpp"
#include "vale/bip39.hpp"
#include "vale/cosmos.hpp"
#include "vale/evm.hpp"
#include "vale/keystore.hpp"
#include "vale/solana.hpp"
#include "vale/tron.hpp"
#include "vale/utxo.hpp"

namespace vale::ffi {

namespace {

struct PlainSeed {
    vale::SeedSpec spec;

    explicit PlainSeed(const SeedSpec& seed) {
        spec.phrase = std::string(seed.phrase);
        spec.passphrase = std::string(seed.passphrase);
        spec.key = std::string(seed.key);
    }

    ~PlainSeed() {
        wipe(spec.phrase.data(), spec.phrase.size());
        wipe(spec.passphrase.data(), spec.passphrase.size());
        wipe(spec.key.data(), spec.key.size());
    }
};

Signer signer_for(const SeedSpec& seed, rust::Str chain) {
    PlainSeed plain(seed);
    return Signer(find_chain(std::string(chain)), plain.spec);
}

Bytes bytes(rust::Slice<const uint8_t> slice) {
    return Bytes(slice.begin(), slice.end());
}

rust::Vec<uint8_t> to_vec(const uint8_t* data, size_t len) {
    rust::Vec<uint8_t> out;
    out.reserve(len);
    for(size_t i = 0; i < len; i++) {
        out.push_back(data[i]);
    }

    return out;
}

Account account_at(const Signer& signer, uint32_t change, uint32_t index) {
    Bytes pub = signer.public_key(change, index);
    Account acc;
    acc.chain = std::string(signer.chain.id);
    acc.address = address_for_pubkey(signer.chain, pub);
    acc.path = signer.path(change, index);
    acc.change = change;
    acc.index = index;
    if(signer.chain.family != Family::Utxo) {
        return acc;
    }

    Bytes script = script_for_pubkey(signer.chain, pub);
    acc.script = to_hex(script);
    acc.scripthash = to_hex(electrum_scripthash(script));

    return acc;
}

SignedTx to_signed(const vale::SignedTx& tx) {
    SignedTx out;
    out.raw = tx.raw;
    out.hash = tx.hash;

    return out;
}

}

rust::String core_version() {
    return "vale-core 0.1.0";
}

rust::String generate_mnemonic(rust::Slice<const uint8_t> entropy) {
    Bytes raw = bytes(entropy);
    std::string phrase = mnemonic_from_entropy(raw);
    wipe(raw.data(), raw.size());
    rust::String out(phrase);
    wipe(phrase.data(), phrase.size());

    return out;
}

bool validate_mnemonic(rust::Str phrase) {
    return mnemonic_valid(std::string(phrase));
}

rust::String normalize_mnemonic(rust::Str phrase) {
    return normalize_phrase(std::string(phrase));
}

rust::Vec<rust::String> suggest_words(rust::Str prefix, size_t limit) {
    rust::Vec<rust::String> out;
    for(const auto& word : words_with_prefix(lower(std::string(prefix)), limit)) {
        out.push_back(word);
    }

    return out;
}

bool is_word(rust::Str word) {
    return word_index(lower(std::string(word))) >= 0;
}

rust::Vec<Account> derive_accounts(const SeedSpec& seed, rust::Str chain, uint32_t change, uint32_t start, uint32_t count) {
    Signer signer = signer_for(seed, chain);
    rust::Vec<Account> out;
    for(uint32_t i = 0; i < count; i++) {
        out.push_back(account_at(signer, change, start + i));
    }

    return out;
}

bool private_key_valid(rust::Str chain, rust::Str key) {
    try {
        parse_private_key(find_chain(std::string(chain)), std::string(key));
        return true;
    } catch(const std::exception&) {
        return false;
    }
}

bool validate_address(rust::Str chain, rust::Str address) {
    return address_valid(find_chain(std::string(chain)), std::string(address));
}

UtxoPlan utxo_plan(const SeedSpec& seed, rust::Str chain, rust::Slice<const UtxoIn> utxos, rust::Str to, uint64_t amount,
                   double fee_rate, uint32_t change_index, bool send_all, bool sign) {
    UtxoRequest req;
    for(const auto& u : utxos) {
        req.utxos.push_back(Utxo{std::string(u.txid), u.vout, u.value, u.change, u.index});
    }

    req.to = std::string(to);
    req.amount = amount;
    req.fee_rate = fee_rate;
    req.change_index = change_index;
    req.send_all = send_all;

    vale::UtxoPlan plan = plan_utxo(signer_for(seed, chain), req, sign);
    UtxoPlan out;
    out.raw = plan.raw;
    out.txid = plan.txid;
    out.fee = plan.fee;
    out.sent = plan.sent;
    out.change = plan.change;
    out.vsize = plan.vsize;

    return out;
}

ParsedTx utxo_parse(rust::Str raw) {
    vale::ParsedTx tx = parse_tx(from_hex(std::string(raw)));
    ParsedTx out;
    out.txid = tx.txid;
    for(const auto& input : tx.inputs) {
        out.inputs.push_back(TxIo{input.txid, input.vout, 0, ""});
    }

    for(size_t i = 0; i < tx.outputs.size(); i++) {
        out.outputs.push_back(TxIo{"", static_cast<uint32_t>(i), tx.outputs[i].value, to_hex(tx.outputs[i].script)});
    }

    return out;
}

SignedTx evm_sign(const SeedSpec& seed, rust::Str chain, const EvmTx& tx) {
    vale::EvmTx req;
    req.nonce = tx.nonce;
    req.gas_limit = tx.gas_limit;
    req.max_fee = std::string(tx.max_fee);
    req.max_priority = std::string(tx.max_priority);
    req.gas_price = std::string(tx.gas_price);
    req.to = std::string(tx.to);
    req.value = std::string(tx.value);
    req.data = std::string(tx.data);

    return to_signed(vale::evm_sign(signer_for(seed, chain), req));
}

rust::String erc20_transfer(rust::Str to, rust::Str amount) {
    return erc20_transfer_data(std::string(to), std::string(amount));
}

SignedTx sol_sign(const SeedSpec& seed, const SolTransfer& transfer) {
    vale::SolTransfer req;
    req.blockhash = std::string(transfer.blockhash);
    req.to = std::string(transfer.to);
    req.amount = transfer.amount;
    req.mint = std::string(transfer.mint);
    req.decimals = transfer.decimals;

    return to_signed(sol_sign_transfer(signer_for(seed, "solana"), req));
}

rust::String sol_token_account(rust::Str owner, rust::Str mint) {
    return vale::sol_token_account(std::string(owner), std::string(mint));
}

rust::String tron_sign(const SeedSpec& seed, rust::Str txid, rust::Str raw_data_hex, rust::Str expect_hex) {
    return vale::tron_sign(signer_for(seed, "tron"), std::string(txid), std::string(raw_data_hex), std::string(expect_hex));
}

rust::String tron_trc20_parameter(rust::Str to, rust::Str amount) {
    return vale::tron_trc20_parameter(std::string(to), std::string(amount));
}

rust::String tron_hex_address(rust::Str address) {
    return vale::tron_hex_address(std::string(address));
}

SignedTx cosmos_sign(const SeedSpec& seed, rust::Str chain, const CosmosSend& send) {
    vale::CosmosSend req;
    req.chain_id = std::string(send.chain_id);
    req.account_number = send.account_number;
    req.sequence = send.sequence;
    req.to = std::string(send.to);
    req.amount = std::string(send.amount);
    req.denom = std::string(send.denom);
    req.fee = std::string(send.fee);
    req.gas = send.gas;
    req.memo = std::string(send.memo);

    return to_signed(cosmos_sign_send(signer_for(seed, chain), req));
}

rust::Vec<uint8_t> vault_seal(rust::Str password, rust::Slice<const uint8_t> plain, rust::Slice<const uint8_t> salt,
                              rust::Slice<const uint8_t> nonce) {
    Bytes blob = seal(std::string(password), bytes(plain), bytes(salt), bytes(nonce));
    return to_vec(blob.data(), blob.size());
}

rust::Vec<uint8_t> vault_open(rust::Str password, rust::Slice<const uint8_t> blob) {
    Secret plain = unseal(std::string(password), bytes(blob));
    return to_vec(plain.data(), plain.size());
}

}
