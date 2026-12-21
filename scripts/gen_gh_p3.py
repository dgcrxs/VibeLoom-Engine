#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""scripts/gen_gh_p3.py —— P3 黄金值 GH-P3-00~04 的**独立 Python 参考实现**。

依据 docs/51 §2.3/§2.4/§3.2 + docs/52 §六/§七 + docs/53 §4.1 + docs/55 §六：
  logical_hash = SHA256( DOMAIN_SEP(17B) ‖ schema_version:LeU32 ‖ postcard(LogicalStateProjection) )
  frame_hash   = SHA256( FRAME_DOMAIN_SEP(17B) ‖ sv:LeU32 ‖ postcard(FrameProjection) )
  seq_hash     = SHA256( SEQ_DOMAIN_SEP(15B) ‖ sv:LeU32 ‖ frames:LeU32 ‖ 32B×frame_hash )

编码口径（docs/28 §0.1，与 gen_gh_p2.py 一致）：
  - 标量定长 LE；`CanonStr` = LeU32 长度 + UTF-8 裸字节；容器长度 = postcard varint；
  - 定长数组 `[LeI64;3]` **不写长度**；`BTreeMap` / `Vec` 写 varint 长度；
  - `params` 键序 = UTF-8 裸字节序（BTreeMap 序，非语义序）。

本脚本**不读取 Rust 实现产物**，纯按公式自算；与 Rust 实测逐字符一致后才允许回填
（docs/55 §六，禁止预填、禁止改公式凑值）。
"""
import hashlib
import struct
import sys

DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"          # 17B
FRAME_DOMAIN_SEP = b"VIBELOOM_FRAME_V1"    # 17B（docs/52 A-52-01：字面量，裸拼无长度前缀）
SEQ_DOMAIN_SEP = b"VIBELOOM_SEQ_V1"        # 15B

assert len(DOMAIN_SEP) == 17, len(DOMAIN_SEP)
assert len(FRAME_DOMAIN_SEP) == 17, len(FRAME_DOMAIN_SEP)
assert len(SEQ_DOMAIN_SEP) == 15, len(SEQ_DOMAIN_SEP)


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
    """BTreeMap：varint 长度 + 按 key 的 UTF-8 裸字节序逐项 (key, value)。"""
    ordered = sorted(items, key=lambda kv: kv[0].encode("utf-8"))
    out = varint(len(ordered))
    for k, v in ordered:
        out += enc_key(k) + enc_val(v)
    return out


# ---------- 世界投影 / 逻辑哈希 ----------
class NodeSpec:
    def __init__(self, node_id, kind, params, inputs=None):
        self.node_id = node_id
        self.kind = kind
        self.params = params
        self.inputs = inputs or {}

    def enc(self):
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
        return (
            canon_str(self.from_node)
            + canon_str(self.from_port)
            + canon_str(self.to_node)
            + canon_str(self.to_port)
        )


def projection(nodes, edges, tick, eval_mode=0, rng_state=0):
    out = btree([(n.node_id, n) for n in nodes], canon_str, lambda n: n.enc())
    out += btree([(e.link_id, e) for e in edges], canon_str, lambda e: e.enc())
    out += le_u32(eval_mode)
    out += le_u64(rng_state)
    out += le_u64(tick)
    out += btree([], canon_str, canon_str)  # pending 空
    return out


def logical_hash(schema_version, proj_bytes):
    return "0x" + hashlib.sha256(DOMAIN_SEP + le_u32(schema_version) + proj_bytes).hexdigest()


# ---------- 时间轴 / 视野锥（独立实现，docs/51 §2.3/§2.4） ----------
def interp(v_lo, v_hi, t_lo, t_hi, t):
    """v = v_lo + floor((v_hi - v_lo) * (t - t_lo) / (t_hi - t_lo))。

    本场景分母 `t_hi - t_lo > 0` 恒成立；Python `//` 对正除数即向 −∞ 取整，
    与 Rust `i128::div_euclid` 等价（负被除数已用 `selftest_div` 显式自检）。
    """
    den = t_hi - t_lo
    assert den > 0, den
    return v_lo + ((v_hi - v_lo) * (t - t_lo)) // den


def selftest_div():
    # docs/51 FV-P3-17：负数跨零必须向下取整（−7 + div_euclid(14,3) = −3；7 + div_euclid(−14,3) = 2）
    assert interp(-7, 7, 0, 3, 1) == -3, interp(-7, 7, 0, 3, 1)
    assert interp(7, -7, 0, 3, 1) == 2, interp(7, -7, 0, 3, 1)
    # 整数乘性锥判据辅助自检：乘积不含除法
    assert 1100 * 4000 <= 3000 * 1500


def axis_and_sign(eye, target):
    d = [target[i] - eye[i] for i in range(3)]
    a = [abs(x) for x in d]
    best = 0
    for i in (1, 2):
        if a[i] > a[best]:  # 严格大于 → 平局按 x→y→z
            best = i
    if a[best] == 0:
        return None
    return best, (1 if d[best] > 0 else -1)


def in_view(eye, target, far, half_span, q):
    r = axis_and_sign(eye, target)
    assert r is not None
    a, s = r
    d = (q[a] - eye[a]) * s
    if d < 0 or d > far:
        return False
    for b in range(3):
        if b == a:
            continue
        if abs(q[b] - eye[b]) * far > half_span * d:
            return False
    return True


def box_center(params):
    return [params["x"] + (params["sx"] >> 1), params["y"] + (params["sy"] >> 1),
            params["z"] + (params["sz"] >> 1)]


def pose_at(keyframes, base_eye, base_tanget, t):
    """keyframes: [(node_id, t, eye, target)]；排序键 (t, NodeId 字节序)。"""
    ks = sorted(keyframes, key=lambda k: (k[1], k[0].encode("utf-8")))
    if not ks:
        return base_eye, base_tanget
    if t <= ks[0][1]:
        return list(ks[0][2]), list(ks[0][3])
    if t >= ks[-1][1]:
        return list(ks[-1][2]), list(ks[-1][3])
    lo = 0
    for i, k in enumerate(ks):
        if k[1] <= t:
            lo = i
        else:
            break
    hi = lo + 1
    a, b = ks[lo], ks[hi]
    eye = [interp(a[2][i], b[2][i], a[1], b[1], t) for i in range(3)]
    tgt = [interp(a[3][i], b[3][i], a[1], b[1], t) for i in range(3)]
    return eye, tgt


# ---------- 帧 / 序列哈希（docs/53 §4.1） ----------
def frame_projection(compositor, t, width, height, camera, eye, target, axis, visible, source_hash):
    return (
        canon_str(compositor)
        + le_i64(t)
        + le_i64(width)
        + le_i64(height)
        + canon_str(camera)
        + b"".join(le_i64(v) for v in eye)      # [LeI64;3] 定长数组，不写长度
        + b"".join(le_i64(v) for v in target)
        + le_u32(axis)
        + varint(len(visible)) + b"".join(canon_str(v) for v in visible)
        + bytes.fromhex(source_hash[2:])        # LogicalHash 裸 32B
    )


def frame_hash(schema_version, proj_bytes):
    return "0x" + hashlib.sha256(
        FRAME_DOMAIN_SEP + le_u32(schema_version) + proj_bytes).hexdigest()


def seq_hash(schema_version, frame_hashes):
    pre = (SEQ_DOMAIN_SEP + le_u32(schema_version) + le_u32(len(frame_hashes))
           + b"".join(bytes.fromhex(h[2:]) for h in frame_hashes))
    return "0x" + hashlib.sha256(pre).hexdigest()


# ---------- 场景状态（docs/51 §六 / docs/55 §六） ----------
def scene_nodes():
    return [
        NodeSpec("n1", 5, {"x": 0, "y": 0, "z": 0, "sx": 1000, "sy": 1000, "sz": 200}),
        NodeSpec("n2", 6, {"radius": 200, "height": 800, "x": 500, "y": 500, "z": 200}),
        NodeSpec("n3", 8, {"x": 300, "y": 300, "z": 200, "sx": 400, "sy": 400, "sz": 100, "horizon": 3}),
        NodeSpec("n4", 9, {"x": 2000, "y": 500, "z": 1200, "tx": 500, "ty": 500, "tz": 200,
                           "far": 4000, "half_span": 3000}),
        NodeSpec("n5", 10, {"t": 0, "x": 2000, "y": 500, "z": 1200, "tx": 500, "ty": 500, "tz": 200},
                 inputs={"camera": "l1"}),
        NodeSpec("n6", 10, {"t": 200, "x": 2000, "y": 2400, "z": 1200, "tx": 500, "ty": 2400, "tz": 200},
                 inputs={"camera": "l2"}),
        NodeSpec("n7", 11, {"w": 640, "h": 360, "frames": 3, "t0": 0, "dt": 100},
                 inputs={"camera": "l3"}),
    ]


def scene_edges():
    return [
        EdgeSpec("l1", "n4", "out", "n5", "camera"),
        EdgeSpec("l2", "n4", "out", "n6", "camera"),
        EdgeSpec("l3", "n4", "out", "n7", "camera"),
    ]


def main():
    selftest_div()

    # GH-P3-00：空 World，sv=3、rng=0、tick=0、eval_mode=Edit、无节点/边/pending
    empty_proj = projection([], [], 0)
    gh_p3_00 = logical_hash(3, empty_proj)

    # H1：场景 7 节点 + 3 边、tick=2
    nodes = scene_nodes()
    edges = scene_edges()
    h1_proj = projection(nodes, edges, 2)
    h1 = logical_hash(3, h1_proj)

    # 相机 n4 的 base pose 与有效关键帧
    cam = nodes[3].params
    base_eye = [cam["x"], cam["y"], cam["z"]]
    base_tgt = [cam["tx"], cam["ty"], cam["tz"]]
    kfs = []
    for n in nodes:
        if n.kind == 10:
            p = n.params
            kfs.append((n.node_id, p["t"], [p["x"], p["y"], p["z"]], [p["tx"], p["ty"], p["tz"]]))
    comp = nodes[6].params
    boxes = [(n.node_id, box_center(n.params)) for n in nodes if n.kind == 5]

    frames = []
    for i in range(comp["frames"]):
        t = comp["t0"] + i * comp["dt"]
        eye, tgt = pose_at(kfs, base_eye, base_tgt, t)
        a, _s = axis_and_sign(eye, tgt)
        visible = [bid for bid, c in boxes if in_view(eye, tgt, cam["far"], cam["half_span"], c)]
        proj = frame_projection("n7", t, comp["w"], comp["h"], "n4", eye, tgt, a, visible, h1)
        fh = frame_hash(3, proj)
        frames.append({"i": i, "t": t, "eye": eye, "target": tgt, "axis": a,
                       "visible": visible, "proj_len": len(proj), "frame_hash": fh})
    gh_p3_04 = seq_hash(3, [f["frame_hash"] for f in frames])

    print(f"GH-P3-00 = {gh_p3_00}  (empty sv=3 projection_len={len(empty_proj)})")
    print(f"H1       = {h1}  (7 nodes + 3 edges, tick=2, projection_len={len(h1_proj)})")
    for f in frames:
        print(f"GH-P3-0{f['i'] + 1} = {f['frame_hash']}  (t={f['t']} eye={f['eye']} "
              f"target={f['target']} axis={f['axis']} visible={f['visible']} proj_len={f['proj_len']})")
    print(f"GH-P3-04 = {gh_p3_04}  (seq_hash, frames=3)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
