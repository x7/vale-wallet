#include "vale/chain.hpp"

#include "vale/bytes.hpp"

#include <string>

namespace vale {

namespace {

Chain utxo(std::string_view id, uint32_t coin, uint8_t p2pkh, uint8_t p2sh, uint8_t wif) {
    Chain c{.id = id, .family = Family::Utxo, .coin_type = coin};
    c.p2pkh = p2pkh;
    c.p2sh = p2sh;
    c.wif = wif;

    return c;
}

Chain segwit(Chain c, std::string_view hrp) {
    c.purpose = 84;
    c.hrp = hrp;
    c.segwit = true;
    c.sequence = 0xfffffffd;
    c.dust = 294;

    return c;
}

Chain evm(std::string_view id, uint64_t chain_id, bool eip1559) {
    Chain c{.id = id, .family = Family::Evm, .coin_type = 60};
    c.evm_chain_id = chain_id;
    c.eip1559 = eip1559;

    return c;
}

Chain cosmos(std::string_view id, std::string_view hrp) {
    Chain c{.id = id, .family = Family::Cosmos, .coin_type = 118};
    c.hrp = hrp;

    return c;
}

std::vector<Chain> build() {
    Chain doge = utxo("dogecoin", 3, 0x1e, 0x16, 0x9e);
    doge.tx_version = 1;
    doge.dust = 1000000;

    Chain bch = utxo("bitcoincash", 145, 0x00, 0x05, 0x80);
    bch.cash_prefix = "bitcoincash";
    bch.forkid = true;

    Chain dash = utxo("dash", 5, 0x4c, 0x10, 0xcc);
    dash.tx_version = 1;

    return {
        segwit(utxo("bitcoin", 0, 0x00, 0x05, 0x80), "bc"),
        segwit(utxo("litecoin", 2, 0x30, 0x32, 0xb0), "ltc"),
        doge,
        bch,
        dash,
        evm("ethereum", 1, true),
        evm("bsc", 56, false),
        evm("polygon", 137, true),
        evm("arbitrum", 42161, true),
        evm("optimism", 10, true),
        evm("base", 8453, true),
        evm("avalanche", 43114, true),
        Chain{.id = "solana", .family = Family::Solana, .coin_type = 501},
        Chain{.id = "tron", .family = Family::Tron, .coin_type = 195},
        cosmos("cosmos", "cosmos"),
        cosmos("osmosis", "osmo"),
    };
}

}

const std::vector<Chain>& all_chains() {
    static const std::vector<Chain> chains = build();
    return chains;
}

const Chain& find_chain(std::string_view id) {
    for(const auto& c : all_chains()) {
        if(c.id == id) {
            return c;
        }
    }

    throw Error("Unknown chain: " + std::string(id));
}

}
