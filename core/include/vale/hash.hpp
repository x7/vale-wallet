#pragma once

#include "vale/bytes.hpp"

namespace vale {

Bytes sha256(const uint8_t* data, size_t len);
Bytes sha256(const Bytes& data);
Bytes sha256d(const Bytes& data);
Bytes sha512(const Bytes& data);
Bytes ripemd160(const Bytes& data);
Bytes hash160(const Bytes& data);
Bytes keccak256(const uint8_t* data, size_t len);
Bytes keccak256(const Bytes& data);

Bytes hmac_sha256(const Bytes& key, const Bytes& data);
Secret hmac_sha512(const uint8_t* key, size_t key_len, const uint8_t* data, size_t len);
Secret pbkdf2_sha512(std::string_view password, std::string_view salt, uint32_t iterations, size_t len);

}
