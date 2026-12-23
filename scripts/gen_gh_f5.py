#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""scripts/gen_gh_f5.py —— F5 黄金值 GH-F5-00~04 的**独立 Python 参考实现**。

依据 docs/73 §5/§7/§8.6/§8.7、docs/74 §4/§6/§7：
  GH-F5-00 = 空 v4 世界 logical_hash
  GH-F5-01 = 样例三资产世界（n1 gltf / n2 obj / n3 png，step 1 后）logical_hash
  GH-F5-02 = 该世界 manifest_hash（域 VIBELOOM_ASSET_MANIFEST_V1，26B）
  GH-F5-03 = 该世界 bundle_hash（域 VIBELOOM_BUNDLE_V1，18B）
  GH-F5-04 = bundle replay 重建 hash（== GH-F5-01）

编码口径（T-ENC，与 gen_gh_p2.py/gen_gh_p3.py/gen_gh_f4.py 一致）：
  - 标量定长 LE；CanonStr = LeU32 长度 + UTF-8 裸字节；容器长度 = postcard varint；
    Option = 1B tag(0=None/1=Some)；定长数组不写长度；LogicalHash = 裸 32B。
  - canonical JSON：json.dumps(obj, ensure_ascii=False, separators=(",", ":"))；
    键序 = 声明序；产物文件末尾恰一个 0x0A。

本脚本**不读取 Rust 实现产物来凑值**，纯按公式独立自算；`--check` 读取 CLI 导出的
manifest/bundle 逐字节核对并独立校验 VLSNAP1 魔数/version/尾部 SHA256。
用法：
  python3 scripts/gen_gh_f5.py                         # 输出 GH-F5-00..04 与逐字段向量
  python3 scripts/gen_gh_f5.py --check MANIFEST BUNDLE # 与 CLI 实际产物逐字符比对
"""
import base64
import hashlib
import json
import struct
import sys
import zlib

DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"                  # 17B
ASSET_MANIFEST_DOMAIN_SEP = b"VIBELOOM_ASSET_MANIFEST_V1"  # 26B
BUNDLE_DOMAIN_SEP = b"VIBELOOM_BUNDLE_V1"           # 18B
assert len(DOMAIN_SEP) == 17
assert len(ASSET_MANIFEST_DOMAIN_SEP) == 26
assert len(BUNDLE_DOMAIN_SEP) == 18

FORMAT_VERSION = 1
MANIFEST_SCHEMA_VERSION = 1
BUNDLE_SCHEMA_VERSION = 1
WORLD_SCHEMA_VERSION = 4
SNAP_MAGIC = b"VLSNAP1"
SNAP_FORMAT_VERSION = 1
GENESIS = b"\x00" * 32

# ---------- T-ENC 原语 ----------
def le_u32(v):
    return struct.pack("<I", v & 0xFFFFFFFF)


def le_u64(v):
    return struct.pack("<Q", v & 0xFFFFFFFFFFFFFFFF)


def le_i64(v):
    return struct.pack("<q", v)


def le_i128(v):
    return v.to_bytes(16, "little", signed=True)


def canon_str(s):
    b = s.encode("utf-8")
    return le_u32(len(b)) + b


def varint(n):
    out = bytearray()
    while True:
        byte = n & 0x7F
        n >>= 7
        if n:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def btree(items, enc_key, enc_val):
    ordered = sorted(items, key=lambda kv: kv[0].encode("utf-8"))
    out = varint(len(ordered))
    for k, v in ordered:
        out += enc_key(k) + enc_val(v)
    return out


def opt(enc, val):
    return b"\x00" if val is None else b"\x01" + enc(val)


def sha_hex(pre):
    return "0x" + hashlib.sha256(pre).hexdigest()


def cjson(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


# ---------- 冻结样例资产字节（docs/73 §8.6） ----------
GLTF = (
    '{"asset":{"version":"2.0"},"scenes":[{"nodes":[0,1]}],'
    '"nodes":[{"mesh":0},{"mesh":0}],'
    '"meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}],'
    '"accessors":[{"componentType":5126,"count":1,"type":"SCALAR"},'
    '{"componentType":5126,"count":1,"type":"VEC3"},'
    '{"componentType":5123,"count":3,"type":"SCALAR"}],'
    '"buffers":[{"byteLength":12,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAA"}]}\n'
).encode("utf-8")

OBJ = (
    b"# VibeLoom F5 sample OBJ\no f5\n"
    b"v 0 0 0\nv 1000 0 0\nv 1000 1000 0\n"
    b"vt 0 0\nvt 1 0\nvn 0 0 1\n"
    b"mtllib none.mtl\nusemtl none\nf 1/1/1 2/2/1 3/1/1\n"
)


def png_chunk(ctype, data):
    return struct.pack(">I", len(data)) + ctype + data + struct.pack(">I", zlib.crc32(ctype + data) & 0xFFFFFFFF)


PNG = (
    b"\x89PNG\r\n\x1a\n"
    + png_chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0))
    + png_chunk(b"IDAT", bytes.fromhex("7801010000ffff03000a"))
    + png_chunk(b"IEND", b"")
)
assert len(PNG) == 67

SAMPLES = [
    ("n1", "gltf", 0, GLTF,
     {"format": "gltf", "scenes": 1, "nodes": 2, "meshes": 1, "accessors": 3, "buffers": 1}),
    ("n2", "obj", 1, OBJ,
     {"format": "obj", "v": 3, "vt": 2, "vn": 1, "f": 1}),
    ("n3", "png", 2, PNG,
     {"format": "png", "width": 1, "height": 1, "bit_depth": 8, "color_type": 0,
      "compression": 0, "filter": 0, "interlace": 0, "chunks": 3}),
]


def sha256_bytes(b):
    return hashlib.sha256(b).digest()


def asset_params(kind_code, sha, byte_len):
    """docs/73 §5.2：h_k = i64::from_be_bytes(sha256[8k..8k+8])，7 键 UTF-8 序。"""
    h = [int.from_bytes(sha[8 * i:8 * i + 8], "big", signed=True) for i in range(4)]
    return {
        "av": 1, "h0": h[0], "h1": h[1], "h2": h[2], "h3": h[3],
        "kind": kind_code, "len": byte_len,
    }


def node_projection_enc(kind_code, params):
    """NodeProjection 3 字段（kind, params, inputs；不进 node_id 与派生缓存）。"""
    return (
        le_u32(kind_code)
        + btree(list(params.items()), canon_str, le_i64)
        + btree([], canon_str, canon_str)   # inputs
    )


def node_fingerprint(node_id, kind_code, params):
    """evaluator::node_fingerprint（Asset 无输入端口、非 Goal）。"""
    h = hashlib.sha256()
    h.update(le_u32(kind_code))
    for k, v in sorted(params.items(), key=lambda kv: kv[0].encode("utf-8")):
        h.update(canon_str(k) + le_i64(v))
    return h.hexdigest()


def node_enc(node_id, kind_code, params):
    """Node 6 字段（进 SnapshotPayload.graph，value_cache 与 cache_fingerprint 为派生）。"""
    return (
        canon_str(node_id)
        + node_projection_enc(kind_code, params)
        + opt(le_i128, params["kind"])                  # Asset 求值结果 = kind(0/1/2)
        + b"\x01" + bytes.fromhex(node_fingerprint(node_id, kind_code, params))
    )


def logical_projection(nodes, tick=0, rng_state=0, eval_mode=0, pending=None):
    """LogicalStateProjection 6 字段（哈希白名单唯一权威）。"""
    out = btree([(n[0], n) for n in nodes], canon_str,
                lambda n: node_projection_enc(n[1], n[2]))
    out += btree([], canon_str, canon_str)   # edges
    out += le_u32(eval_mode) + le_u64(rng_state) + le_u64(tick)
    out += btree(list(pending or []), canon_str, lambda c: c)
    return out


def logical_hash(nodes, tick=0, pending=None, sv=WORLD_SCHEMA_VERSION):
    return sha_hex(DOMAIN_SEP + le_u32(sv) + logical_projection(nodes, tick=tick, pending=pending))


def command_projection_enc(cmd_id, kind_code, params):
    """CommandProjection 5 字段（pending 哈希白名单；NodeAdd 成本 10，status=Pending）。"""
    payload = le_u32(0) + le_u32(kind_code) + btree(list(params.items()), canon_str, le_i64)
    return (
        le_u32(0)            # CommandKind::NodeAdd
        + payload
        + le_u32(0)          # CommandStatus::Pending
        + le_u64(0)          # enqueue_tick
        + le_u32(10)         # cost
    )


def snapshot_payload_enc(nodes, tick, sv, snap_id, logical_h):
    """postcard(SnapshotPayload) 10 字段。"""
    out = btree([(n[0], n) for n in nodes], canon_str,
                lambda n: node_enc(n[0], n[1], n[2]))
    out += btree([], canon_str, canon_str)   # edges
    out += btree([], canon_str, canon_str)   # components
    out += btree([], canon_str, canon_str)   # resources
    out += le_u64(0)                         # rng.state
    out += le_u64(tick)
    out += le_u32(0)                         # eval_mode = Edit
    out += btree([], canon_str, canon_str)   # pending_commands
    out += le_u32(sv)
    out += canon_str(snap_id)
    out += bytes.fromhex(logical_h[2:])      # logical_hash 裸 32B
    return out


def snapshot_envelope(nodes, tick, sv, snap_id, logical_h):
    body = snapshot_payload_enc(nodes, tick, sv, snap_id, logical_h)
    return SNAP_MAGIC + le_u32(SNAP_FORMAT_VERSION) + body + sha256_bytes(body)


def event_without_chain_enc(seq, event_type, tick, cmd_ids, input_digest,
                            affected_nodes, validate_result, hash_before, hash_after,
                            restore_sid=None):
    """postcard(EventWithoutChain) 10 字段。"""
    return (
        le_u64(seq)
        + le_u32(event_type)
        + le_u64(tick)
        + varint(len(cmd_ids)) + b"".join(canon_str(c) for c in cmd_ids)
        + bytes.fromhex(input_digest[2:])
        + varint(len(affected_nodes)) + b"".join(canon_str(n) for n in affected_nodes)
        + le_u32(validate_result)
        + bytes.fromhex(hash_before[2:])
        + bytes.fromhex(hash_after[2:])
        + opt(canon_str, restore_sid)
    )


def event_chain(prev, seq, event_type, tick, cmd_ids, input_digest,
                affected_nodes, validate_result, hash_before, hash_after):
    wc = event_without_chain_enc(
        seq, event_type, tick, cmd_ids, input_digest,
        affected_nodes, validate_result, hash_before, hash_after,
    )
    return "0x" + hashlib.sha256(bytes.fromhex(prev[2:]) + wc).hexdigest()


def build_all():
    gh_f5_00 = logical_hash([], tick=0)

    # 样例世界 3 节点（n1 gltf / n2 obj / n3 png）
    nodes = []
    for node_id, kind_name, kind_code, blob, _ in SAMPLES:
        sha = sha256_bytes(blob)
        nodes.append((node_id, 12, asset_params(kind_code, sha, len(blob))))
    gh_f5_01 = logical_hash(nodes, tick=1)
    # step 1 之前：3 条 pending NodeAdd 已入队，pending 进逻辑哈希白名单
    pending = [("c%d" % (i + 1), command_projection_enc("c%d" % (i + 1), n[1], n[2]))
               for i, n in enumerate(nodes)]
    pending_hash = logical_hash([], tick=0, pending=pending)

    # manifest（7 顶层键 + 7 子键，assets 按 (sha256, node_id) 升序）
    m_assets = []
    for node_id, kind_name, kind_code, blob, digest in SAMPLES:
        sha = sha256_bytes(blob)
        m_assets.append({
            "node_id": node_id,
            "kind": kind_name,
            "sha256": "0x" + sha.hex(),
            "byte_len": len(blob),
            "asset_schema_version": 1,
            "blob": "assets/" + sha.hex(),
            "format_digest": digest,
        })
    m_assets.sort(key=lambda a: (a["sha256"], a["node_id"].encode("utf-8")))
    m_pre = {
        "format_version": FORMAT_VERSION,
        "manifest_schema_version": MANIFEST_SCHEMA_VERSION,
        "world_schema_version": WORLD_SCHEMA_VERSION,
        "source_hash": gh_f5_01,
        "asset_count": len(m_assets),
        "assets": m_assets,
    }
    pre_bytes = cjson(m_pre).encode("utf-8")
    manifest_hash = "0x" + hashlib.sha256(
        ASSET_MANIFEST_DOMAIN_SEP + le_u32(MANIFEST_SCHEMA_VERSION) + pre_bytes
    ).hexdigest()
    manifest = dict(m_pre)
    manifest["manifest_hash"] = manifest_hash
    gh_f5_02 = manifest_hash
    manifest_file = (cjson(manifest) + "\n").encode("utf-8")
    assert manifest_file == pre_bytes[:-1] + b',"manifest_hash":"' + manifest_hash.encode() + b'"}\n'

    # 事件链（step 1：TXN_APPLIED + TICK_HASH，hash_before=pending_hash, hash_after=GH-F5-01）
    c1 = event_chain("0x" + GENESIS.hex(), 1, 0, 1, ["c1", "c2", "c3"], pending_hash,
                     ["n1", "n2", "n3"], 0, pending_hash, gh_f5_01)
    c2 = event_chain(c1, 2, 1, 1, [], pending_hash, [], 0, pending_hash, gh_f5_01)
    events = [
        {"seq": 1, "event_type": "TXN_APPLIED", "tick": 1, "cmd_ids": ["c1", "c2", "c3"],
         "input_digest": pending_hash, "affected_nodes": ["n1", "n2", "n3"],
         "validate_result": "PASS", "hash_before": pending_hash, "hash_after": gh_f5_01,
         "restore_source_sid": None, "chain_hash": c1},
        {"seq": 2, "event_type": "TICK_HASH", "tick": 1, "cmd_ids": [],
         "input_digest": pending_hash, "affected_nodes": [],
         "validate_result": "PASS", "hash_before": pending_hash, "hash_after": gh_f5_01,
         "restore_source_sid": None, "chain_hash": c2},
    ]
    event_chain_head = c2

    # snapshot 信封（VLSNAP1 + 尾部 SHA256）
    snap = snapshot_envelope(nodes, 1, WORLD_SCHEMA_VERSION, "bundle", gh_f5_01)
    assert snap[:7] == SNAP_MAGIC
    assert struct.unpack("<I", snap[7:11])[0] == SNAP_FORMAT_VERSION
    assert sha256_bytes(snap[11:-32]) == snap[-32:]
    snapshot_obj = {
        "format_version": FORMAT_VERSION,
        "encoding": "base64",
        "data": base64.b64encode(snap).decode("ascii"),
    }

    # bundle assets（按 sha256 升序去重）
    b_assets = []
    for a in m_assets:
        blob = next(s[3] for s in SAMPLES if "0x" + sha256_bytes(s[3]).hex() == a["sha256"])
        b_assets.append({
            "sha256": a["sha256"],
            "byte_len": a["byte_len"],
            "encoding": "base64",
            "data": base64.b64encode(blob).decode("ascii"),
        })
    b_assets.sort(key=lambda a: a["sha256"])
    b_pre = {
        "format_version": FORMAT_VERSION,
        "bundle_schema_version": BUNDLE_SCHEMA_VERSION,
        "world_schema_version": WORLD_SCHEMA_VERSION,
        "snapshot": snapshot_obj,
        "events": events,
        "event_chain_head": event_chain_head,
        "asset_manifest": manifest,
        "assets": b_assets,
    }
    bundle_hash = "0x" + hashlib.sha256(
        BUNDLE_DOMAIN_SEP + le_u32(BUNDLE_SCHEMA_VERSION) + cjson(b_pre).encode("utf-8")
    ).hexdigest()
    bundle = dict(b_pre)
    bundle["render_settings"] = {"backend_hint": "auto", "background": [0, 0, 0]}
    bundle["bundle_hash"] = bundle_hash
    bundle_file = (cjson(bundle) + "\n").encode("utf-8")
    gh_f5_03 = bundle_hash
    gh_f5_04 = gh_f5_01
    return {
        "gh_f5_00": gh_f5_00, "gh_f5_01": gh_f5_01, "gh_f5_02": gh_f5_02,
        "gh_f5_03": gh_f5_03, "gh_f5_04": gh_f5_04,
        "manifest_file": manifest_file, "bundle_file": bundle_file,
        "bundle": bundle, "manifest": manifest, "snapshot_raw": snap,
        "event_chain": [c1, c2],
    }


def h_vector(d):
    return [int.from_bytes(d[8 * i:8 * i + 8], "big", signed=True) for i in range(4)]


def main():
    ref = build_all()
    if len(sys.argv) == 1:
        print(json.dumps({
            "gh_f5": {
                "00": ref["gh_f5_00"], "01": ref["gh_f5_01"],
                "02": ref["gh_f5_02"], "03": ref["gh_f5_03"], "04": ref["gh_f5_04"],
            },
            "constants": {
                "ASSET_MANIFEST_DOMAIN_SEP_LEN": 26,
                "ASSET_MANIFEST_DOMAIN_SEP_HEX": ASSET_MANIFEST_DOMAIN_SEP.hex(),
                "BUNDLE_DOMAIN_SEP_LEN": 18,
                "BUNDLE_DOMAIN_SEP_HEX": BUNDLE_DOMAIN_SEP.hex(),
            },
            "vectors": {
                "V-H-01": h_vector(hashlib.sha256(b"").digest()),
                "V-H-02": h_vector(hashlib.sha256(b"abc").digest()),
            },
            "digests": {s[1]: s[4] for s in SAMPLES},
            "sample": {
                "byte_len": {s[1]: len(s[3]) for s in SAMPLES},
                "sha256": {s[1]: "0x" + sha256_bytes(s[3]).hex() for s in SAMPLES},
            },
        }, ensure_ascii=False, indent=2))
        return 0
    if len(sys.argv) >= 3 and sys.argv[1] == "--check":
        problems = []
        for path in sys.argv[2:]:
            actual = open(path, "rb").read()
            try:
                obj = json.loads(actual.decode("utf-8"))
            except Exception as exc:
                problems.append(f"{path}: 非法 JSON ({exc})")
                continue
            if "bundle_hash" in obj:
                expected = ref["bundle_file"]
                label = "bundle"
            elif "manifest_hash" in obj:
                expected = ref["manifest_file"]
                label = "manifest"
            else:
                problems.append(f"{path}: 非 F5 manifest/bundle 产物")
                continue
            if actual != expected:
                off = next((i for i in range(min(len(actual), len(expected)))
                            if actual[i] != expected[i]), min(len(actual), len(expected)))
                problems.append(f"{path}: {label} 字节不一致，首个差异偏移 {off}")
                continue
            if label == "bundle":
                snap = base64.b64decode(obj["snapshot"]["data"], validate=True)
                if (snap[:7] != SNAP_MAGIC
                        or struct.unpack("<I", snap[7:11])[0] != SNAP_FORMAT_VERSION
                        or sha256_bytes(snap[11:-32]) != snap[-32:]
                        or base64.b64encode(snap).decode("ascii") != obj["snapshot"]["data"]):
                    problems.append(f"{path}: VLSNAP1 信封校验失败")
        if problems:
            print("GATE_FAIL: " + "; ".join(problems), file=sys.stderr)
            return 1
        print("GATE_PASS: GH-F5-00..04 / manifest / bundle / VLSNAP1 三端逐字符一致")
        return 0
    print("用法: gen_gh_f5.py [--check MANIFEST BUNDLE ...]", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
