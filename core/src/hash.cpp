#include "vale/hash.hpp"

#include <algorithm>
#include <array>
#include <cstring>

extern "C" {
#include "monocypher-ed25519.h"
}

namespace vale {

namespace {

constexpr uint32_t SHA256_K[64] = {
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
};

constexpr uint64_t KECCAK_RC[24] = {
    0x0000000000000001, 0x0000000000008082, 0x800000000000808a, 0x8000000080008000,
    0x000000000000808b, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008a, 0x0000000000000088, 0x0000000080008009, 0x000000008000000a,
    0x000000008000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800a, 0x800000008000000a,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
};

constexpr int KECCAK_ROT[24] = {1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44};
constexpr int KECCAK_PI[24] = {10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1};

constexpr uint8_t RMD_R[80] = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9, 5, 2, 14, 11, 8,
    3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12,
    1, 9, 11, 10, 0, 8, 12, 4, 13, 3, 7, 15, 14, 5, 6, 2,
    4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
};

constexpr uint8_t RMD_RP[80] = {
    5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12,
    6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8, 12, 4, 9, 1, 2,
    15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13,
    8, 6, 4, 1, 3, 11, 15, 0, 5, 12, 2, 13, 9, 7, 10, 14,
    12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
};

constexpr uint8_t RMD_S[80] = {
    11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8,
    7, 6, 8, 13, 11, 9, 7, 15, 7, 12, 15, 9, 11, 7, 13, 12,
    11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5,
    11, 12, 14, 15, 14, 15, 9, 8, 9, 14, 5, 6, 8, 6, 5, 12,
    9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11, 8, 5, 6,
};

constexpr uint8_t RMD_SP[80] = {
    8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6,
    9, 13, 15, 7, 12, 8, 9, 11, 7, 7, 12, 7, 6, 15, 13, 11,
    9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5,
    15, 5, 8, 11, 14, 14, 6, 14, 6, 9, 12, 9, 12, 5, 15, 8,
    8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13, 11, 11,
};

constexpr uint32_t RMD_K[5] = {0x00000000, 0x5a827999, 0x6ed9eba1, 0x8f1bbcdc, 0xa953fd4e};
constexpr uint32_t RMD_KP[5] = {0x50a28be6, 0x5c4dd124, 0x6d703ef3, 0x7a6d76e9, 0x00000000};

uint32_t rotr(uint32_t x, int n) {
    return (x >> n) | (x << (32 - n));
}

uint32_t rotl(uint32_t x, int n) {
    return (x << n) | (x >> (32 - n));
}

uint64_t rotl64(uint64_t x, int n) {
    return (x << n) | (x >> (64 - n));
}

uint32_t load_be32(const uint8_t* p) {
    return uint32_t(p[0]) << 24 | uint32_t(p[1]) << 16 | uint32_t(p[2]) << 8 | p[3];
}

uint32_t load_le32(const uint8_t* p) {
    return uint32_t(p[3]) << 24 | uint32_t(p[2]) << 16 | uint32_t(p[1]) << 8 | p[0];
}

Bytes md_pad(const uint8_t* data, size_t len, bool big_endian) {
    Bytes msg(data, data + len);
    msg.push_back(0x80);
    while(msg.size() % 64 != 56) {
        msg.push_back(0);
    }

    uint64_t bits = uint64_t(len) * 8;
    for(int i = 0; i < 8; i++) {
        int shift = big_endian ? (7 - i) * 8 : i * 8;
        msg.push_back((bits >> shift) & 0xff);
    }

    return msg;
}

void sha256_block(uint32_t state[8], const uint8_t* block) {
    uint32_t w[64];
    for(int i = 0; i < 16; i++) {
        w[i] = load_be32(block + i * 4);
    }

    for(int i = 16; i < 64; i++) {
        uint32_t s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
        uint32_t s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }

    uint32_t a = state[0], b = state[1], c = state[2], d = state[3];
    uint32_t e = state[4], f = state[5], g = state[6], h = state[7];
    for(int i = 0; i < 64; i++) {
        uint32_t s1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
        uint32_t ch = (e & f) ^ (~e & g);
        uint32_t t1 = h + s1 + ch + SHA256_K[i] + w[i];
        uint32_t s0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
        uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
        uint32_t t2 = s0 + maj;
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = c;
        c = b;
        b = a;
        a = t1 + t2;
    }

    state[0] += a;
    state[1] += b;
    state[2] += c;
    state[3] += d;
    state[4] += e;
    state[5] += f;
    state[6] += g;
    state[7] += h;
}

uint32_t rmd_f(int j, uint32_t x, uint32_t y, uint32_t z) {
    switch(j / 16) {
        case 0:
            return x ^ y ^ z;
        case 1:
            return (x & y) | (~x & z);
        case 2:
            return (x | ~y) ^ z;
        case 3:
            return (x & z) | (y & ~z);
        default:
            return x ^ (y | ~z);
    }
}

void rmd_block(uint32_t h[5], const uint8_t* block) {
    uint32_t x[16];
    for(int i = 0; i < 16; i++) {
        x[i] = load_le32(block + i * 4);
    }

    uint32_t al = h[0], bl = h[1], cl = h[2], dl = h[3], el = h[4];
    uint32_t ar = h[0], br = h[1], cr = h[2], dr = h[3], er = h[4];
    for(int j = 0; j < 80; j++) {
        uint32_t t = rotl(al + rmd_f(j, bl, cl, dl) + x[RMD_R[j]] + RMD_K[j / 16], RMD_S[j]) + el;
        al = el;
        el = dl;
        dl = rotl(cl, 10);
        cl = bl;
        bl = t;

        t = rotl(ar + rmd_f(79 - j, br, cr, dr) + x[RMD_RP[j]] + RMD_KP[j / 16], RMD_SP[j]) + er;
        ar = er;
        er = dr;
        dr = rotl(cr, 10);
        cr = br;
        br = t;
    }

    uint32_t t = h[1] + cl + dr;
    h[1] = h[2] + dl + er;
    h[2] = h[3] + el + ar;
    h[3] = h[4] + al + br;
    h[4] = h[0] + bl + cr;
    h[0] = t;
}

void xor_into(Secret& target, const Secret& other) {
    for(size_t i = 0; i < target.size(); i++) {
        target.data()[i] ^= other.data()[i];
    }
}

void keccak_theta(uint64_t st[25]) {
    uint64_t bc[5];
    for(int i = 0; i < 5; i++) {
        bc[i] = st[i] ^ st[i + 5] ^ st[i + 10] ^ st[i + 15] ^ st[i + 20];
    }

    for(int i = 0; i < 5; i++) {
        uint64_t t = bc[(i + 4) % 5] ^ rotl64(bc[(i + 1) % 5], 1);
        for(int j = 0; j < 25; j += 5) {
            st[j + i] ^= t;
        }
    }
}

void keccak_rho_pi(uint64_t st[25]) {
    uint64_t t = st[1];
    for(int i = 0; i < 24; i++) {
        int j = KECCAK_PI[i];
        uint64_t tmp = st[j];
        st[j] = rotl64(t, KECCAK_ROT[i]);
        t = tmp;
    }
}

void keccak_chi_row(uint64_t* row) {
    uint64_t bc[5];
    std::memcpy(bc, row, sizeof(bc));
    for(int i = 0; i < 5; i++) {
        row[i] ^= ~bc[(i + 1) % 5] & bc[(i + 2) % 5];
    }
}

void keccak_f(uint64_t st[25]) {
    for(int round = 0; round < 24; round++) {
        keccak_theta(st);
        keccak_rho_pi(st);
        for(int j = 0; j < 25; j += 5) {
            keccak_chi_row(st + j);
        }

        st[0] ^= KECCAK_RC[round];
    }
}

void keccak_absorb(uint64_t st[25], const uint8_t* block, size_t rate) {
    for(size_t i = 0; i < rate / 8; i++) {
        uint64_t lane = 0;
        for(int b = 0; b < 8; b++) {
            lane |= uint64_t(block[i * 8 + b]) << (8 * b);
        }

        st[i] ^= lane;
    }

    keccak_f(st);
}

}

Bytes sha256(const uint8_t* data, size_t len) {
    uint32_t state[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
    Bytes msg = md_pad(data, len, true);
    for(size_t pos = 0; pos < msg.size(); pos += 64) {
        sha256_block(state, msg.data() + pos);
    }

    Bytes out;
    for(uint32_t word : state) {
        append_u32be(out, word);
    }

    wipe(msg.data(), msg.size());

    return out;
}

Bytes sha256(const Bytes& data) {
    return sha256(data.data(), data.size());
}

Bytes sha256d(const Bytes& data) {
    return sha256(sha256(data));
}

Bytes sha512(const Bytes& data) {
    Bytes out(64);
    crypto_sha512(out.data(), data.data(), data.size());

    return out;
}

Bytes ripemd160(const Bytes& data) {
    uint32_t h[5] = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0};
    Bytes msg = md_pad(data.data(), data.size(), false);
    for(size_t pos = 0; pos < msg.size(); pos += 64) {
        rmd_block(h, msg.data() + pos);
    }

    Bytes out;
    for(uint32_t word : h) {
        append_u32le(out, word);
    }

    return out;
}

Bytes hash160(const Bytes& data) {
    return ripemd160(sha256(data));
}

Bytes keccak256(const uint8_t* data, size_t len) {
    constexpr size_t rate = 136;
    uint64_t st[25] = {};
    size_t pos = 0;
    while(len - pos >= rate) {
        keccak_absorb(st, data + pos, rate);
        pos += rate;
    }

    uint8_t last[rate] = {};
    std::memcpy(last, data + pos, len - pos);
    last[len - pos] ^= 0x01;
    last[rate - 1] ^= 0x80;
    keccak_absorb(st, last, rate);

    Bytes out(32);
    for(int i = 0; i < 32; i++) {
        out[i] = (st[i / 8] >> (8 * (i % 8))) & 0xff;
    }

    return out;
}

Bytes keccak256(const Bytes& data) {
    return keccak256(data.data(), data.size());
}

Bytes hmac_sha256(const Bytes& key, const Bytes& data) {
    Bytes k = key.size() > 64 ? sha256(key) : key;
    k.resize(64, 0);

    Bytes inner(64), outer(64);
    for(int i = 0; i < 64; i++) {
        inner[i] = k[i] ^ 0x36;
        outer[i] = k[i] ^ 0x5c;
    }

    append(inner, data);
    append(outer, sha256(inner));
    wipe(k.data(), k.size());
    wipe(inner.data(), inner.size());

    return sha256(outer);
}

Secret hmac_sha512(const uint8_t* key, size_t key_len, const uint8_t* data, size_t len) {
    Secret out(Bytes(64));
    crypto_sha512_hmac(out.data(), key, key_len, data, len);

    return out;
}

Secret pbkdf2_sha512(std::string_view password, std::string_view salt, uint32_t iterations, size_t len) {
    auto pass = reinterpret_cast<const uint8_t*>(password.data());
    Secret out{Bytes(len)};
    uint32_t block_index = 1;
    for(size_t done = 0; done < len; block_index++) {
        Bytes first(salt.begin(), salt.end());
        append_u32be(first, block_index);

        Secret u = hmac_sha512(pass, password.size(), first.data(), first.size());
        Secret t = u;
        for(uint32_t round = 1; round < iterations; round++) {
            u = hmac_sha512(pass, password.size(), u.data(), u.size());
            xor_into(t, u);
        }

        size_t take = std::min<size_t>(64, len - done);
        std::memcpy(out.data() + done, t.data(), take);
        done += take;
    }

    return out;
}

}
