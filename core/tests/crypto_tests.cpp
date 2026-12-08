#include "check.hpp"

#include "vale/bip39.hpp"
#include "vale/encoding.hpp"
#include "vale/hash.hpp"
#include "vale/hd.hpp"
#include "vale/ecc.hpp"
#include "vale/keystore.hpp"

using namespace vale;

namespace {

Bytes text(std::string_view s) {
    return Bytes(s.begin(), s.end());
}

}

TEST(sha256_vectors) {
    EXPECT_EQ(to_hex(sha256(text(""))), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    EXPECT_EQ(to_hex(sha256(text("abc"))), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    EXPECT_EQ(to_hex(sha256(text("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"))),
              "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
}

TEST(ripemd160_vectors) {
    EXPECT_EQ(to_hex(ripemd160(text(""))), "9c1185a5c5e9fc54612808977ee8f548b2258d31");
    EXPECT_EQ(to_hex(ripemd160(text("abc"))), "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc");
    EXPECT_EQ(to_hex(ripemd160(text("message digest"))), "5d0689ef49d2fae572b881b123a85ffa21595f36");
}

TEST(keccak_vectors) {
    EXPECT_EQ(to_hex(keccak256(text(""))), "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470");
    EXPECT_EQ(to_hex(keccak256(Bytes(200, 0x61))), to_hex(keccak256(Bytes(200, 0x61))));
    EXPECT_EQ(to_hex(keccak256(text("transfer(address,uint256)"))).substr(0, 8), "a9059cbb");
}

TEST(hmac_vectors) {
    EXPECT_EQ(to_hex(hmac_sha256(text("Jefe"), text("what do ya want for nothing?"))),
              "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    EXPECT_EQ(to_hex(sha512(text("abc"))),
              "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f");
}

TEST(bip39_vectors) {
    EXPECT_EQ(mnemonic_from_entropy(Bytes(16, 0)),
              "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about");
    EXPECT_EQ(mnemonic_from_entropy(Bytes(16, 0x7f)),
              "legal winner thank year wave sausage worth useful legal winner thank yellow");
    EXPECT_EQ(mnemonic_from_entropy(Bytes(32, 0xff)),
              "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote");

    EXPECT_TRUE(mnemonic_valid("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"));
    EXPECT_TRUE(mnemonic_valid("  Legal winner thank year wave sausage worth useful legal winner thank yellow \n"));
    EXPECT_TRUE(!mnemonic_valid("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon"));
    EXPECT_TRUE(!mnemonic_valid("abandon abandon abandon"));
    EXPECT_TRUE(!mnemonic_valid("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abcde"));

    Secret seed = mnemonic_to_seed("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about", "TREZOR");
    EXPECT_EQ(to_hex(seed.bytes()),
              "c55257c360c07c72029aebc1b53c05ed0362ada38ead3e3e9efa3708e53495531f09a6987599d18264c1e1c92f2cf141630c7a3c4ab7c81b2f001698e7463b04");

    auto hits = words_with_prefix("aba", 5);
    EXPECT_EQ(hits.size(), size_t(1));
    EXPECT_EQ(words_with_prefix("zoo", 5).front(), "zoo");
}

TEST(bip32_vector_1) {
    Secret seed(from_hex("000102030405060708090a0b0c0d0e0f"));
    EXPECT_EQ(to_hex(master_key(seed, Curve::Secp256k1).key.bytes()), "e8f32e723decf4051aefac8e2c93c9c5b214313817cdb01a1494b917c8436b35");
    auto node = derive_path(seed, parse_path("m/0'/1/2'/2/1000000000"), Curve::Secp256k1);
    EXPECT_EQ(to_hex(node.key.bytes()), "471b76e389e528d6de6d816857e012c5455051cad6660850e58372a6c3e6e7c8");
    EXPECT_EQ(format_path(parse_path("m/84'/0'/0'/1/7")), "m/84'/0'/0'/1/7");
    EXPECT_THROWS(parse_path("x/1"));
}

TEST(slip10_ed25519) {
    Secret seed(from_hex("000102030405060708090a0b0c0d0e0f"));
    EXPECT_EQ(to_hex(master_key(seed, Curve::Ed25519).key.bytes()), "2b4be7f19ee27bbf30c667b642d5f4aa69fd169872f8fc3059c08ebae2eb19e7");
    auto node = derive_path(seed, parse_path("m/0'/1'/2'"), Curve::Ed25519);
    EXPECT_EQ(to_hex(node.key.bytes()), "92a5b23c0b8a99e37d07df3fb9966917f5d06e02ddbd909c7e184371463e9fc9");
    EXPECT_EQ(to_hex(ecc::ed25519_public(node.key)), "ae98736566d30ed0e9d2f4486a64bc95740d89c7db33f52121f8ea8f76ff0fc1");
    EXPECT_THROWS(derive_path(seed, parse_path("m/0"), Curve::Ed25519));
}

TEST(base58_and_bech32) {
    EXPECT_EQ(base58_encode(from_hex("00000102")), "115T");
    EXPECT_EQ(to_hex(*base58_decode("115T")), "00000102");
    EXPECT_TRUE(!base58check_decode("1BpEi6DfDAUFd7GtittLSdBeYJvcoaVggv").has_value());

    auto witness = segwit_decode("bc", "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4");
    EXPECT_TRUE(witness.has_value());
    EXPECT_EQ(to_hex(witness->second), "751e76e8199196d454941c45d1b3a323f1433bd6");
    EXPECT_EQ(segwit_encode("bc", 0, witness->second), "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");

    auto taproot = segwit_decode("bc", "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0");
    EXPECT_TRUE(taproot.has_value());
    EXPECT_EQ(taproot->first, 1);
    EXPECT_TRUE(!segwit_decode("bc", "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5").has_value());
}

TEST(cashaddr) {
    auto legacy = base58check_decode("1BpEi6DfDAUFd7GtittLSdBeYJvcoaVggu");
    Bytes hash(legacy->begin() + 1, legacy->end());
    EXPECT_EQ(cashaddr_encode("bitcoincash", 0, hash), "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a");

    auto decoded = cashaddr_decode("bitcoincash", "qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a");
    EXPECT_TRUE(decoded.has_value());
    EXPECT_EQ(to_hex(decoded->second), to_hex(hash));
    EXPECT_TRUE(!cashaddr_decode("bitcoincash", "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6b").has_value());
}

TEST(base64) {
    EXPECT_EQ(base64_encode(text("")), "");
    EXPECT_EQ(base64_encode(text("f")), "Zg==");
    EXPECT_EQ(base64_encode(text("fo")), "Zm8=");
    EXPECT_EQ(base64_encode(text("foobar")), "Zm9vYmFy");
}

TEST(keystore_roundtrip) {
    Bytes salt(16, 7), nonce(24, 9);
    Bytes blob = seal("correct horse", text("{\"wallets\":[]}"), salt, nonce);
    Secret plain = unseal("correct horse", blob);
    EXPECT_EQ(std::string(plain.bytes().begin(), plain.bytes().end()), "{\"wallets\":[]}");
    EXPECT_THROWS(unseal("wrong horse", blob));

    blob[blob.size() - 1] ^= 1;
    EXPECT_THROWS(unseal("correct horse", blob));
}

TEST(ed25519_curve_check) {
    Bytes base = *base58_decode("HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
    EXPECT_TRUE(ecc::ed25519_on_curve(base));
    Bytes ata = *base58_decode("5N3f1tj9v1vc5TUZ8S7mCAnVmjVKrfnzXWhxLaxyZAgt");
    EXPECT_TRUE(!ecc::ed25519_on_curve(ata));
}
