#include "vale/encoding.hpp"

#include "vale/hash.hpp"

#include <algorithm>
#include <cctype>
#include <cstring>

namespace vale {

namespace {

constexpr const char* BASE58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
constexpr const char* BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
constexpr uint32_t BECH32M_CONST = 0x2bc830a3;
constexpr uint32_t BECH32_GEN[5] = {0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3};
constexpr uint64_t CASH_GEN[5] = {0x98f2bc8e61, 0x79b76d99e2, 0xf33e5fb3c4, 0xae2eabe2a8, 0x1e4f43e470};

void mul_add(Bytes& digits, uint32_t carry, uint32_t mul, uint32_t base) {
    for(auto& digit : digits) {
        carry += digit * mul;
        digit = carry % base;
        carry /= base;
    }

    while(carry > 0) {
        digits.push_back(carry % base);
        carry /= base;
    }
}

int charset_index(const char* charset, char c) {
    const char* hit = std::strchr(charset, c);
    if(hit == nullptr || c == 0) {
        return -1;
    }

    return static_cast<int>(hit - charset);
}

uint32_t bech32_step(uint32_t chk, uint8_t value) {
    uint32_t top = chk >> 25;
    chk = (chk & 0x1ffffff) << 5 ^ value;
    for(int i = 0; i < 5; i++) {
        if((top >> i) & 1) {
            chk ^= BECH32_GEN[i];
        }
    }

    return chk;
}

uint32_t bech32_polymod(const Bytes& values) {
    uint32_t chk = 1;
    for(uint8_t v : values) {
        chk = bech32_step(chk, v);
    }

    return chk;
}

Bytes hrp_expand(std::string_view hrp) {
    Bytes out;
    for(char c : hrp) {
        out.push_back(static_cast<uint8_t>(c) >> 5);
    }

    out.push_back(0);
    for(char c : hrp) {
        out.push_back(static_cast<uint8_t>(c) & 31);
    }

    return out;
}

uint64_t cash_step(uint64_t chk, uint8_t value) {
    uint8_t top = chk >> 35;
    chk = ((chk & 0x07ffffffff) << 5) ^ value;
    for(int i = 0; i < 5; i++) {
        if((top >> i) & 1) {
            chk ^= CASH_GEN[i];
        }
    }

    return chk;
}

uint64_t cash_polymod(const Bytes& values) {
    uint64_t chk = 1;
    for(uint8_t v : values) {
        chk = cash_step(chk, v);
    }

    return chk ^ 1;
}

Bytes cash_prefix_values(std::string_view prefix) {
    Bytes out;
    for(char c : prefix) {
        out.push_back(static_cast<uint8_t>(c) & 31);
    }

    out.push_back(0);

    return out;
}

bool mixed_case(std::string_view text) {
    bool has_lower = std::any_of(text.begin(), text.end(), [](unsigned char c) { return std::islower(c); });
    bool has_upper = std::any_of(text.begin(), text.end(), [](unsigned char c) { return std::isupper(c); });

    return has_lower && has_upper;
}

std::optional<Bytes> decode_charset(std::string_view text) {
    Bytes out;
    for(char c : text) {
        int idx = charset_index(BECH32, c);
        if(idx < 0) {
            return std::nullopt;
        }

        out.push_back(static_cast<uint8_t>(idx));
    }

    return out;
}

}

std::string base58_encode(const Bytes& data) {
    size_t zeros = 0;
    while(zeros < data.size() && data[zeros] == 0) {
        zeros++;
    }

    Bytes digits;
    for(size_t i = zeros; i < data.size(); i++) {
        mul_add(digits, data[i], 256, 58);
    }

    std::string out(zeros, '1');
    for(auto it = digits.rbegin(); it != digits.rend(); ++it) {
        out.push_back(BASE58[*it]);
    }

    return out;
}

std::optional<Bytes> base58_decode(std::string_view text) {
    size_t zeros = 0;
    while(zeros < text.size() && text[zeros] == '1') {
        zeros++;
    }

    Bytes bytes;
    for(size_t i = zeros; i < text.size(); i++) {
        int idx = charset_index(BASE58, text[i]);
        if(idx < 0) {
            return std::nullopt;
        }

        mul_add(bytes, static_cast<uint32_t>(idx), 58, 256);
    }

    Bytes out(zeros, 0);
    out.insert(out.end(), bytes.rbegin(), bytes.rend());

    return out;
}

std::string base58check_encode(const Bytes& payload) {
    Bytes data = payload;
    Bytes check = sha256d(payload);
    data.insert(data.end(), check.begin(), check.begin() + 4);

    return base58_encode(data);
}

std::optional<Bytes> base58check_decode(std::string_view text) {
    auto raw = base58_decode(text);
    if(!raw || raw->size() < 5) {
        return std::nullopt;
    }

    Bytes payload(raw->begin(), raw->end() - 4);
    Bytes check = sha256d(payload);
    if(!std::equal(check.begin(), check.begin() + 4, raw->end() - 4)) {
        return std::nullopt;
    }

    return payload;
}

Bytes convert_bits(const Bytes& data, int from, int to, bool pad) {
    uint32_t acc = 0;
    int bits = 0;
    uint32_t maxv = (1u << to) - 1;
    Bytes out;
    for(uint8_t value : data) {
        acc = (acc << from) | value;
        bits += from;
        while(bits >= to) {
            bits -= to;
            out.push_back((acc >> bits) & maxv);
        }
    }

    if(pad && bits > 0) {
        out.push_back((acc << (to - bits)) & maxv);
    }

    if(!pad && (bits >= from || ((acc << (to - bits)) & maxv) != 0)) {
        throw Error("Invalid padding in bit conversion");
    }

    return out;
}

std::string bech32_encode(std::string_view hrp, const Bytes& values, Bech32Variant variant) {
    Bytes check_input = hrp_expand(hrp);
    append(check_input, values);
    check_input.resize(check_input.size() + 6, 0);

    uint32_t target = variant == Bech32Variant::Bech32 ? 1 : BECH32M_CONST;
    uint32_t mod = bech32_polymod(check_input) ^ target;

    std::string out(hrp);
    out.push_back('1');
    for(uint8_t v : values) {
        out.push_back(BECH32[v]);
    }

    for(int i = 0; i < 6; i++) {
        out.push_back(BECH32[(mod >> (5 * (5 - i))) & 31]);
    }

    return out;
}

std::optional<Bech32Data> bech32_decode(std::string_view text) {
    if(mixed_case(text) || text.size() > 120) {
        return std::nullopt;
    }

    std::string str = lower(text);
    size_t sep = str.rfind('1');
    if(sep == std::string::npos || sep == 0 || sep + 7 > str.size()) {
        return std::nullopt;
    }

    auto values = decode_charset(std::string_view(str).substr(sep + 1));
    if(!values) {
        return std::nullopt;
    }

    std::string hrp = str.substr(0, sep);
    Bytes check_input = hrp_expand(hrp);
    append(check_input, *values);

    uint32_t mod = bech32_polymod(check_input);
    if(mod != 1 && mod != BECH32M_CONST) {
        return std::nullopt;
    }

    values->resize(values->size() - 6);
    Bech32Variant variant = mod == 1 ? Bech32Variant::Bech32 : Bech32Variant::Bech32m;

    return Bech32Data{hrp, *values, variant};
}

std::string segwit_encode(std::string_view hrp, int version, const Bytes& program) {
    Bytes values = {static_cast<uint8_t>(version)};
    append(values, convert_bits(program, 8, 5, true));
    auto variant = version == 0 ? Bech32Variant::Bech32 : Bech32Variant::Bech32m;

    return bech32_encode(hrp, values, variant);
}

std::optional<std::pair<int, Bytes>> segwit_decode(std::string_view hrp, std::string_view address) {
    auto decoded = bech32_decode(address);
    if(!decoded || decoded->hrp != hrp || decoded->data.empty()) {
        return std::nullopt;
    }

    int version = decoded->data[0];
    if(version > 16) {
        return std::nullopt;
    }

    Bytes words = decoded->data;
    words.erase(words.begin());
    Bytes program;
    try {
        program = convert_bits(words, 5, 8, false);
    } catch(const Error&) {
        return std::nullopt;
    }

    if(program.size() < 2 || program.size() > 40) {
        return std::nullopt;
    }

    if(version == 0 && program.size() != 20 && program.size() != 32) {
        return std::nullopt;
    }

    auto expected = version == 0 ? Bech32Variant::Bech32 : Bech32Variant::Bech32m;
    if(decoded->variant != expected) {
        return std::nullopt;
    }

    return std::make_pair(version, program);
}

std::string cashaddr_encode(std::string_view prefix, uint8_t type, const Bytes& hash) {
    uint8_t size_code = hash.size() == 32 ? 3 : 0;
    Bytes payload = {static_cast<uint8_t>(type << 3 | size_code)};
    append(payload, hash);

    Bytes values = convert_bits(payload, 8, 5, true);
    Bytes check_input = cash_prefix_values(prefix);
    append(check_input, values);
    check_input.resize(check_input.size() + 8, 0);

    uint64_t mod = cash_polymod(check_input);
    std::string out(prefix);
    out.push_back(':');
    for(uint8_t v : values) {
        out.push_back(BECH32[v]);
    }

    for(int i = 0; i < 8; i++) {
        out.push_back(BECH32[(mod >> (5 * (7 - i))) & 31]);
    }

    return out;
}

std::optional<std::pair<uint8_t, Bytes>> cashaddr_decode(std::string_view prefix, std::string_view address) {
    if(mixed_case(address)) {
        return std::nullopt;
    }

    std::string str = lower(address);
    size_t colon = str.find(':');
    if(colon != std::string::npos && str.substr(0, colon) != prefix) {
        return std::nullopt;
    }

    std::string body = colon == std::string::npos ? str : str.substr(colon + 1);
    auto values = decode_charset(body);
    if(!values || values->size() < 9) {
        return std::nullopt;
    }

    Bytes check_input = cash_prefix_values(prefix);
    append(check_input, *values);
    if(cash_polymod(check_input) != 0) {
        return std::nullopt;
    }

    values->resize(values->size() - 8);
    Bytes payload;
    try {
        payload = convert_bits(*values, 5, 8, false);
    } catch(const Error&) {
        return std::nullopt;
    }

    if(payload.size() != 21 && payload.size() != 33) {
        return std::nullopt;
    }

    uint8_t type = payload[0] >> 3;

    return std::make_pair(type, Bytes(payload.begin() + 1, payload.end()));
}

std::string base64_encode(const Bytes& data) {
    static const char* table = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    size_t i = 0;
    for(; i + 2 < data.size(); i += 3) {
        uint32_t n = data[i] << 16 | data[i + 1] << 8 | data[i + 2];
        out.push_back(table[n >> 18]);
        out.push_back(table[(n >> 12) & 63]);
        out.push_back(table[(n >> 6) & 63]);
        out.push_back(table[n & 63]);
    }

    size_t rest = data.size() - i;
    if(rest == 0) {
        return out;
    }

    uint32_t n = data[i] << 16 | (rest == 2 ? data[i + 1] << 8 : 0);
    out.push_back(table[n >> 18]);
    out.push_back(table[(n >> 12) & 63]);
    out.push_back(rest == 2 ? table[(n >> 6) & 63] : '=');
    out.push_back('=');

    return out;
}

}
