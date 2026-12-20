#include "vale/tron.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/evm.hpp"
#include "vale/hash.hpp"
#include "vale/reader.hpp"

#include <algorithm>
#include <cstdint>
#include <vector>

namespace vale {

namespace {

constexpr uint64_t TRANSFER_CONTRACT = 1;
constexpr uint64_t TRIGGER_SMART_CONTRACT = 31;
constexpr std::string_view TRANSFER_SELECTOR = "a9059cbb";

Bytes parse_tron(std::string_view address) {
    auto raw = tron_parse(address);
    if(!raw) {
        throw Error("That address isn't valid for this network");
    }

    return *raw;
}

[[noreturn]] void mismatch() {
    throw Error("Transaction doesn't match what you asked to send");
}

struct Field {
    uint64_t number = 0;
    uint8_t wire = 0;
    uint64_t value = 0;
    Bytes bytes;
};

uint64_t proto_varint(Reader& reader) {
    uint64_t value = 0;
    for(int shift = 0; shift < 64; shift += 7) {
        uint8_t byte = reader.u8();
        value |= uint64_t(byte & 0x7f) << shift;
        if(!(byte & 0x80)) {
            return value;
        }
    }

    throw Error("Transaction isn't encoded correctly");
}

std::vector<Field> proto_fields(const Bytes& data) {
    Reader reader(data);
    std::vector<Field> out;
    while(reader.pos < data.size()) {
        uint64_t key = proto_varint(reader);
        Field field;
        field.number = key >> 3;
        field.wire = static_cast<uint8_t>(key & 7);
        if(field.number == 0) {
            throw Error("Transaction isn't encoded correctly");
        }

        switch(field.wire) {
        case 0:
            field.value = proto_varint(reader);
            break;
        case 1:
            reader.skip(8);
            break;
        case 2:
            field.bytes = reader.take(proto_varint(reader));
            break;
        case 5:
            reader.skip(4);
            break;
        default:
            throw Error("Transaction isn't encoded correctly");
        }

        out.push_back(std::move(field));
    }

    return out;
}

// The one field with this number, or null when it's absent. A repeat or a field of the
// wrong type could be read differently by the network, so neither is accepted.
const Field* proto_one(const std::vector<Field>& fields, uint64_t number, uint8_t wire) {
    const Field* found = nullptr;
    for(const auto& field : fields) {
        if(field.number != number) {
            continue;
        }

        if(found || field.wire != wire) {
            mismatch();
        }

        found = &field;
    }

    return found;
}

uint64_t proto_number(const std::vector<Field>& fields, uint64_t number) {
    const Field* field = proto_one(fields, number, 0);
    return field ? field->value : 0;
}

Bytes proto_bytes(const std::vector<Field>& fields, uint64_t number) {
    const Field* field = proto_one(fields, number, 2);
    return field ? field->bytes : Bytes();
}

uint64_t parse_u64(std::string_view text) {
    if(text.empty() || text.size() > 20 || !std::all_of(text.begin(), text.end(), [](char c) { return c >= '0' && c <= '9'; })) {
        throw Error("Invalid amount");
    }

    uint64_t value = 0;
    for(char c : text) {
        uint64_t digit = static_cast<uint64_t>(c - '0');
        if(value > (UINT64_MAX - digit) / 10) {
            throw Error("Invalid amount");
        }

        value = value * 10 + digit;
    }

    return value;
}

std::vector<std::string_view> split(std::string_view text, char sep) {
    std::vector<std::string_view> out;
    size_t start = 0;
    while(true) {
        size_t end = text.find(sep, start);
        out.push_back(text.substr(start, end - start));
        if(end == std::string_view::npos) {
            return out;
        }

        start = end + 1;
    }
}

// The single contract in the transaction, checked to be of the expected type and to come
// from this wallet. Returns the contract's own fields.
std::vector<Field> only_contract(const std::vector<Field>& raw, uint64_t type, std::string_view type_name, const Bytes& owner) {
    std::vector<const Field*> contracts;
    for(const auto& field : raw) {
        if(field.number == 11) {
            if(field.wire != 2) {
                mismatch();
            }

            contracts.push_back(&field);
        }
    }

    if(contracts.size() != 1 || !proto_bytes(raw, 10).empty()) {
        mismatch();
    }

    auto contract = proto_fields(contracts[0]->bytes);
    if(proto_number(contract, 1) != type) {
        mismatch();
    }

    auto parameter = proto_fields(proto_bytes(contract, 2));
    Bytes type_url = proto_bytes(parameter, 1);
    std::string expected_url = "type.googleapis.com/protocol." + std::string(type_name);
    if(std::string(type_url.begin(), type_url.end()) != expected_url) {
        mismatch();
    }

    auto value = proto_fields(proto_bytes(parameter, 2));
    if(proto_bytes(value, 1) != owner) {
        throw Error("Transaction doesn't come from this wallet");
    }

    return value;
}

void check_trx(const std::vector<Field>& raw, const Bytes& owner, const std::vector<std::string_view>& expect) {
    if(expect.size() != 3) {
        throw Error("Invalid send details");
    }

    Bytes to = from_hex(expect[1]);
    if(to.size() != 21) {
        throw Error("Invalid send details");
    }

    auto value = only_contract(raw, TRANSFER_CONTRACT, "TransferContract", owner);
    if(proto_bytes(value, 2) != to || proto_number(value, 3) != parse_u64(expect[2])) {
        mismatch();
    }
}

void check_trc20(const std::vector<Field>& raw, const Bytes& owner, const std::vector<std::string_view>& expect) {
    if(expect.size() != 4) {
        throw Error("Invalid send details");
    }

    Bytes token = from_hex(expect[1]);
    Bytes data = from_hex(std::string(TRANSFER_SELECTOR) + std::string(expect[2]));
    if(token.size() != 21 || data.size() != 68) {
        throw Error("Invalid send details");
    }

    auto value = only_contract(raw, TRIGGER_SMART_CONTRACT, "TriggerSmartContract", owner);
    if(proto_bytes(value, 2) != token || proto_bytes(value, 4) != data) {
        mismatch();
    }

    if(proto_number(value, 3) != 0 || proto_number(value, 5) != 0 || proto_number(value, 6) != 0) {
        mismatch();
    }

    if(proto_number(raw, 18) > parse_u64(expect[3])) {
        mismatch();
    }
}

}

std::string tron_hex_address(std::string_view address) {
    return to_hex(parse_tron(address));
}

std::string tron_trc20_parameter(std::string_view to, std::string_view amount) {
    Bytes raw = parse_tron(to);
    Bytes out(12, 0);
    out.insert(out.end(), raw.begin() + 1, raw.end());
    append(out, uint256(amount));

    return to_hex(out);
}

std::string tron_sign(const Signer& signer, std::string_view txid, std::string_view raw_data_hex, std::string_view expect) {
    Bytes raw = from_hex(raw_data_hex);
    Bytes hash = sha256(raw);
    if(to_hex(hash) != lower(txid)) {
        throw Error("Transaction id doesn't match its contents");
    }

    Bytes owner = parse_tron(address_for_pubkey(signer.chain, signer.public_key(0, 0)));
    auto fields = proto_fields(raw);
    auto parts = split(expect, ':');
    if(parts[0] == "trx") {
        check_trx(fields, owner, parts);
    } else if(parts[0] == "trc20") {
        check_trc20(fields, owner, parts);
    } else {
        throw Error("Invalid send details");
    }

    int recid = 0;
    Bytes sig = ecc::sign_recoverable(signer.secret(0, 0), hash, recid);
    sig.push_back(static_cast<uint8_t>(recid + 27));

    return to_hex(sig);
}

}
