#include "vale/bytes.hpp"

#include <algorithm>
#include <cctype>

extern "C" {
#include "monocypher.h"
}

namespace vale {

namespace {

int hex_value(char c) {
    if(c >= '0' && c <= '9') {
        return c - '0';
    }

    if(c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }

    if(c >= 'A' && c <= 'F') {
        return c - 'A' + 10;
    }

    return -1;
}

}

void wipe(void* data, size_t len) {
    if(len == 0) {
        return;
    }

    crypto_wipe(data, len);
}

std::string to_hex(const uint8_t* data, size_t len) {
    static const char digits[] = "0123456789abcdef";
    std::string out;
    out.reserve(len * 2);
    for(size_t i = 0; i < len; i++) {
        out.push_back(digits[data[i] >> 4]);
        out.push_back(digits[data[i] & 15]);
    }

    return out;
}

std::string to_hex(const Bytes& data) {
    return to_hex(data.data(), data.size());
}

bool is_hex(std::string_view text) {
    if(text.size() % 2 != 0) {
        return false;
    }

    return std::all_of(text.begin(), text.end(), [](char c) { return hex_value(c) >= 0; });
}

Bytes from_hex(std::string_view hex) {
    if(hex.size() >= 2 && hex[0] == '0' && (hex[1] == 'x' || hex[1] == 'X')) {
        hex.remove_prefix(2);
    }

    if(!is_hex(hex)) {
        throw Error("Invalid hex string");
    }

    Bytes out(hex.size() / 2);
    for(size_t i = 0; i < out.size(); i++) {
        out[i] = static_cast<uint8_t>(hex_value(hex[i * 2]) << 4 | hex_value(hex[i * 2 + 1]));
    }

    return out;
}

Bytes reversed(Bytes data) {
    std::reverse(data.begin(), data.end());
    return data;
}

void append(Bytes& out, const Bytes& more) {
    out.insert(out.end(), more.begin(), more.end());
}

void append(Bytes& out, const uint8_t* data, size_t len) {
    out.insert(out.end(), data, data + len);
}

void append_u16le(Bytes& out, uint16_t value) {
    out.push_back(value & 0xff);
    out.push_back(value >> 8);
}

void append_u32le(Bytes& out, uint32_t value) {
    for(int i = 0; i < 4; i++) {
        out.push_back((value >> (i * 8)) & 0xff);
    }
}

void append_u64le(Bytes& out, uint64_t value) {
    for(int i = 0; i < 8; i++) {
        out.push_back((value >> (i * 8)) & 0xff);
    }
}

void append_u32be(Bytes& out, uint32_t value) {
    for(int i = 3; i >= 0; i--) {
        out.push_back((value >> (i * 8)) & 0xff);
    }
}

void append_varint(Bytes& out, uint64_t value) {
    if(value < 0xfd) {
        out.push_back(static_cast<uint8_t>(value));
        return;
    }

    if(value <= 0xffff) {
        out.push_back(0xfd);
        append_u16le(out, static_cast<uint16_t>(value));

        return;
    }

    if(value <= 0xffffffff) {
        out.push_back(0xfe);
        append_u32le(out, static_cast<uint32_t>(value));

        return;
    }

    out.push_back(0xff);
    append_u64le(out, value);
}

std::string_view trim(std::string_view text) {
    while(!text.empty() && std::isspace(static_cast<unsigned char>(text.front()))) {
        text.remove_prefix(1);
    }

    while(!text.empty() && std::isspace(static_cast<unsigned char>(text.back()))) {
        text.remove_suffix(1);
    }

    return text;
}

std::string lower(std::string_view text) {
    std::string out(text);
    std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

    return out;
}

}
