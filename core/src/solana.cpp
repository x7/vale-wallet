#include "vale/solana.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/encoding.hpp"
#include "vale/hash.hpp"

#include <algorithm>

namespace vale {

namespace {

const Bytes& system_program() {
    static const Bytes key(32, 0);
    return key;
}

const Bytes& token_program() {
    static const Bytes key = *base58_decode("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
    return key;
}

const Bytes& ata_program() {
    static const Bytes key = *base58_decode("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
    return key;
}

void append_compact(Bytes& out, size_t value) {
    while(value >= 0x80) {
        out.push_back(static_cast<uint8_t>((value & 0x7f) | 0x80));
        value >>= 7;
    }

    out.push_back(static_cast<uint8_t>(value));
}

void merge_meta(std::vector<AccountMeta>& metas, const AccountMeta& meta) {
    auto it = std::find_if(metas.begin(), metas.end(), [&](const AccountMeta& m) { return m.key == meta.key; });
    if(it == metas.end()) {
        metas.push_back(meta);
        return;
    }

    it->signer = it->signer || meta.signer;
    it->writable = it->writable || meta.writable;
}

int rank(const AccountMeta& meta) {
    if(meta.signer) {
        return meta.writable ? 0 : 1;
    }

    return meta.writable ? 2 : 3;
}

uint8_t key_index(const std::vector<AccountMeta>& keys, const Bytes& key) {
    auto it = std::find_if(keys.begin(), keys.end(), [&](const AccountMeta& m) { return m.key == key; });
    return static_cast<uint8_t>(it - keys.begin());
}

void append_instruction(Bytes& out, const std::vector<AccountMeta>& keys, const Instruction& ix) {
    out.push_back(key_index(keys, ix.program));
    append_compact(out, ix.accounts.size());
    for(const auto& meta : ix.accounts) {
        out.push_back(key_index(keys, meta.key));
    }

    append_compact(out, ix.data.size());
    append(out, ix.data);
}

Bytes parse_key(std::string_view text, const char* what) {
    auto key = solana_parse(text);
    if(!key) {
        throw Error(std::string("Invalid ") + what);
    }

    return *key;
}

std::vector<Instruction> token_instructions(const Bytes& owner, const Bytes& to, const SolTransfer& t) {
    Bytes mint = parse_key(t.mint, "token mint");
    Bytes source = find_program_address({owner, token_program(), mint}, ata_program());
    Bytes dest = find_program_address({to, token_program(), mint}, ata_program());

    Instruction create{ata_program(),
                       {{owner, true, true}, {dest, false, true}, {to, false, false}, {mint, false, false},
                        {system_program(), false, false}, {token_program(), false, false}},
                       {1}};

    Bytes data = {12};
    append_u64le(data, t.amount);
    data.push_back(t.decimals);
    Instruction transfer{token_program(), {{source, false, true}, {mint, false, false}, {dest, false, true}, {owner, true, false}}, data};

    return {create, transfer};
}

}

Bytes compile_message(const Bytes& payer, const std::vector<Instruction>& instructions, const Bytes& blockhash) {
    std::vector<AccountMeta> keys = {{payer, true, true}};
    for(const auto& ix : instructions) {
        for(const auto& meta : ix.accounts) {
            merge_meta(keys, meta);
        }

        merge_meta(keys, {ix.program, false, false});
    }

    std::stable_sort(keys.begin(), keys.end(), [](const AccountMeta& a, const AccountMeta& b) { return rank(a) < rank(b); });

    uint8_t signers = 0, readonly_signed = 0, readonly_unsigned = 0;
    for(const auto& meta : keys) {
        signers += meta.signer;
        readonly_signed += meta.signer && !meta.writable;
        readonly_unsigned += !meta.signer && !meta.writable;
    }

    Bytes msg = {signers, readonly_signed, readonly_unsigned};
    append_compact(msg, keys.size());
    for(const auto& meta : keys) {
        append(msg, meta.key);
    }

    append(msg, blockhash);
    append_compact(msg, instructions.size());
    for(const auto& ix : instructions) {
        append_instruction(msg, keys, ix);
    }

    return msg;
}

Bytes find_program_address(const std::vector<Bytes>& seeds, const Bytes& program) {
    static const std::string marker = "ProgramDerivedAddress";
    for(int bump = 255; bump >= 0; bump--) {
        Bytes buf;
        for(const auto& seed : seeds) {
            append(buf, seed);
        }

        buf.push_back(static_cast<uint8_t>(bump));
        append(buf, program);
        buf.insert(buf.end(), marker.begin(), marker.end());

        Bytes hash = sha256(buf);
        if(!ecc::ed25519_on_curve(hash)) {
            return hash;
        }
    }

    throw Error("No program address found");
}

std::string sol_token_account(std::string_view owner, std::string_view mint) {
    Bytes owner_key = parse_key(owner, "owner address");
    Bytes mint_key = parse_key(mint, "token mint");

    return base58_encode(find_program_address({owner_key, token_program(), mint_key}, ata_program()));
}

SignedTx sol_sign_transfer(const Signer& signer, const SolTransfer& transfer) {
    Bytes owner = signer.public_key(0, 0);
    Bytes to = parse_key(transfer.to, "recipient address");
    Bytes blockhash = parse_key(transfer.blockhash, "blockhash");
    if(to == owner) {
        throw Error("That's your own address");
    }

    std::vector<Instruction> instructions;
    if(!transfer.mint.empty()) {
        instructions = token_instructions(owner, to, transfer);
    }

    if(transfer.mint.empty()) {
        Bytes data;
        append_u32le(data, 2);
        append_u64le(data, transfer.amount);
        instructions.push_back(Instruction{system_program(), {{owner, true, true}, {to, false, true}}, data});
    }

    Bytes message = compile_message(owner, instructions, blockhash);
    Bytes sig = ecc::ed25519_sign(signer.secret(0, 0), message);

    Bytes tx;
    append_compact(tx, 1);
    append(tx, sig);
    append(tx, message);

    return SignedTx{base64_encode(tx), base58_encode(sig)};
}

}
