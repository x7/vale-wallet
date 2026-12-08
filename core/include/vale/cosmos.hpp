#pragma once

#include "vale/evm.hpp"

namespace vale {

struct CosmosSend {
    std::string chain_id;
    uint64_t account_number = 0;
    uint64_t sequence = 0;
    std::string to;
    std::string amount;
    std::string denom;
    std::string fee;
    uint64_t gas = 0;
    std::string memo;
};

SignedTx cosmos_sign_send(const Signer& signer, const CosmosSend& send);

}
