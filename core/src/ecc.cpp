#include "vale/ecc.hpp"

#include "secp256k1.h"
#include "secp256k1_recovery.h"

extern "C" {
#include "monocypher-ed25519.h"
int vale_ed25519_on_curve(const uint8_t point[32]);
}

namespace vale::ecc {

namespace {

const secp256k1_context* ctx() {
    static secp256k1_context* context = secp256k1_context_create(SECP256K1_CONTEXT_NONE);
    return context;
}

void check_digest(const Bytes& digest) {
    if(digest.size() != 32) {
        throw Error("Digest must be 32 bytes");
    }
}

secp256k1_pubkey parse_pubkey(const Bytes& pubkey) {
    secp256k1_pubkey parsed;
    if(!secp256k1_ec_pubkey_parse(ctx(), &parsed, pubkey.data(), pubkey.size())) {
        throw Error("Invalid public key");
    }

    return parsed;
}

Bytes serialize(const secp256k1_pubkey& key, bool compressed) {
    size_t len = compressed ? 33 : 65;
    Bytes out(len);
    unsigned int flags = compressed ? SECP256K1_EC_COMPRESSED : SECP256K1_EC_UNCOMPRESSED;
    secp256k1_ec_pubkey_serialize(ctx(), out.data(), &len, &key, flags);

    return out;
}

bool low_r(const secp256k1_ecdsa_signature& sig) {
    uint8_t compact[64];
    secp256k1_ecdsa_signature_serialize_compact(ctx(), compact, &sig);

    return compact[0] < 0x80;
}

}

bool valid_secret(const uint8_t* key) {
    return secp256k1_ec_seckey_verify(ctx(), key) == 1;
}

Bytes public_key(const Secret& key, bool compressed) {
    secp256k1_pubkey pub;
    if(key.size() != 32 || !secp256k1_ec_pubkey_create(ctx(), &pub, key.data())) {
        throw Error("Invalid private key");
    }

    return serialize(pub, compressed);
}

Bytes uncompress(const Bytes& pubkey) {
    return serialize(parse_pubkey(pubkey), false);
}

bool tweak_add(Secret& key, const uint8_t* tweak) {
    return secp256k1_ec_seckey_tweak_add(ctx(), key.data(), tweak) == 1;
}

Bytes sign_der(const Secret& key, const Bytes& digest) {
    check_digest(digest);
    secp256k1_ecdsa_signature sig;
    uint8_t extra[32] = {};
    for(uint32_t counter = 0; counter < 1024; counter++) {
        extra[0] = counter & 0xff;
        extra[1] = (counter >> 8) & 0xff;
        const void* ndata = counter == 0 ? nullptr : extra;
        if(!secp256k1_ecdsa_sign(ctx(), &sig, digest.data(), key.data(), secp256k1_nonce_function_rfc6979, ndata)) {
            throw Error("Signing failed");
        }

        if(low_r(sig)) {
            break;
        }
    }

    Bytes out(72);
    size_t len = out.size();
    secp256k1_ecdsa_signature_serialize_der(ctx(), out.data(), &len, &sig);
    out.resize(len);

    return out;
}

Bytes sign_compact(const Secret& key, const Bytes& digest) {
    check_digest(digest);
    secp256k1_ecdsa_signature sig;
    if(!secp256k1_ecdsa_sign(ctx(), &sig, digest.data(), key.data(), nullptr, nullptr)) {
        throw Error("Signing failed");
    }

    Bytes out(64);
    secp256k1_ecdsa_signature_serialize_compact(ctx(), out.data(), &sig);

    return out;
}

Bytes sign_recoverable(const Secret& key, const Bytes& digest, int& recid) {
    check_digest(digest);
    secp256k1_ecdsa_recoverable_signature sig;
    if(!secp256k1_ecdsa_sign_recoverable(ctx(), &sig, digest.data(), key.data(), nullptr, nullptr)) {
        throw Error("Signing failed");
    }

    Bytes out(64);
    secp256k1_ecdsa_recoverable_signature_serialize_compact(ctx(), out.data(), &recid, &sig);

    return out;
}

Bytes ed25519_public(const Secret& seed) {
    if(seed.size() != 32) {
        throw Error("Invalid ed25519 key");
    }

    Secret tmp = seed;
    uint8_t expanded[64];
    Bytes pub(32);
    crypto_ed25519_key_pair(expanded, pub.data(), tmp.data());
    wipe(expanded, sizeof(expanded));

    return pub;
}

Bytes ed25519_sign(const Secret& seed, const Bytes& message) {
    Secret tmp = seed;
    uint8_t expanded[64];
    uint8_t pub[32];
    crypto_ed25519_key_pair(expanded, pub, tmp.data());

    Bytes sig(64);
    crypto_ed25519_sign(sig.data(), expanded, message.data(), message.size());
    wipe(expanded, sizeof(expanded));

    return sig;
}

bool ed25519_on_curve(const Bytes& point) {
    return point.size() == 32 && vale_ed25519_on_curve(point.data()) == 1;
}

}
