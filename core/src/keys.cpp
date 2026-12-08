#include "vale/keys.hpp"

#include "vale/bip39.hpp"
#include "vale/ecc.hpp"
#include "vale/encoding.hpp"
#include "vale/hd.hpp"

#include <charconv>

namespace vale {

namespace {

std::vector<uint32_t> path_for(const Chain& chain, uint32_t change, uint32_t index) {
    uint32_t coin = chain.coin_type | HARDENED;
    if(chain.family == Family::Solana) {
        return {44 | HARDENED, coin, index | HARDENED, 0 | HARDENED};
    }

    if(chain.family == Family::Utxo) {
        return {chain.purpose | HARDENED, coin, 0 | HARDENED, change, index};
    }

    return {44 | HARDENED, coin, 0 | HARDENED, 0, index};
}

Bytes parse_byte_array(std::string_view text) {
    Bytes out;
    text = trim(text);
    text.remove_prefix(1);
    while(!text.empty() && text.front() != ']') {
        size_t comma = text.find_first_of(",]");
        std::string_view item = trim(text.substr(0, comma));
        int value = -1;
        std::from_chars(item.data(), item.data() + item.size(), value);
        if(value < 0 || value > 255) {
            throw Error("Invalid key array");
        }

        out.push_back(static_cast<uint8_t>(value));
        text = comma == std::string_view::npos ? std::string_view() : text.substr(comma + (text[comma] == ',' ? 1 : 0));
    }

    return out;
}

Secret solana_key(std::string_view text) {
    Bytes raw;
    if(text.front() == '[') {
        raw = parse_byte_array(text);
    }

    if(raw.empty() && text.size() == 64 && is_hex(text)) {
        raw = from_hex(text);
    }

    if(raw.empty()) {
        raw = base58_decode(text).value_or(Bytes());
    }

    if(raw.size() != 32 && raw.size() != 64) {
        throw Error("That doesn't look like a Solana private key");
    }

    Secret seed(raw.data(), 32);
    if(raw.size() == 64 && ecc::ed25519_public(seed) != Bytes(raw.begin() + 32, raw.end())) {
        wipe(raw.data(), raw.size());
        throw Error("Solana key pair doesn't match");
    }

    wipe(raw.data(), raw.size());

    return seed;
}

Secret wif_key(const Chain& chain, std::string_view text) {
    auto payload = base58check_decode(text);
    if(!payload || (*payload)[0] != chain.wif) {
        return Secret();
    }

    if(payload->size() == 33) {
        throw Error("Uncompressed keys aren't supported");
    }

    if(payload->size() != 34 || (*payload)[33] != 0x01) {
        return Secret();
    }

    Secret key(payload->data() + 1, 32);
    wipe(payload->data(), payload->size());

    return key;
}

}

Secret parse_private_key(const Chain& chain, std::string_view text) {
    text = trim(text);
    if(text.empty()) {
        throw Error("Enter a private key");
    }

    if(chain.family == Family::Solana) {
        return solana_key(text);
    }

    Secret key;
    if(chain.family == Family::Utxo) {
        key = wif_key(chain, text);
    }

    std::string_view hex = text.substr(0, 2) == "0x" ? text.substr(2) : text;
    if(key.empty() && hex.size() == 64 && is_hex(hex)) {
        key = Secret(from_hex(hex));
    }

    if(key.empty() || !ecc::valid_secret(key.data())) {
        throw Error("That private key isn't valid for this network");
    }

    return key;
}

Signer::Signer(const Chain& chain, const SeedSpec& spec) : chain(chain) {
    if(!spec.key.empty()) {
        raw = parse_private_key(chain, spec.key);
        return;
    }

    if(!mnemonic_valid(spec.phrase)) {
        throw Error("Recovery phrase is not valid");
    }

    seed = mnemonic_to_seed(spec.phrase, spec.passphrase);
}

Secret Signer::secret(uint32_t change, uint32_t index) const {
    if(imported()) {
        return raw;
    }

    Curve curve = chain.family == Family::Solana ? Curve::Ed25519 : Curve::Secp256k1;

    return derive_path(seed, path_for(chain, change, index), curve).key;
}

Bytes Signer::public_key(uint32_t change, uint32_t index) const {
    Secret key = secret(change, index);
    if(chain.family == Family::Solana) {
        return ecc::ed25519_public(key);
    }

    return ecc::public_key(key, true);
}

std::string Signer::path(uint32_t change, uint32_t index) const {
    if(imported()) {
        return "imported";
    }

    return format_path(path_for(chain, change, index));
}

}
