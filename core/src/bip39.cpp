#include "vale/bip39.hpp"

#include "vale/hash.hpp"

#include <algorithm>
#include <sstream>

namespace vale {

namespace {

bool bit_at(const Bytes& data, size_t pos) {
    return (data[pos / 8] >> (7 - pos % 8)) & 1;
}

void put_word(Bytes& data, size_t slot, int idx) {
    for(size_t b = 0; b < 11; b++) {
        if((idx >> (10 - b)) & 1) {
            size_t pos = slot * 11 + b;
            data[pos / 8] |= 1 << (7 - pos % 8);
        }
    }
}

}

std::string mnemonic_from_entropy(const Bytes& entropy) {
    size_t len = entropy.size();
    if(len < 16 || len > 32 || len % 4 != 0) {
        throw Error("Entropy must be 16 to 32 bytes, in steps of 4");
    }

    Bytes data = entropy;
    append(data, sha256(entropy));

    size_t words = (len * 8 + len / 4) / 11;
    std::string out;
    for(size_t w = 0; w < words; w++) {
        int idx = 0;
        for(size_t b = 0; b < 11; b++) {
            idx = idx << 1 | bit_at(data, w * 11 + b);
        }

        if(w > 0) {
            out.push_back(' ');
        }

        out += BIP39_WORDS[idx];
    }

    wipe(data.data(), data.size());

    return out;
}

std::vector<std::string> split_words(std::string_view phrase) {
    std::vector<std::string> words;
    std::istringstream stream{std::string(phrase)};
    std::string word;
    while(stream >> word) {
        words.push_back(lower(word));
    }

    return words;
}

std::string normalize_phrase(std::string_view phrase) {
    std::string out;
    for(const auto& word : split_words(phrase)) {
        if(!out.empty()) {
            out.push_back(' ');
        }

        out += word;
    }

    return out;
}

int word_index(std::string_view word) {
    auto it = std::lower_bound(BIP39_WORDS.begin(), BIP39_WORDS.end(), word);
    if(it == BIP39_WORDS.end() || *it != word) {
        return -1;
    }

    return static_cast<int>(it - BIP39_WORDS.begin());
}

bool mnemonic_valid(std::string_view phrase) {
    auto words = split_words(phrase);
    size_t count = words.size();
    if(count < 12 || count > 24 || count % 3 != 0) {
        return false;
    }

    size_t total = count * 11;
    size_t check_bits = total / 33;
    size_t ent_bits = total - check_bits;
    Bytes data((total + 7) / 8, 0);
    for(size_t w = 0; w < count; w++) {
        int idx = word_index(words[w]);
        if(idx < 0) {
            return false;
        }

        put_word(data, w, idx);
    }

    Bytes entropy(data.begin(), data.begin() + ent_bits / 8);
    Bytes hash = sha256(entropy);
    bool ok = true;
    for(size_t i = 0; i < check_bits; i++) {
        ok = ok && bit_at(hash, i) == bit_at(data, ent_bits + i);
    }

    wipe(data.data(), data.size());
    wipe(entropy.data(), entropy.size());

    return ok;
}

std::vector<std::string> words_with_prefix(std::string_view prefix, size_t limit) {
    std::vector<std::string> out;
    if(prefix.empty()) {
        return out;
    }

    auto it = std::lower_bound(BIP39_WORDS.begin(), BIP39_WORDS.end(), prefix);
    for(; it != BIP39_WORDS.end() && out.size() < limit; ++it) {
        if(it->substr(0, prefix.size()) != prefix) {
            break;
        }

        out.emplace_back(*it);
    }

    return out;
}

Secret mnemonic_to_seed(std::string_view phrase, std::string_view passphrase) {
    std::string normalized = normalize_phrase(phrase);
    std::string salt = "mnemonic" + std::string(passphrase);
    Secret seed = pbkdf2_sha512(normalized, salt, 2048, 64);
    wipe(normalized.data(), normalized.size());
    wipe(salt.data(), salt.size());

    return seed;
}

}
