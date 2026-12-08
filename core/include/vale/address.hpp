#pragma once

#include "vale/bytes.hpp"
#include "vale/chain.hpp"

#include <optional>

namespace vale {

Bytes p2pkh_script(const Bytes& hash);
Bytes p2sh_script(const Bytes& hash);
Bytes witness_script(int version, const Bytes& program);

Bytes script_for_pubkey(const Chain& chain, const Bytes& pubkey);
std::string address_for_pubkey(const Chain& chain, const Bytes& pubkey);
std::optional<Bytes> script_for_address(const Chain& chain, std::string_view address);
bool address_valid(const Chain& chain, std::string_view address);
Bytes electrum_scripthash(const Bytes& script);

std::string evm_checksum(const Bytes& address);
std::optional<Bytes> evm_parse(std::string_view address);
std::optional<Bytes> tron_parse(std::string_view address);
std::optional<Bytes> solana_parse(std::string_view address);
std::optional<Bytes> cosmos_parse(std::string_view hrp, std::string_view address);

}
