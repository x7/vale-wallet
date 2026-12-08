#include "vale/hd.hpp"

#include "vale/ecc.hpp"
#include "vale/hash.hpp"

#include <charconv>

namespace vale {

namespace {

ExtendedKey split(const Secret& digest) {
    return ExtendedKey{Secret(digest.data(), 32), Secret(digest.data() + 32, 32)};
}

uint32_t parse_index(std::string_view part) {
    bool hardened = !part.empty() && (part.back() == '\'' || part.back() == 'h' || part.back() == 'H');
    if(hardened) {
        part.remove_suffix(1);
    }

    uint32_t value = 0;
    auto [end, err] = std::from_chars(part.data(), part.data() + part.size(), value);
    if(err != std::errc() || end != part.data() + part.size() || value >= HARDENED) {
        throw Error("Invalid derivation path");
    }

    return hardened ? value | HARDENED : value;
}

}

std::vector<uint32_t> parse_path(std::string_view path) {
    path = trim(path);
    if(path.empty() || path[0] != 'm') {
        throw Error("Derivation path must start with m");
    }

    std::vector<uint32_t> out;
    path.remove_prefix(1);
    while(!path.empty()) {
        if(path[0] != '/') {
            throw Error("Invalid derivation path");
        }

        path.remove_prefix(1);
        size_t next = path.find('/');
        out.push_back(parse_index(path.substr(0, next)));
        path = next == std::string_view::npos ? std::string_view() : path.substr(next);
    }

    return out;
}

std::string format_path(const std::vector<uint32_t>& path) {
    std::string out = "m";
    for(uint32_t index : path) {
        out += "/" + std::to_string(index & ~HARDENED);
        if(index & HARDENED) {
            out += "'";
        }
    }

    return out;
}

ExtendedKey master_key(const Secret& seed, Curve curve) {
    std::string_view label = curve == Curve::Secp256k1 ? "Bitcoin seed" : "ed25519 seed";
    auto key = reinterpret_cast<const uint8_t*>(label.data());
    ExtendedKey master = split(hmac_sha512(key, label.size(), seed.data(), seed.size()));
    if(curve == Curve::Secp256k1 && !ecc::valid_secret(master.key.data())) {
        throw Error("Seed produced an invalid master key");
    }

    return master;
}

ExtendedKey derive_child(const ExtendedKey& parent, uint32_t index, Curve curve) {
    bool hardened = index & HARDENED;
    if(curve == Curve::Ed25519 && !hardened) {
        throw Error("ed25519 only supports hardened derivation");
    }

    Bytes data;
    if(hardened) {
        data.push_back(0);
        append(data, parent.key.bytes());
    }

    if(!hardened) {
        data = ecc::public_key(parent.key, true);
    }

    append_u32be(data, index);
    Secret digest = hmac_sha512(parent.chain_code.data(), parent.chain_code.size(), data.data(), data.size());
    wipe(data.data(), data.size());

    ExtendedKey child = split(digest);
    if(curve == Curve::Ed25519) {
        return child;
    }

    Secret tweak = child.key;
    child.key = parent.key;
    if(!ecc::valid_secret(tweak.data()) || !ecc::tweak_add(child.key, tweak.data())) {
        throw Error("Derived an invalid key, try the next index");
    }

    return child;
}

ExtendedKey derive_path(const Secret& seed, const std::vector<uint32_t>& path, Curve curve) {
    ExtendedKey node = master_key(seed, curve);
    for(uint32_t index : path) {
        node = derive_child(node, index, curve);
    }

    return node;
}

}
