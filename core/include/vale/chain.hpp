#pragma once

#include <cstdint>
#include <string_view>
#include <vector>

namespace vale {

enum class Family { Utxo, Evm, Solana, Tron, Cosmos };

struct Chain {
    std::string_view id;
    Family family;
    uint32_t coin_type;
    uint32_t purpose = 44;
    uint8_t p2pkh = 0;
    uint8_t p2sh = 0;
    uint8_t wif = 0;
    std::string_view hrp = {};
    std::string_view cash_prefix = {};
    bool segwit = false;
    bool forkid = false;
    uint32_t tx_version = 2;
    uint32_t sequence = 0xffffffff;
    uint64_t dust = 546;
    uint64_t evm_chain_id = 0;
    bool eip1559 = false;
};

const std::vector<Chain>& all_chains();
const Chain& find_chain(std::string_view id);

}
