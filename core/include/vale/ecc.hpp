#pragma once

#include "vale/bytes.hpp"

namespace vale::ecc {

bool valid_secret(const uint8_t* key);
Bytes public_key(const Secret& key, bool compressed);
Bytes uncompress(const Bytes& pubkey);
bool tweak_add(Secret& key, const uint8_t* tweak);

Bytes sign_der(const Secret& key, const Bytes& digest);
Bytes sign_compact(const Secret& key, const Bytes& digest);
Bytes sign_recoverable(const Secret& key, const Bytes& digest, int& recid);

Bytes ed25519_public(const Secret& seed);
Bytes ed25519_sign(const Secret& seed, const Bytes& message);
bool ed25519_on_curve(const Bytes& point);

}
