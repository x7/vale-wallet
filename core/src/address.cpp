#include "vale/address.hpp"

#include "vale/ecc.hpp"
#include "vale/encoding.hpp"
#include "vale/hash.hpp"

#include <cctype>

namespace vale {

namespace {

Bytes evm_bytes(const Bytes& pubkey) {
    Bytes full = pubkey.size() == 65 ? pubkey : ecc::uncompress(pubkey);
    Bytes hash = keccak256(full.data() + 1, full.size() - 1);

    return Bytes(hash.begin() + 12, hash.end());
}

std::string utxo_address(const Chain& chain, const Bytes& pubkey) {
    Bytes hash = hash160(pubkey);
    if(chain.segwit) {
        return segwit_encode(chain.hrp, 0, hash);
    }

    if(!chain.cash_prefix.empty()) {
        return cashaddr_encode(chain.cash_prefix, 0, hash);
    }

    Bytes payload = {chain.p2pkh};
    append(payload, hash);

    return base58check_encode(payload);
}

std::optional<Bytes> legacy_script(const Chain& chain, std::string_view address) {
    auto payload = base58check_decode(address);
    if(!payload || payload->size() != 21) {
        return std::nullopt;
    }

    Bytes hash(payload->begin() + 1, payload->end());
    if((*payload)[0] == chain.p2pkh) {
        return p2pkh_script(hash);
    }

    if((*payload)[0] == chain.p2sh) {
        return p2sh_script(hash);
    }

    return std::nullopt;
}

std::optional<Bytes> cash_script(const Chain& chain, std::string_view address) {
    auto decoded = cashaddr_decode(chain.cash_prefix, address);
    if(!decoded || decoded->second.size() != 20) {
        return std::nullopt;
    }

    if(decoded->first == 0) {
        return p2pkh_script(decoded->second);
    }

    if(decoded->first == 1) {
        return p2sh_script(decoded->second);
    }

    return std::nullopt;
}

bool has_mixed_letters(std::string_view hex) {
    bool upper = false;
    bool low = false;
    for(char c : hex) {
        upper = upper || std::isupper(static_cast<unsigned char>(c));
        low = low || std::islower(static_cast<unsigned char>(c));
    }

    return upper && low;
}

}

Bytes p2pkh_script(const Bytes& hash) {
    Bytes script = {0x76, 0xa9, 0x14};
    append(script, hash);
    script.push_back(0x88);
    script.push_back(0xac);

    return script;
}

Bytes p2sh_script(const Bytes& hash) {
    Bytes script = {0xa9, 0x14};
    append(script, hash);
    script.push_back(0x87);

    return script;
}

Bytes witness_script(int version, const Bytes& program) {
    uint8_t op = version == 0 ? 0 : static_cast<uint8_t>(0x50 + version);
    Bytes script = {op, static_cast<uint8_t>(program.size())};
    append(script, program);

    return script;
}

Bytes script_for_pubkey(const Chain& chain, const Bytes& pubkey) {
    if(chain.family != Family::Utxo) {
        throw Error("Scripts only exist on UTXO chains");
    }

    if(chain.segwit) {
        return witness_script(0, hash160(pubkey));
    }

    return p2pkh_script(hash160(pubkey));
}

std::string address_for_pubkey(const Chain& chain, const Bytes& pubkey) {
    switch(chain.family) {
        case Family::Utxo:
            return utxo_address(chain, pubkey);
        case Family::Evm:
            return evm_checksum(evm_bytes(pubkey));
        case Family::Solana:
            return base58_encode(pubkey);
        case Family::Cosmos:
            return bech32_encode(chain.hrp, convert_bits(hash160(pubkey), 8, 5, true), Bech32Variant::Bech32);
        case Family::Tron:
            break;
    }

    Bytes payload = {0x41};
    append(payload, evm_bytes(pubkey));

    return base58check_encode(payload);
}

std::optional<Bytes> script_for_address(const Chain& chain, std::string_view address) {
    address = trim(address);
    if(chain.segwit) {
        auto witness = segwit_decode(chain.hrp, address);
        if(witness) {
            return witness_script(witness->first, witness->second);
        }
    }

    if(!chain.cash_prefix.empty()) {
        auto script = cash_script(chain, address);
        if(script) {
            return script;
        }
    }

    return legacy_script(chain, address);
}

bool address_valid(const Chain& chain, std::string_view address) {
    switch(chain.family) {
        case Family::Utxo:
            return script_for_address(chain, address).has_value();
        case Family::Evm:
            return evm_parse(address).has_value();
        case Family::Tron:
            return tron_parse(address).has_value();
        case Family::Solana:
            return solana_parse(address).has_value();
        case Family::Cosmos:
            return cosmos_parse(chain.hrp, address).has_value();
    }

    return false;
}

Bytes electrum_scripthash(const Bytes& script) {
    return reversed(sha256(script));
}

std::string evm_checksum(const Bytes& address) {
    std::string hex = to_hex(address);
    Bytes hash = keccak256(reinterpret_cast<const uint8_t*>(hex.data()), hex.size());
    for(size_t i = 0; i < hex.size(); i++) {
        int nibble = (hash[i / 2] >> (i % 2 == 0 ? 4 : 0)) & 15;
        if(std::isalpha(static_cast<unsigned char>(hex[i])) && nibble >= 8) {
            hex[i] = static_cast<char>(std::toupper(static_cast<unsigned char>(hex[i])));
        }
    }

    return "0x" + hex;
}

std::optional<Bytes> evm_parse(std::string_view address) {
    address = trim(address);
    if(address.size() != 42 || address[0] != '0' || (address[1] != 'x' && address[1] != 'X')) {
        return std::nullopt;
    }

    std::string_view body = address.substr(2);
    if(!is_hex(body)) {
        return std::nullopt;
    }

    Bytes raw = from_hex(body);
    if(has_mixed_letters(body) && evm_checksum(raw).substr(2) != body) {
        return std::nullopt;
    }

    return raw;
}

std::optional<Bytes> tron_parse(std::string_view address) {
    auto payload = base58check_decode(trim(address));
    if(!payload || payload->size() != 21 || (*payload)[0] != 0x41) {
        return std::nullopt;
    }

    return payload;
}

std::optional<Bytes> solana_parse(std::string_view address) {
    address = trim(address);
    if(address.size() < 32 || address.size() > 44) {
        return std::nullopt;
    }

    auto raw = base58_decode(address);
    if(!raw || raw->size() != 32) {
        return std::nullopt;
    }

    return raw;
}

std::optional<Bytes> cosmos_parse(std::string_view hrp, std::string_view address) {
    auto decoded = bech32_decode(trim(address));
    if(!decoded || decoded->hrp != hrp || decoded->variant != Bech32Variant::Bech32) {
        return std::nullopt;
    }

    try {
        Bytes raw = convert_bits(decoded->data, 5, 8, false);
        if(raw.size() == 20 || raw.size() == 32) {
            return raw;
        }
    } catch(const Error&) {
        return std::nullopt;
    }

    return std::nullopt;
}

}
