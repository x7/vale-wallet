#pragma once

#include "vale/bytes.hpp"

#include <optional>

namespace vale {

std::string base58_encode(const Bytes& data);
std::optional<Bytes> base58_decode(std::string_view text);
std::string base58check_encode(const Bytes& payload);
std::optional<Bytes> base58check_decode(std::string_view text);

enum class Bech32Variant { Bech32, Bech32m };

struct Bech32Data {
    std::string hrp;
    Bytes data;
    Bech32Variant variant;
};

Bytes convert_bits(const Bytes& data, int from, int to, bool pad);
std::string bech32_encode(std::string_view hrp, const Bytes& values, Bech32Variant variant);
std::optional<Bech32Data> bech32_decode(std::string_view text);

std::string segwit_encode(std::string_view hrp, int version, const Bytes& program);
std::optional<std::pair<int, Bytes>> segwit_decode(std::string_view hrp, std::string_view address);

std::string cashaddr_encode(std::string_view prefix, uint8_t type, const Bytes& hash);
std::optional<std::pair<uint8_t, Bytes>> cashaddr_decode(std::string_view prefix, std::string_view address);

std::string base64_encode(const Bytes& data);

}
