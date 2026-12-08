#pragma once

#include "vale/bytes.hpp"

namespace vale {

struct Reader {
    explicit Reader(const Bytes& data) : data(data) {}

    void need(size_t len) const {
        if(pos + len > data.size()) {
            throw Error("Unexpected end of data");
        }
    }

    uint8_t u8() {
        need(1);
        return data[pos++];
    }

    uint32_t u32() {
        need(4);
        uint32_t value = 0;
        for(int i = 0; i < 4; i++) {
            value |= uint32_t(data[pos + i]) << (8 * i);
        }

        pos += 4;

        return value;
    }

    uint64_t u64() {
        uint64_t low = u32();
        uint64_t high = u32();

        return high << 32 | low;
    }

    uint64_t varint() {
        uint8_t first = u8();
        if(first < 0xfd) {
            return first;
        }

        if(first == 0xfd) {
            need(2);
            uint64_t value = data[pos] | data[pos + 1] << 8;
            pos += 2;

            return value;
        }

        if(first == 0xfe) {
            return u32();
        }

        return u64();
    }

    Bytes take(uint64_t len) {
        need(len);
        Bytes out(data.begin() + pos, data.begin() + pos + len);
        pos += len;

        return out;
    }

    void skip(uint64_t len) {
        need(len);
        pos += len;
    }

    const Bytes& data;
    size_t pos = 0;
};

}
