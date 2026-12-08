#pragma once

#include "vale/bytes.hpp"
#include "vale/keys.hpp"

namespace vale {

struct Utxo {
    std::string txid;
    uint32_t vout;
    uint64_t value;
    uint32_t change;
    uint32_t index;
};

struct UtxoRequest {
    std::vector<Utxo> utxos;
    std::string to;
    uint64_t amount = 0;
    double fee_rate = 1.0;
    uint32_t change_index = 0;
    bool send_all = false;
};

struct UtxoPlan {
    std::string raw;
    std::string txid;
    uint64_t fee = 0;
    uint64_t sent = 0;
    uint64_t change = 0;
    size_t vsize = 0;
    std::vector<Utxo> used;
};

struct TxInput {
    std::string txid;
    uint32_t vout;
};

struct TxOutput {
    uint64_t value;
    Bytes script;
};

struct ParsedTx {
    std::string txid;
    std::vector<TxInput> inputs;
    std::vector<TxOutput> outputs;
};

UtxoPlan plan_utxo(const Signer& signer, const UtxoRequest& request, bool sign);
ParsedTx parse_tx(const Bytes& raw);

}
