#pragma once

#include "vale/evm.hpp"

namespace vale {

struct SolTransfer {
    std::string blockhash;
    std::string to;
    uint64_t amount = 0;
    std::string mint;
    uint8_t decimals = 0;
};

struct AccountMeta {
    Bytes key;
    bool signer;
    bool writable;
};

struct Instruction {
    Bytes program;
    std::vector<AccountMeta> accounts;
    Bytes data;
};

Bytes compile_message(const Bytes& payer, const std::vector<Instruction>& instructions, const Bytes& blockhash);
Bytes find_program_address(const std::vector<Bytes>& seeds, const Bytes& program);
std::string sol_token_account(std::string_view owner, std::string_view mint);
SignedTx sol_sign_transfer(const Signer& signer, const SolTransfer& transfer);

}
