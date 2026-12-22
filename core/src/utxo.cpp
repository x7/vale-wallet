#include "vale/utxo.hpp"

#include "vale/address.hpp"
#include "vale/ecc.hpp"
#include "vale/hash.hpp"
#include "vale/reader.hpp"

#include <algorithm>
#include <cmath>

namespace vale {

namespace {

struct Input {
    Utxo utxo;
    Bytes prev_hash;
    Bytes script_sig;
    std::vector<Bytes> witness;
};

struct Output {
    uint64_t value;
    Bytes script;
};

struct Tx {
    uint32_t version;
    uint32_t sequence;
    std::vector<Input> inputs;
    std::vector<Output> outputs;
};

size_t estimate_vsize(const Chain& chain, size_t inputs, const std::vector<const Bytes*>& scripts) {
    size_t size = chain.segwit ? 11 : 10;
    size += inputs * (chain.segwit ? 68 : 148);
    for(const Bytes* script : scripts) {
        size += 9 + script->size();
    }

    return size;
}

bool is_witness_program(const Bytes& script) {
    bool op_ok = script.size() >= 4 && (script[0] == 0x00 || (script[0] >= 0x51 && script[0] <= 0x60));
    return op_ok && script[1] + 2u == script.size() && script[1] >= 2 && script[1] <= 40;
}

uint64_t dust_for(const Chain& chain, const Bytes& script) {
    if(!chain.segwit) {
        return chain.dust;
    }

    uint64_t size = 8 + 1 + script.size() + (is_witness_program(script) ? 67 : 148);
    return (chain.dust * size + 97) / 98;
}

uint64_t fee_for(size_t vsize, double rate) {
    return static_cast<uint64_t>(std::ceil(static_cast<double>(vsize) * rate));
}

uint64_t total_of(const std::vector<Utxo>& utxos) {
    uint64_t total = 0;
    for(const auto& u : utxos) {
        total += u.value;
    }

    return total;
}

bool try_finish(const Chain& chain, const UtxoRequest& req, UtxoPlan& plan, const Bytes& to, const Bytes& change) {
    uint64_t total = total_of(plan.used);
    size_t n = plan.used.size();
    size_t with_change = estimate_vsize(chain, n, {&to, &change});
    uint64_t fee = fee_for(with_change, req.fee_rate);
    if(total >= req.amount + fee && total - req.amount - fee >= dust_for(chain, change)) {
        plan.fee = fee;
        plan.change = total - req.amount - fee;
        plan.vsize = with_change;
        plan.sent = req.amount;

        return true;
    }

    size_t without = estimate_vsize(chain, n, {&to});
    if(total < req.amount + fee_for(without, req.fee_rate)) {
        return false;
    }

    plan.fee = total - req.amount;
    plan.change = 0;
    plan.vsize = without;
    plan.sent = req.amount;

    return true;
}

UtxoPlan select_all(const Chain& chain, const UtxoRequest& req, const Bytes& to) {
    UtxoPlan plan;
    plan.used = req.utxos;
    plan.vsize = estimate_vsize(chain, plan.used.size(), {&to});
    plan.fee = fee_for(plan.vsize, req.fee_rate);

    uint64_t total = total_of(plan.used);
    if(total < plan.fee + dust_for(chain, to)) {
        throw Error("Balance is too small to cover the network fee");
    }

    plan.sent = total - plan.fee;

    return plan;
}

UtxoPlan select_some(const Chain& chain, const UtxoRequest& req, const Bytes& to, const Bytes& change) {
    if(req.amount < dust_for(chain, to)) {
        throw Error("Amount is below the network minimum");
    }

    std::vector<Utxo> sorted = req.utxos;
    std::sort(sorted.begin(), sorted.end(), [](const Utxo& a, const Utxo& b) { return a.value > b.value; });

    UtxoPlan plan;
    for(const auto& u : sorted) {
        plan.used.push_back(u);
        if(try_finish(chain, req, plan, to, change)) {
            return plan;
        }
    }

    throw Error("Not enough funds to cover this amount plus the network fee");
}

void append_script(Bytes& out, const Bytes& script) {
    append_varint(out, script.size());
    append(out, script);
}

void append_witness(Bytes& out, const Input& input) {
    append_varint(out, input.witness.size());
    for(const auto& item : input.witness) {
        append_script(out, item);
    }
}

Bytes serialize(const Tx& tx, bool with_witness) {
    Bytes out;
    append_u32le(out, tx.version);
    if(with_witness) {
        out.push_back(0x00);
        out.push_back(0x01);
    }

    append_varint(out, tx.inputs.size());
    for(const auto& input : tx.inputs) {
        append(out, input.prev_hash);
        append_u32le(out, input.utxo.vout);
        append_script(out, input.script_sig);
        append_u32le(out, tx.sequence);
    }

    append_varint(out, tx.outputs.size());
    for(const auto& output : tx.outputs) {
        append_u64le(out, output.value);
        append_script(out, output.script);
    }

    if(with_witness) {
        for(const auto& input : tx.inputs) {
            append_witness(out, input);
        }
    }

    append_u32le(out, 0);

    return out;
}

Bytes bip143_digest(const Tx& tx, size_t idx, const Bytes& code, uint32_t sighash) {
    Bytes prevouts, sequences, outputs;
    for(const auto& input : tx.inputs) {
        append(prevouts, input.prev_hash);
        append_u32le(prevouts, input.utxo.vout);
        append_u32le(sequences, tx.sequence);
    }

    for(const auto& output : tx.outputs) {
        append_u64le(outputs, output.value);
        append_script(outputs, output.script);
    }

    const Input& input = tx.inputs[idx];
    Bytes pre;
    append_u32le(pre, tx.version);
    append(pre, sha256d(prevouts));
    append(pre, sha256d(sequences));
    append(pre, input.prev_hash);
    append_u32le(pre, input.utxo.vout);
    append_script(pre, code);
    append_u64le(pre, input.utxo.value);
    append_u32le(pre, tx.sequence);
    append(pre, sha256d(outputs));
    append_u32le(pre, 0);
    append_u32le(pre, sighash);

    return sha256d(pre);
}

Bytes legacy_digest(const Tx& tx, size_t idx, const Bytes& code) {
    Tx copy = tx;
    for(auto& input : copy.inputs) {
        input.script_sig.clear();
    }

    copy.inputs[idx].script_sig = code;
    Bytes pre = serialize(copy, false);
    append_u32le(pre, 1);

    return sha256d(pre);
}

void sign_input(const Signer& signer, Tx& tx, size_t idx) {
    const Chain& chain = signer.chain;
    Input& input = tx.inputs[idx];
    Secret key = signer.secret(input.utxo.change, input.utxo.index);
    Bytes pub = ecc::public_key(key, true);
    Bytes code = p2pkh_script(hash160(pub));

    uint32_t sighash = chain.forkid ? 0x41 : 0x01;
    bool bip143 = chain.segwit || chain.forkid;
    Bytes digest = bip143 ? bip143_digest(tx, idx, code, sighash) : legacy_digest(tx, idx, code);
    Bytes sig = ecc::sign_der(key, digest);
    sig.push_back(static_cast<uint8_t>(sighash));

    if(chain.segwit) {
        input.witness = {sig, pub};
        return;
    }

    input.script_sig.clear();
    input.script_sig.push_back(static_cast<uint8_t>(sig.size()));
    append(input.script_sig, sig);
    input.script_sig.push_back(static_cast<uint8_t>(pub.size()));
    append(input.script_sig, pub);
}

void sign_plan(const Signer& signer, UtxoPlan& plan, const Bytes& to, const Bytes& change) {
    const Chain& chain = signer.chain;
    Tx tx{chain.tx_version, chain.sequence, {}, {}};
    for(const auto& u : plan.used) {
        tx.inputs.push_back(Input{u, reversed(from_hex(u.txid)), {}, {}});
    }

    tx.outputs.push_back(Output{plan.sent, to});
    if(plan.change > 0) {
        tx.outputs.push_back(Output{plan.change, change});
    }

    for(size_t i = 0; i < tx.inputs.size(); i++) {
        sign_input(signer, tx, i);
    }

    Bytes base = serialize(tx, false);
    Bytes full = serialize(tx, chain.segwit);
    plan.raw = to_hex(full);
    plan.txid = to_hex(reversed(sha256d(base)));
    plan.vsize = (base.size() * 3 + full.size() + 3) / 4;
}

}

UtxoPlan plan_utxo(const Signer& signer, const UtxoRequest& request, bool sign) {
    const Chain& chain = signer.chain;
    auto to = script_for_address(chain, request.to);
    if(!to) {
        throw Error("That address isn't valid for this network");
    }

    if(request.utxos.empty()) {
        throw Error("Nothing to spend yet");
    }

    Bytes change = script_for_pubkey(chain, signer.public_key(1, request.change_index));
    UtxoPlan plan = request.send_all ? select_all(chain, request, *to) : select_some(chain, request, *to, change);
    if(sign) {
        sign_plan(signer, plan, *to, change);
    }

    return plan;
}

ParsedTx parse_tx(const Bytes& raw) {
    Reader reader(raw);
    reader.u32();
    bool segwit = raw.size() > 6 && raw[4] == 0x00 && raw[5] == 0x01;
    if(segwit) {
        reader.skip(2);
    }

    size_t body_start = reader.pos;
    ParsedTx tx;
    uint64_t inputs = reader.varint();
    for(uint64_t i = 0; i < inputs; i++) {
        Bytes prev = reader.take(32);
        uint32_t vout = reader.u32();
        reader.skip(reader.varint());
        reader.u32();
        tx.inputs.push_back(TxInput{to_hex(reversed(prev)), vout});
    }

    uint64_t outputs = reader.varint();
    for(uint64_t i = 0; i < outputs; i++) {
        uint64_t value = reader.u64();
        Bytes script = reader.take(reader.varint());
        tx.outputs.push_back(TxOutput{value, script});
    }

    if(!segwit) {
        tx.txid = to_hex(reversed(sha256d(raw)));
        return tx;
    }

    Bytes base(raw.begin(), raw.begin() + 4);
    base.insert(base.end(), raw.begin() + body_start, raw.begin() + reader.pos);
    base.insert(base.end(), raw.end() - 4, raw.end());
    tx.txid = to_hex(reversed(sha256d(base)));

    return tx;
}

}
