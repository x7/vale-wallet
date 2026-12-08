#pragma once

#include "vale/bytes.hpp"

#include <array>

namespace vale {

extern const std::array<std::string_view, 2048> BIP39_WORDS;

std::string mnemonic_from_entropy(const Bytes& entropy);
std::vector<std::string> split_words(std::string_view phrase);
std::string normalize_phrase(std::string_view phrase);
int word_index(std::string_view word);
bool mnemonic_valid(std::string_view phrase);
std::vector<std::string> words_with_prefix(std::string_view prefix, size_t limit);
Secret mnemonic_to_seed(std::string_view phrase, std::string_view passphrase);

}
