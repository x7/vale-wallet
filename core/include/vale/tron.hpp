#pragma once

#include "vale/keys.hpp"

namespace vale {

std::string tron_hex_address(std::string_view address);
std::string tron_trc20_parameter(std::string_view to, std::string_view amount);
// Signs a transaction that a Tron node built, after checking that it is exactly the send
// that was asked for. expect is "trx:<recipient hex>:<amount in sun>" for a TRX send, or
// "trc20:<token contract hex>:<transfer parameter hex>:<max fee limit in sun>" for a token.
std::string tron_sign(const Signer& signer, std::string_view txid, std::string_view raw_data_hex, std::string_view expect);

}
