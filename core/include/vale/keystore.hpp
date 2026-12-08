#pragma once

#include "vale/bytes.hpp"

namespace vale {

Bytes seal(std::string_view password, const Bytes& plain, const Bytes& salt, const Bytes& nonce);
Secret unseal(std::string_view password, const Bytes& blob);

}
