#include "check.hpp"

#include "vale/address.hpp"
#include "vale/cosmos.hpp"
#include "vale/evm.hpp"
#include "vale/hash.hpp"
#include "vale/solana.hpp"
#include "vale/tron.hpp"
#include "vale/utxo.hpp"

#include <map>

using namespace vale;

namespace {

const char* ABANDON = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const char* LEGAL = "legal winner thank year wave sausage worth useful legal winner thank yellow";

std::string address(std::string_view chain_id, const char* phrase, uint32_t change = 0, uint32_t index = 0) {
    Signer signer(find_chain(chain_id), SeedSpec{phrase, "", ""});
    return address_for_pubkey(signer.chain, signer.public_key(change, index));
}

Signer abandon(std::string_view chain_id) {
    return Signer(find_chain(chain_id), SeedSpec{ABANDON, "", ""});
}

}

TEST(addresses_abandon) {
    std::map<std::string, std::string> expected = {
        {"bitcoin", "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"},
        {"litecoin", "ltc1qjmxnz78nmc8nq77wuxh25n2es7rzm5c2rkk4wh"},
        {"dogecoin", "DBus3bamQjgJULBJtYXpEzDWQRwF5iwxgC"},
        {"bitcoincash", "bitcoincash:qqyx49mu0kkn9ftfj6hje6g2wfer34yfnq5tahq3q6"},
        {"dash", "XoJA8qE3N2Y3jMLEtZ3vcN42qseZ8LvFf5"},
        {"ethereum", "0x9858EfFD232B4033E47d90003D41EC34EcaEda94"},
        {"base", "0x9858EfFD232B4033E47d90003D41EC34EcaEda94"},
        {"tron", "TUEZSdKsoDHQMeZwihtdoBiN46zxhGWYdH"},
        {"cosmos", "cosmos19rl4cm2hmr8afy4kldpxz3fka4jguq0auqdal4"},
        {"osmosis", "osmo19rl4cm2hmr8afy4kldpxz3fka4jguq0a5m7df8"},
        {"solana", "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk"},
    };

    for(const auto& [chain, addr] : expected) {
        EXPECT_EQ(address(chain, ABANDON), addr);
    }

    EXPECT_EQ(address("bitcoin", ABANDON, 1, 0), "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el");
    EXPECT_EQ(address("bitcoin", ABANDON, 0, 5), "bc1qnpzzqjzet8gd5gl8l6gzhuc4s9xv0djt0rlu7a");
}

TEST(addresses_legal) {
    std::map<std::string, std::string> expected = {
        {"bitcoin", "bc1qgkju4yvvtuz0s8vqn837q396jezu2h8ex7gk98"},
        {"litecoin", "ltc1qg0457yp54vvw74mdkrqhkvp2fyu387x2c8zs43"},
        {"dogecoin", "DMM78DyiwEPzWmykiQQUFcPcUv13YPe2ZK"},
        {"bitcoincash", "bitcoincash:qpdtccrxx78kcuc65mceurfwg60gmmqu9cwpjdt25n"},
        {"dash", "XsKxZ3RiW2ok6v2JtVHiQcbqxQvK85nuAf"},
        {"ethereum", "0x58A57ed9d8d624cBD12e2C467D34787555bB1b25"},
        {"tron", "TUJ2YbSDGtCqzRz7quPQidRCMC98jDAPXc"},
        {"cosmos", "cosmos1avgyh77ycn997ja45q5q8ss8y9mr424jq6zn4p"},
        {"osmosis", "osmo1avgyh77ycn997ja45q5q8ss8y9mr424jgp3rrn"},
        {"solana", "BLeUXTx9thHGT7VJUtF9vHEmfMDgW1nnKZ9UVer2CoLX"},
    };

    for(const auto& [chain, addr] : expected) {
        EXPECT_EQ(address(chain, LEGAL), addr);
    }

    EXPECT_EQ(address("bitcoin", LEGAL, 1, 0), "bc1qadmm9kmte03vj7fzasr4x5r642j02t875mgv03");
}

TEST(address_validation) {
    const Chain& btc = find_chain("bitcoin");
    EXPECT_TRUE(address_valid(btc, "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"));
    EXPECT_TRUE(address_valid(btc, "1BpEi6DfDAUFd7GtittLSdBeYJvcoaVggu"));
    EXPECT_TRUE(address_valid(btc, "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"));
    EXPECT_TRUE(address_valid(btc, "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0"));
    EXPECT_TRUE(!address_valid(btc, "ltc1qjmxnz78nmc8nq77wuxh25n2es7rzm5c2rkk4wh"));
    EXPECT_TRUE(!address_valid(btc, "DBus3bamQjgJULBJtYXpEzDWQRwF5iwxgC"));

    const Chain& bch = find_chain("bitcoincash");
    EXPECT_TRUE(address_valid(bch, "qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a"));
    EXPECT_TRUE(address_valid(bch, "1BpEi6DfDAUFd7GtittLSdBeYJvcoaVggu"));

    const Chain& eth = find_chain("ethereum");
    EXPECT_TRUE(address_valid(eth, "0x9858EfFD232B4033E47d90003D41EC34EcaEda94"));
    EXPECT_TRUE(address_valid(eth, "0x9858effd232b4033e47d90003d41ec34ecaeda94"));
    EXPECT_TRUE(!address_valid(eth, "0x9858EfFD232B4033E47d90003D41EC34EcaEda95"));
    EXPECT_TRUE(!address_valid(eth, "0x9858EFfD232B4033E47d90003D41EC34EcaEda94"));

    EXPECT_TRUE(address_valid(find_chain("tron"), "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"));
    EXPECT_TRUE(!address_valid(find_chain("tron"), "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6u"));
    EXPECT_TRUE(address_valid(find_chain("solana"), "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"));
    EXPECT_TRUE(!address_valid(find_chain("cosmos"), "osmo19rl4cm2hmr8afy4kldpxz3fka4jguq0a5m7df8"));
}

TEST(private_key_import) {
    const Chain& btc = find_chain("bitcoin");
    Signer signer(btc, SeedSpec{"", "", "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn"});
    EXPECT_EQ(address_for_pubkey(btc, signer.public_key(0, 0)), "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    EXPECT_EQ(signer.path(0, 0), "imported");

    const Chain& eth = find_chain("ethereum");
    Signer evm(eth, SeedSpec{"", "", "0x4646464646464646464646464646464646464646464646464646464646464646"});
    EXPECT_EQ(address_for_pubkey(eth, evm.public_key(0, 0)), "0x9d8A62f656a8d1615C1294fd71e9CFb3E4855A4F");

    EXPECT_THROWS(Signer(eth, SeedSpec{"", "", "nope"}));
    EXPECT_THROWS(Signer(btc, SeedSpec{"", "", "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ"}));
}

TEST(evm_eip1559_sign) {
    EvmTx tx;
    tx.nonce = 7;
    tx.gas_limit = 21000;
    tx.max_priority = "1500000000";
    tx.max_fee = "30000000000";
    tx.to = "0x3535353535353535353535353535353535353535";
    tx.value = "1234567890000000000";

    SignedTx signed_tx = evm_sign(abandon("ethereum"), tx);
    EXPECT_EQ(signed_tx.raw,
              "0x02f87201078459682f008506fc23ac0082520894353535353535353535353535353535353535353588112210f4768db40080c001a0ec4ae6dff0314f7884ddffaa31eb3a937cb88e571346693c48853e0dfe6ffc409f7a9b72362165b919602b8c5959acd7efc53b459f075c7f9783c69b63be0a86");
    EXPECT_EQ(signed_tx.hash, "0x233ecff454a8b7c405415b705eb743f9c11a919ac908ba020322220028aef657");
}

TEST(evm_legacy_token_sign) {
    std::string data = erc20_transfer_data("0x3535353535353535353535353535353535353535", "1000000");
    EXPECT_EQ(data, "0xa9059cbb000000000000000000000000353535353535353535353535353535353535353500000000000000000000000000000000000000000000000000000000000f4240");

    EvmTx tx;
    tx.nonce = 3;
    tx.gas_limit = 60000;
    tx.gas_price = "5000000000";
    tx.to = "0x3535353535353535353535353535353535353535";
    tx.value = "0";
    tx.data = data;

    SignedTx signed_tx = evm_sign(abandon("bsc"), tx);
    EXPECT_EQ(signed_tx.raw,
              "0xf8aa0385012a05f20082ea6094353535353535353535353535353535353535353580b844a9059cbb000000000000000000000000353535353535353535353535353535353535353500000000000000000000000000000000000000000000000000000000000f42408193a046f8eca6b4049946aed8f44f7cbc06fce35f49c4f231e366a2a0d4a4b3817c1ea07a848e218841e9c6254bff650d29b7410b00d136928e0d61d1b608f208e2c9af");
    EXPECT_EQ(signed_tx.hash, "0x22b0ef0129e183c0c132b08e9faa63665a284c539acc53f04dcfc732cb717256");
}

TEST(uint256_parsing) {
    EXPECT_EQ(to_hex(strip_zeros(uint256("1000000000000000000"))), "0de0b6b3a7640000");
    EXPECT_EQ(to_hex(strip_zeros(uint256("0x0de0b6b3a7640000"))), "0de0b6b3a7640000");
    EXPECT_EQ(to_hex(strip_zeros(uint256("0"))), "");
    EXPECT_THROWS(uint256("12a"));
    EXPECT_THROWS(uint256("999999999999999999999999999999999999999999999999999999999999999999999999999999999"));
}

TEST(bitcoin_segwit_sign) {
    UtxoRequest req;
    req.utxos = {Utxo{std::string(64, 'a'), 1, 100000, 0, 0}};
    req.to = "bc1qnpzzqjzet8gd5gl8l6gzhuc4s9xv0djt0rlu7a";
    req.amount = 50000;
    req.fee_rate = 2.0;

    UtxoPlan plan = plan_utxo(abandon("bitcoin"), req, true);
    EXPECT_EQ(plan.fee, uint64_t(282));
    EXPECT_EQ(plan.change, uint64_t(49718));
    EXPECT_EQ(plan.raw,
              "02000000000101aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa0100000000fdffffff0250c3000000000000160014984420485959d0da23e7fe902bf315814cc7b64b36c20000000000001600143e34985dca6fddc9fb369940e4c7d8e2873f529c02473044022027c02bd89a288269afc55ffbaf6dba8fdf0b51d9af5f598877b4dfb76914e2bc022000a7c2f0894d5d970acf3a4d5c63647eb98d68b92788a1c2574d2ab691b32cb401210330d54fd0dd420a6e5f8d3624f5f3482cae350f79d5f0753bf5beef9c2d91af3c00000000");
    EXPECT_EQ(plan.txid, "776e7ee852781f74029b00db16b3f487f4f08ab1439ae1dfb9808277c209598b");

    ParsedTx parsed = parse_tx(from_hex(plan.raw));
    EXPECT_EQ(parsed.txid, plan.txid);
    EXPECT_EQ(parsed.inputs.size(), size_t(1));
    EXPECT_EQ(parsed.inputs[0].txid, std::string(64, 'a'));
    EXPECT_EQ(parsed.outputs[1].value, uint64_t(49718));
}

TEST(dogecoin_legacy_sign) {
    UtxoRequest req;
    req.utxos = {Utxo{std::string(64, 'b'), 0, 1000000000, 0, 0}};
    req.to = "DAcDAtJRztxBHyA6D6h8du1HguyTR43Mas";
    req.amount = 500000000;
    req.fee_rate = 1000.0;

    Signer doge = abandon("dogecoin");
    UtxoPlan plan = plan_utxo(doge, req, true);
    EXPECT_EQ(plan.fee, uint64_t(226000));
    EXPECT_EQ(plan.raw,
              "0100000001bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb000000006a4730440220773e2b1e2da120c36c29aa36a8c7d710c5d6932c392954d9b1a6c0b451d389ac02206cf6a378eed172c5d3ed50ef0c5e60d81967fd8d807596b123cea706f05331ec012102cc6b0dc33aabcf3a23643e5e2919a80c50fb3dd2129ce409bbc5f0d4643d05e0ffffffff020065cd1d000000001976a9143bf96544e911ca728f5fabf5a4f3b65deab684c488ac30f2c91d000000001976a91419115174dcc75cce4802aaec82e63b491274c2e288ac00000000");
    EXPECT_EQ(plan.txid, "c9aad36966284ad4fc88db9285094a44145cdfa27a1389300572bfde36d650df");
    EXPECT_EQ(parse_tx(from_hex(plan.raw)).txid, plan.txid);
}

TEST(parse_tx_rejects_huge_lengths) {
    std::string input = std::string(64, 'b') + "00000000" + "ff" + "cfffffffffffffff" + "00000000";
    EXPECT_THROWS(parse_tx(from_hex("01000000feffffffff" + input)));
    EXPECT_THROWS(parse_tx(from_hex("0100000001" + std::string(64, 'a') + "00000000ffceffffffffffffff" + std::string(80, '0'))));
}

TEST(utxo_selection) {
    UtxoRequest req;
    req.utxos = {Utxo{std::string(64, '1'), 0, 30000, 0, 0}, Utxo{std::string(64, '2'), 0, 80000, 0, 1}, Utxo{std::string(64, '3'), 0, 5000, 1, 0}};
    req.to = "bc1qnpzzqjzet8gd5gl8l6gzhuc4s9xv0djt0rlu7a";
    req.amount = 90000;
    req.fee_rate = 5.0;

    Signer btc = abandon("bitcoin");
    UtxoPlan plan = plan_utxo(btc, req, false);
    EXPECT_EQ(plan.used.size(), size_t(2));
    EXPECT_EQ(plan.sent + plan.fee + plan.change, uint64_t(110000));

    req.send_all = true;
    plan = plan_utxo(btc, req, true);
    EXPECT_EQ(plan.used.size(), size_t(3));
    EXPECT_EQ(plan.change, uint64_t(0));
    EXPECT_EQ(plan.sent + plan.fee, uint64_t(115000));

    req.send_all = false;
    req.amount = 200000;
    EXPECT_THROWS(plan_utxo(btc, req, false));
}

TEST(utxo_dust_depends_on_address_type) {
    UtxoRequest req;
    req.utxos = {Utxo{std::string(64, '4'), 0, 100000, 0, 0}};
    req.fee_rate = 1.0;
    Signer btc = abandon("bitcoin");

    req.to = "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH";
    req.amount = 545;
    EXPECT_THROWS(plan_utxo(btc, req, false));
    req.amount = 546;
    EXPECT_EQ(plan_utxo(btc, req, false).sent, uint64_t(546));

    req.to = "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy";
    req.amount = 539;
    EXPECT_THROWS(plan_utxo(btc, req, false));
    req.amount = 540;
    EXPECT_EQ(plan_utxo(btc, req, false).sent, uint64_t(540));

    req.to = "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0";
    req.amount = 329;
    EXPECT_THROWS(plan_utxo(btc, req, false));
    req.amount = 330;
    EXPECT_EQ(plan_utxo(btc, req, false).sent, uint64_t(330));

    req.to = "bc1qnpzzqjzet8gd5gl8l6gzhuc4s9xv0djt0rlu7a";
    req.amount = 294;
    EXPECT_EQ(plan_utxo(btc, req, false).sent, uint64_t(294));

    req.to = "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH";
    req.utxos = {Utxo{std::string(64, '5'), 0, 600, 0, 0}};
    req.send_all = true;
    EXPECT_THROWS(plan_utxo(btc, req, false));
    req.utxos = {Utxo{std::string(64, '5'), 0, 700, 0, 0}};
    EXPECT_EQ(plan_utxo(btc, req, false).sent, uint64_t(587));
}

TEST(solana_transfer_sign) {
    SolTransfer transfer;
    transfer.blockhash = "EkSnNWid2cvwEVnVx9aBqawnmiCNiDgp3gUdkDPTKN1N";
    transfer.to = "BLeUXTx9thHGT7VJUtF9vHEmfMDgW1nnKZ9UVer2CoLX";
    transfer.amount = 123456789;

    SignedTx signed_tx = sol_sign_transfer(abandon("solana"), transfer);
    EXPECT_EQ(signed_tx.raw,
              "AY2K9eEvRNOKQP+J8DNfUH/hl5crUYNHb8jSZoUcgAXtqmAo8i0LEkb+DcOVB8w4+vLSbLWjlvu+PHMDoXxfAgMBAAED8DYnYkanW53jNJ7UKxXiMvZRj8IPX81PHWToH5vSWPeZnUb7PRJW9wScjtCTFNcmhhLoqRuADpGTRGOEgwXJjAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAzEkOkozS44c7s0P8ldozF5ymD02/RsLDbpEpnVXU5rkBAgIAAQwCAAAAFc1bBwAAAAA=");
    EXPECT_EQ(signed_tx.hash, "3q8mKZ45EcaT9duyWC1AsjkoQtSXahVZyMXRPbKjiBiBPFPtegL4eGeXhAnDpmhSSKyBSaeuHuKoRP6kDdhKqbtE");

    EXPECT_EQ(sol_token_account("HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk", "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"),
              "5N3f1tj9v1vc5TUZ8S7mCAnVmjVKrfnzXWhxLaxyZAgt");

    transfer.mint = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
    transfer.decimals = 6;
    EXPECT_TRUE(!sol_sign_transfer(abandon("solana"), transfer).raw.empty());

    transfer.to = "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk";
    EXPECT_THROWS(sol_sign_transfer(abandon("solana"), transfer));
}

namespace {

void pb_varint(Bytes& out, uint64_t value) {
    while(value >= 0x80) {
        out.push_back(static_cast<uint8_t>((value & 0x7f) | 0x80));
        value >>= 7;
    }

    out.push_back(static_cast<uint8_t>(value));
}

void pb_bytes(Bytes& out, int field, const Bytes& data) {
    pb_varint(out, field << 3 | 2);
    pb_varint(out, data.size());
    append(out, data);
}

void pb_number(Bytes& out, int field, uint64_t value) {
    pb_varint(out, field << 3);
    pb_varint(out, value);
}

Bytes tron_contract(int type, const std::string& type_name, const Bytes& value) {
    std::string url = "type.googleapis.com/protocol." + type_name;
    Bytes any;
    pb_bytes(any, 1, Bytes(url.begin(), url.end()));
    pb_bytes(any, 2, value);

    Bytes contract;
    pb_number(contract, 1, type);
    pb_bytes(contract, 2, any);

    return contract;
}

Bytes tron_trx(const std::string& owner, const std::string& to, uint64_t amount) {
    Bytes value;
    pb_bytes(value, 1, from_hex(owner));
    pb_bytes(value, 2, from_hex(to));
    pb_number(value, 3, amount);

    return tron_contract(1, "TransferContract", value);
}

Bytes tron_trc20(const std::string& owner, const std::string& token, const std::string& data, uint64_t call_value = 0) {
    Bytes value;
    pb_bytes(value, 1, from_hex(owner));
    pb_bytes(value, 2, from_hex(token));
    if(call_value) {
        pb_number(value, 3, call_value);
    }

    pb_bytes(value, 4, from_hex(data));

    return tron_contract(31, "TriggerSmartContract", value);
}

Bytes tron_raw(const std::vector<Bytes>& contracts, const Bytes& memo = {}, uint64_t fee_limit = 0) {
    Bytes raw;
    pb_bytes(raw, 1, from_hex("abcd"));
    pb_bytes(raw, 4, from_hex("0011223344556677"));
    pb_number(raw, 8, 1766217600000);
    if(!memo.empty()) {
        pb_bytes(raw, 10, memo);
    }

    for(const auto& contract : contracts) {
        pb_bytes(raw, 11, contract);
    }

    pb_number(raw, 14, 1766217540000);
    if(fee_limit) {
        pb_number(raw, 18, fee_limit);
    }

    return raw;
}

bool tron_signs(const Bytes& raw, const std::string& expect) {
    try {
        tron_sign(abandon("tron"), to_hex(sha256(raw)), to_hex(raw), expect);
        return true;
    } catch(const Error&) {
        return false;
    }
}

}

TEST(tron_sign_checks) {
    Signer tron = abandon("tron");
    std::string owner = tron_hex_address("TUEZSdKsoDHQMeZwihtdoBiN46zxhGWYdH");
    std::string to = tron_hex_address("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
    std::string other = tron_hex_address("TUJ2YbSDGtCqzRz7quPQidRCMC98jDAPXc");
    std::string expect = "trx:" + to + ":1500000";
    Bytes raw = tron_raw({tron_trx(owner, to, 1500000)});
    std::string txid = to_hex(sha256(raw));

    std::string sig = tron_sign(tron, txid, to_hex(raw), expect);
    EXPECT_EQ(sig.size(), size_t(130));
    EXPECT_TRUE(sig.substr(128) == "1b" || sig.substr(128) == "1c");
    EXPECT_THROWS(tron_sign(tron, std::string(64, '0'), to_hex(raw), expect));
    EXPECT_THROWS(tron_sign(tron, txid, to_hex(raw), "trx:" + other + ":1500000"));
    EXPECT_THROWS(tron_sign(tron, txid, to_hex(raw), to));

    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(owner, to, 900000000)}), expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(owner, other, 1500000)}, from_hex(to)), expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(other, to, 1500000)}, from_hex(owner)), expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(owner, to, 1500000), tron_trx(owner, other, 1500000)}), expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(owner, to, 1500000)}, from_hex("6869")), expect));
    EXPECT_TRUE(!tron_signs(tron_raw({}), expect));

    std::string token = tron_hex_address("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
    std::string parameter = tron_trc20_parameter("TUJ2YbSDGtCqzRz7quPQidRCMC98jDAPXc", "1000000");
    std::string data = "a9059cbb" + parameter;
    std::string token_expect = "trc20:" + token + ":" + parameter + ":30000000";
    EXPECT_TRUE(tron_signs(tron_raw({tron_trc20(owner, token, data)}, {}, 30000000), token_expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trc20(owner, other, data)}, {}, 30000000), token_expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trc20(owner, token, data, 5000000)}, {}, 30000000), token_expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trc20(owner, token, data)}, {}, 1000000000), token_expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trc20(owner, token, "a9059cbb" + tron_trc20_parameter("TUJ2YbSDGtCqzRz7quPQidRCMC98jDAPXc", "9000000"))}, {}, 30000000), token_expect));
    EXPECT_TRUE(!tron_signs(tron_raw({tron_trx(owner, other, 1000000)}, from_hex(data)), token_expect));

    EXPECT_EQ(tron_trc20_parameter("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "1000000"),
              "000000000000000000000000" + to.substr(2) + "00000000000000000000000000000000000000000000000000000000000f4240");
}

TEST(cosmos_send_sign) {
    CosmosSend send;
    send.chain_id = "cosmoshub-4";
    send.account_number = 12345;
    send.sequence = 3;
    send.to = "cosmos1avgyh77ycn997ja45q5q8ss8y9mr424jq6zn4p";
    send.amount = "1500000";
    send.denom = "uatom";
    send.fee = "1500";
    send.gas = 150000;

    SignedTx first = cosmos_sign_send(abandon("cosmos"), send);
    SignedTx second = cosmos_sign_send(abandon("cosmos"), send);
    EXPECT_EQ(first.raw, second.raw);
    EXPECT_EQ(first.hash.size(), size_t(64));

    send.to = "osmo1avgyh77ycn997ja45q5q8ss8y9mr424jgp3rrn";
    EXPECT_THROWS(cosmos_sign_send(abandon("cosmos"), send));
}
