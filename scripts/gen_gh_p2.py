#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""scripts/gen_gh_p2.py —— P2 黄金值 GH-P2-01~04 的**独立 Python 参考实现**。

口径依据 docs/28 §0.1 + docs/43 §六 + docs/45 §2.1/§8 C-01：
  logical_hash = SHA256( DOMAIN_SEP ‖ schema_version:LeU32(4B LE)
                         ‖ postcard(LogicalStateProjection) )
  - 标量（LeU32/LeU64/LeI64）一律定长 LE 裸字节
  - CanonStr = LeU32 长度前缀 + UTF-8 裸字节
  - 容器（BTreeMap 等）长度 = postcard varint（<128 为单字节）
  - BTreeMap 键序 = CanonStr 的 UTF-8 字节字典序（params 亦按此，非语义序）
  - 字段序 = docs/22 §6 / types.rs 的 LogicalStateProjection 声明序
本脚本不读取 Rust 实现产物，纯按公式自算；与 Rust 实测逐字符比对通过后才回填。
"""
import hashlib
import struct
import sys

DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"


# ---------- 编码原语（T-ENC） ----------
def le_u32(v):
    return struct.pack("<I", v & 0xFFFFFFFF)


def le_u64(v):
    return struct.pack("<Q", v & 0xFFFFFFFFFFFFFFFF)


def le_i64(v):
    return struct.pack("<q", v)


def canon_str(s):
    b = s.encode("utf-8")
    return le_u32(len(b)) + b


def varint(n):
    # postcard varint（LEB128）；本场景容器长度均 < 128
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
    """BTreeMap：varint 长度 + 按 key **UTF-8 裸字节序**逐项 (key, value)。

    注意：排序键是裸 UTF-8 字节（Rust `CanonStr::cmp` 按 `bytes` 字典序），
    不是带 4B 长度前缀的 `enc_key` 字节——否则 "x"(len 1) 会排在 "sx"(len 2) 之前，
    与 BTreeMap 的真实键序相反（docs/45 C-01）。
    """
    ordered = sorted(items, key=lambda kv: kv[0].encode("utf-8"))
    out = varint(len(ordered))
    for k, v in ordered:
        out += enc_key(k) + enc_val(v)
    return out


# ---------- 结构 ----------
class NodeSpec:
    def __init__(self, node_id, kind, params, inputs=None):
        self.node_id = node_id
        self.kind = kind          # 节点类型判别式（u32）
        self.params = params      # dict[str, int]
        self.inputs = inputs or {}  # dict[str, str] port -> link_id

    def enc(self):
        # NodeProjection{ kind: LeU32, params: BTreeMap<ParamName, LeI64>, inputs: BTreeMap<PortName, LinkId> }
        return (
            le_u32(self.kind)
            + btree(list(self.params.items()), canon_str, le_i64)
            + btree(list(self.inputs.items()), canon_str, canon_str)
        )


class EdgeSpec:
    def __init__(self, link_id, from_node, from_port, to_node, to_port):
        self.link_id = link_id
        self.from_node = from_node
        self.from_port = from_port
        self.to_node = to_node
        self.to_port = to_port

    def enc(self):
        # EdgeProjection{ from_node, from_port, to_node, to_port }（link_id 为 map key）
        return (
            canon_str(self.from_node)
            + canon_str(self.from_port)
            + canon_str(self.to_node)
            + canon_str(self.to_port)
        )


def projection(schema_version, nodes, edges, tick, eval_mode=0, rng_state=0):
    del schema_version
    out = btree([(n.node_id, n) for n in nodes], canon_str, lambda n: n.enc())
    out += btree([(e.link_id, e) for e in edges], canon_str, lambda e: e.enc())
    out += le_u32(eval_mode)
    out += le_u64(rng_state)
    out += le_u64(tick)
    out += btree([], canon_str, canon_str)  # pending 空
    return out


def logical_hash(schema_version, projection_bytes):
    pre = DOMAIN_SEP + le_u32(schema_version) + projection_bytes
    return "0x" + hashlib.sha256(pre).hexdigest()


# ---------- 场景状态（docs/43 §六） ----------
def base_nodes(n3_x, n2_z=0, n3_z=None):
    """n3_z 缺省时由调用方给；返回 5 个已应用节点（规范 params，键集合闭合）。"""
    return [
        NodeSpec("n1", 5, {"x": 0, "y": 0, "z": 0, "sx": 1000, "sy": 1000, "sz": 200}),
        NodeSpec("n2", 5, {"x": 1000, "y": 0, "z": n2_z, "sx": 1000, "sy": 1000, "sz": 400}),
        NodeSpec("n3", 6, {"radius": 200, "height": 800, "x": n3_x, "y": 500, "z": n3_z}),
        NodeSpec("n4", 7, {"dx": 500, "dy": 0, "step_max": 300, "fall_dz": 100}),
        NodeSpec("n5", 8, {"x": 1200, "y": 300, "z": 400, "sx": 600, "sy": 400, "sz": 100, "horizon": 3}),
    ]


def main():
    states = []

    # GH-P2-01: tick=1，无 edge，actor 未被规则移动 (500,500,200)
    nodes = base_nodes(n3_x=500, n3_z=200)
    states.append(("GH-P2-01", 1, nodes, []))

    # GH-P2-02: tick=2，l1: n3.out -> n4.actor；actor (1000,500,400)
    nodes = base_nodes(n3_x=1000, n3_z=400)
    nodes[3].inputs = {"actor": "l1"}
    edges = [EdgeSpec("l1", "n3", "out", "n4", "actor")]
    states.append(("GH-P2-02", 2, nodes, edges))

    # GH-P2-03: tick=3，同边；actor (1500,500,400)
    nodes = base_nodes(n3_x=1500, n3_z=400)
    nodes[3].inputs = {"actor": "l1"}
    edges = [EdgeSpec("l1", "n3", "out", "n4", "actor")]
    states.append(("GH-P2-03", 3, nodes, edges))

    # GH-P2-04: tick=4，n2.z=300（top=700）；actor (2000,500,700)
    nodes = base_nodes(n3_x=2000, n2_z=300, n3_z=700)
    nodes[3].inputs = {"actor": "l1"}
    edges = [EdgeSpec("l1", "n3", "out", "n4", "actor")]
    states.append(("GH-P2-04", 4, nodes, edges))

    for name, tick, nodes, edges in states:
        proj = projection(2, nodes, edges, tick)
        h = logical_hash(2, proj)
        print(f"{name} = {h}  (tick={tick}, projection_len={len(proj)})")
        print(f"  {name} projection_hex = {proj.hex()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
