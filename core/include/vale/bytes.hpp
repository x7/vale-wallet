#pragma once

#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace vale {

using Bytes = std::vector<uint8_t>;

struct Error : std::runtime_error {
    using std::runtime_error::runtime_error;
};

void wipe(void* data, size_t len);

class Secret {
public:
    Secret() = default;
    explicit Secret(Bytes data) : buf(std::move(data)) {}
    Secret(const uint8_t* data, size_t len) : buf(data, data + len) {}
    Secret(const Secret& other) = default;
    Secret(Secret&& other) noexcept = default;
    Secret& operator=(const Secret& other) = default;
    Secret& operator=(Secret&& other) noexcept = default;
    ~Secret() { wipe(buf.data(), buf.size()); }

    const uint8_t* data() const { return buf.data(); }
    uint8_t* data() { return buf.data(); }
    size_t size() const { return buf.size(); }
    bool empty() const { return buf.empty(); }
    const Bytes& bytes() const { return buf; }

private:
    Bytes buf;
};

std::string to_hex(const uint8_t* data, size_t len);
std::string to_hex(const Bytes& data);
Bytes from_hex(std::string_view hex);
bool is_hex(std::string_view text);

Bytes reversed(Bytes data);
void append(Bytes& out, const Bytes& more);
void append(Bytes& out, const uint8_t* data, size_t len);
void append_u16le(Bytes& out, uint16_t value);
void append_u32le(Bytes& out, uint32_t value);
void append_u64le(Bytes& out, uint64_t value);
void append_u32be(Bytes& out, uint32_t value);
void append_varint(Bytes& out, uint64_t value);

std::string_view trim(std::string_view text);
std::string lower(std::string_view text);

}
