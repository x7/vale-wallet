#include "vale/cosmos.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/encoding.hpp"
#include "vale/hash.hpp"

#include <algorithm>
#include <cctype>

namespace vale {

namespace {

void uvarint(Bytes& out, uint64_t value) {
    while(value >= 0x80) {
        out.push_back(static_cast<uint8_t>((value & 0x7f) | 0x80));
        value >>= 7;
    }

    out.push_back(static_cast<uint8_t>(value));
}

void field_bytes(Bytes& out, int field, const Bytes& data) {
    uvarint(out, field << 3 | 2);
    uvarint(out, data.size());
    append(out, data);
}

void field_string(Bytes& out, int field, std::string_view text) {
    if(text.empty()) {
        return;
    }

    field_bytes(out, field, Bytes(text.begin(), text.end()));
}

void field_u64(Bytes& out, int field, uint64_t value) {
    if(value == 0) {
        return;
    }

    uvarint(out, field << 3);
    uvarint(out, value);
}

Bytes coin(std::string_view denom, std::string_view amount) {
    Bytes out;
    field_string(out, 1, denom);
    field_string(out, 2, amount);

    return out;
}

Bytes any(std::string_view type_url, const Bytes& value) {
    Bytes out;
    field_string(out, 1, type_url);
    field_bytes(out, 2, value);

    return out;
}

bool is_amount(std::string_view text) {
    return !text.empty() && std::all_of(text.begin(), text.end(), [](unsigned char c) { return std::isdigit(c); });
}

Bytes tx_body(const std::string& from, const CosmosSend& send) {
    Bytes msg;
    field_string(msg, 1, from);
    field_string(msg, 2, send.to);
    field_bytes(msg, 3, coin(send.denom, send.amount));

    Bytes body;
    field_bytes(body, 1, any("/cosmos.bank.v1beta1.MsgSend", msg));
    field_string(body, 2, send.memo);

    return body;
}

Bytes auth_info(const Bytes& pubkey, const CosmosSend& send) {
    Bytes key;
    field_bytes(key, 1, pubkey);

    Bytes single;
    field_u64(single, 1, 1);
    Bytes mode;
    field_bytes(mode, 1, single);

    Bytes signer_info;
    field_bytes(signer_info, 1, any("/cosmos.crypto.secp256k1.PubKey", key));
    field_bytes(signer_info, 2, mode);
    field_u64(signer_info, 3, send.sequence);

    Bytes fee;
    field_bytes(fee, 1, coin(send.denom, send.fee));
    field_u64(fee, 2, send.gas);

    Bytes out;
    field_bytes(out, 1, signer_info);
    field_bytes(out, 2, fee);

    return out;
}

}

SignedTx cosmos_sign_send(const Signer& signer, const CosmosSend& send) {
    const Chain& chain = signer.chain;
    if(!cosmos_parse(chain.hrp, send.to)) {
        throw Error("That address isn't valid for this network");
    }

    if(!is_amount(send.amount) || !is_amount(send.fee)) {
        throw Error("Invalid amount");
    }

    Bytes pubkey = signer.public_key(0, 0);
    std::string from = address_for_pubkey(chain, pubkey);
    Bytes body = tx_body(from, send);
    Bytes auth = auth_info(pubkey, send);

    Bytes doc;
    field_bytes(doc, 1, body);
    field_bytes(doc, 2, auth);
    field_string(doc, 3, send.chain_id);
    field_u64(doc, 4, send.account_number);

    Bytes sig = ecc::sign_compact(signer.secret(0, 0), sha256(doc));

    Bytes raw;
    field_bytes(raw, 1, body);
    field_bytes(raw, 2, auth);
    field_bytes(raw, 3, sig);

    std::string hash = to_hex(sha256(raw));
    std::transform(hash.begin(), hash.end(), hash.begin(), [](unsigned char c) { return static_cast<char>(std::toupper(c)); });

    return SignedTx{base64_encode(raw), hash};
}

}
