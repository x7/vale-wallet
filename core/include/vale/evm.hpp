#pragma once

#include "vale/keys.hpp"

namespace vale {

struct EvmTx {
    uint64_t nonce = 0;
    uint64_t gas_limit = 21000;
    std::string max_fee;
    std::string max_priority;
    std::string gas_price;
    std::string to;
    std::string value;
    std::string data;
};

struct SignedTx {
    std::string raw;
    std::string hash;
};

Bytes uint256(std::string_view text);
Bytes strip_zeros(Bytes value);
Bytes rlp_bytes(const Bytes& data);
Bytes rlp_list(const std::vector<Bytes>& items);

SignedTx evm_sign(const Signer& signer, const EvmTx& tx);
std::string erc20_transfer_data(std::string_view to, std::string_view amount);

}
