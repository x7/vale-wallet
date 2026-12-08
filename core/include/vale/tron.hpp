#pragma once

#include "vale/keys.hpp"

namespace vale {

std::string tron_hex_address(std::string_view address);
std::string tron_trc20_parameter(std::string_view to, std::string_view amount);
std::string tron_sign(const Signer& signer, std::string_view txid, std::string_view raw_data_hex, std::string_view expect_hex);

}
