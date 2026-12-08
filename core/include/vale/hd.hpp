#pragma once

#include "vale/bytes.hpp"

namespace vale {

constexpr uint32_t HARDENED = 0x80000000;

enum class Curve { Secp256k1, Ed25519 };

struct ExtendedKey {
    Secret key;
    Secret chain_code;
};

std::vector<uint32_t> parse_path(std::string_view path);
std::string format_path(const std::vector<uint32_t>& path);

ExtendedKey master_key(const Secret& seed, Curve curve);
ExtendedKey derive_child(const ExtendedKey& parent, uint32_t index, Curve curve);
ExtendedKey derive_path(const Secret& seed, const std::vector<uint32_t>& path, Curve curve);

}
