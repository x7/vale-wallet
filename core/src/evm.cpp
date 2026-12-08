#include "vale/evm.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/hash.hpp"

#include <cctype>

namespace vale {

namespace {

Bytes rlp_prefix(uint8_t offset, size_t len) {
    if(len < 56) {
        return {static_cast<uint8_t>(offset + len)};
    }

    Bytes len_bytes;
    for(size_t tmp = len; tmp > 0; tmp >>= 8) {
        len_bytes.insert(len_bytes.begin(), static_cast<uint8_t>(tmp & 0xff));
    }

    Bytes out = {static_cast<uint8_t>(offset + 55 + len_bytes.size())};
    append(out, len_bytes);

    return out;
}

Bytes rlp_uint(std::string_view text) {
    return rlp_bytes(strip_zeros(uint256(text)));
}

Bytes rlp_u64(uint64_t value) {
    Bytes out;
    for(; value > 0; value >>= 8) {
        out.insert(out.begin(), static_cast<uint8_t>(value & 0xff));
    }

    return rlp_bytes(out);
}

void mul10_add(Bytes& num, int digit) {
    int carry = digit;
    for(int i = 31; i >= 0; i--) {
        int v = num[i] * 10 + carry;
        num[i] = v & 0xff;
        carry = v >> 8;
    }

    if(carry != 0) {
        throw Error("Number is too large");
    }
}

Bytes pad32(const Bytes& data) {
    Bytes out(32 - data.size(), 0);
    append(out, data);

    return out;
}

std::vector<Bytes> base_fields(const Chain& chain, const EvmTx& tx, const Bytes& to) {
    Bytes data = tx.data.empty() ? Bytes() : from_hex(tx.data);
    if(chain.eip1559) {
        return {rlp_u64(chain.evm_chain_id), rlp_u64(tx.nonce), rlp_uint(tx.max_priority), rlp_uint(tx.max_fee),
                rlp_u64(tx.gas_limit), rlp_bytes(to), rlp_uint(tx.value), rlp_bytes(data), rlp_list({})};
    }

    return {rlp_u64(tx.nonce), rlp_uint(tx.gas_price), rlp_u64(tx.gas_limit), rlp_bytes(to), rlp_uint(tx.value), rlp_bytes(data)};
}

}

Bytes uint256(std::string_view text) {
    text = trim(text);
    if(text.empty()) {
        return Bytes(32, 0);
    }

    if(text.substr(0, 2) == "0x") {
        std::string hex(text.substr(2));
        if(hex.size() % 2 != 0) {
            hex.insert(0, "0");
        }

        Bytes raw = strip_zeros(from_hex(hex));
        if(raw.size() > 32) {
            throw Error("Number is too large");
        }

        return pad32(raw);
    }

    Bytes num(32, 0);
    for(char c : text) {
        if(!std::isdigit(static_cast<unsigned char>(c))) {
            throw Error("Invalid number");
        }

        mul10_add(num, c - '0');
    }

    return num;
}

Bytes strip_zeros(Bytes value) {
    size_t start = 0;
    while(start < value.size() && value[start] == 0) {
        start++;
    }

    return Bytes(value.begin() + start, value.end());
}

Bytes rlp_bytes(const Bytes& data) {
    if(data.size() == 1 && data[0] < 0x80) {
        return Bytes{data[0]};
    }

    Bytes out = rlp_prefix(0x80, data.size());
    append(out, data);

    return out;
}

Bytes rlp_list(const std::vector<Bytes>& items) {
    Bytes payload;
    for(const auto& item : items) {
        append(payload, item);
    }

    Bytes out = rlp_prefix(0xc0, payload.size());
    append(out, payload);

    return out;
}

SignedTx evm_sign(const Signer& signer, const EvmTx& tx) {
    const Chain& chain = signer.chain;
    auto to = evm_parse(tx.to);
    if(!to) {
        throw Error("That address isn't valid for this network");
    }

    std::vector<Bytes> fields = base_fields(chain, tx, *to);
    Bytes unsigned_payload;
    if(chain.eip1559) {
        unsigned_payload.push_back(0x02);
        append(unsigned_payload, rlp_list(fields));
    }

    if(!chain.eip1559) {
        std::vector<Bytes> legacy = fields;
        legacy.push_back(rlp_u64(chain.evm_chain_id));
        legacy.push_back(rlp_bytes({}));
        legacy.push_back(rlp_bytes({}));
        unsigned_payload = rlp_list(legacy);
    }

    Secret key = signer.secret(0, 0);
    int recid = 0;
    Bytes sig = ecc::sign_recoverable(key, keccak256(unsigned_payload), recid);
    uint64_t v = chain.eip1559 ? recid : recid + chain.evm_chain_id * 2 + 35;
    fields.push_back(rlp_u64(v));
    fields.push_back(rlp_bytes(strip_zeros(Bytes(sig.begin(), sig.begin() + 32))));
    fields.push_back(rlp_bytes(strip_zeros(Bytes(sig.begin() + 32, sig.end()))));

    Bytes raw;
    if(chain.eip1559) {
        raw.push_back(0x02);
    }

    append(raw, rlp_list(fields));

    return SignedTx{"0x" + to_hex(raw), "0x" + to_hex(keccak256(raw))};
}

std::string erc20_transfer_data(std::string_view to, std::string_view amount) {
    auto address = evm_parse(to);
    if(!address) {
        throw Error("That address isn't valid for this network");
    }

    Bytes data = {0xa9, 0x05, 0x9c, 0xbb};
    append(data, pad32(*address));
    append(data, uint256(amount));

    return "0x" + to_hex(data);
}

}
