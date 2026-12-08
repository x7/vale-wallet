#include "vale/tron.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/evm.hpp"
#include "vale/hash.hpp"

#include <algorithm>

namespace vale {

namespace {

bool contains(const Bytes& haystack, const Bytes& needle) {
    return std::search(haystack.begin(), haystack.end(), needle.begin(), needle.end()) != haystack.end();
}

Bytes parse_tron(std::string_view address) {
    auto raw = tron_parse(address);
    if(!raw) {
        throw Error("That address isn't valid for this network");
    }

    return *raw;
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

std::string tron_sign(const Signer& signer, std::string_view txid, std::string_view raw_data_hex, std::string_view expect_hex) {
    Bytes raw = from_hex(raw_data_hex);
    Bytes hash = sha256(raw);
    if(to_hex(hash) != lower(txid)) {
        throw Error("Transaction id doesn't match its contents");
    }

    Bytes owner = parse_tron(address_for_pubkey(signer.chain, signer.public_key(0, 0)));
    if(!contains(raw, owner)) {
        throw Error("Transaction doesn't come from this wallet");
    }

    if(!contains(raw, from_hex(expect_hex))) {
        throw Error("Transaction doesn't match what you asked to send");
    }

    int recid = 0;
    Bytes sig = ecc::sign_recoverable(signer.secret(0, 0), hash, recid);
    sig.push_back(static_cast<uint8_t>(recid + 27));

    return to_hex(sig);
}

}
