#include "vale/keystore.hpp"

#include <algorithm>
#include <cstdlib>
#include <memory>

extern "C" {
#include "monocypher.h"
}

namespace vale {

namespace {

constexpr uint8_t MAGIC[4] = {'C', 'F', 'R', '1'};
constexpr size_t SALT = 16;
constexpr size_t NONCE = 24;
constexpr size_t MAC = 16;
constexpr size_t HEADER = sizeof(MAGIC) + SALT + NONCE + MAC;

Secret derive_key(std::string_view password, const uint8_t* salt) {
    crypto_argon2_config config = {CRYPTO_ARGON2_ID, 65536, 3, 1};
    std::unique_ptr<uint8_t, decltype(&std::free)> work(static_cast<uint8_t*>(std::malloc(size_t(config.nb_blocks) * 1024)), &std::free);
    if(!work) {
        throw Error("Not enough memory to unlock");
    }

    crypto_argon2_inputs inputs = {reinterpret_cast<const uint8_t*>(password.data()), salt, static_cast<uint32_t>(password.size()), SALT};
    Secret key(Bytes(32));
    crypto_argon2(key.data(), 32, work.get(), config, inputs, crypto_argon2_no_extras);

    return key;
}

}

Bytes seal(std::string_view password, const Bytes& plain, const Bytes& salt, const Bytes& nonce) {
    if(salt.size() != SALT || nonce.size() != NONCE) {
        throw Error("Bad salt or nonce size");
    }

    Secret key = derive_key(password, salt.data());
    Bytes out(MAGIC, MAGIC + sizeof(MAGIC));
    append(out, salt);
    append(out, nonce);
    out.resize(HEADER + plain.size());

    crypto_aead_lock(out.data() + HEADER, out.data() + HEADER - MAC, key.data(), nonce.data(), MAGIC, sizeof(MAGIC), plain.data(), plain.size());

    return out;
}

Secret unseal(std::string_view password, const Bytes& blob) {
    if(blob.size() < HEADER || !std::equal(MAGIC, MAGIC + sizeof(MAGIC), blob.begin())) {
        throw Error("Vault file is damaged");
    }

    const uint8_t* salt = blob.data() + sizeof(MAGIC);
    const uint8_t* nonce = salt + SALT;
    const uint8_t* mac = nonce + NONCE;
    Secret key = derive_key(password, salt);
    Secret plain(Bytes(blob.size() - HEADER));

    int failed = crypto_aead_unlock(plain.data(), mac, key.data(), nonce, MAGIC, sizeof(MAGIC), blob.data() + HEADER, plain.size());
    if(failed) {
        throw Error("Wrong password");
    }

    return plain;
}

}
