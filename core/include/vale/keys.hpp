#pragma once

#include "vale/bytes.hpp"
#include "vale/chain.hpp"

namespace vale {

struct SeedSpec {
    std::string phrase;
    std::string passphrase;
    std::string key;
};

Secret parse_private_key(const Chain& chain, std::string_view text);

class Signer {
public:
    Signer(const Chain& chain, const SeedSpec& spec);

    bool imported() const { return !raw.empty(); }
    Secret secret(uint32_t change, uint32_t index) const;
    Bytes public_key(uint32_t change, uint32_t index) const;
    std::string path(uint32_t change, uint32_t index) const;

    const Chain& chain;

private:
    Secret seed;
    Secret raw;
};

}
