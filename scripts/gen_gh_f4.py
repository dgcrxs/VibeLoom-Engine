#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""scripts/gen_gh_f4.py —— F4 黄金值 GH-F4-00~02 的**独立 Python 参考实现**。

依据 docs/62 §3.2、docs/64 §6.1/§6.2/§6.3/§6.4、docs/65 §三/§五/§六/§九：
  source_hash = SHA256( DOMAIN_SEP(17B) ‖ sv:LeU32 ‖ postcard(LogicalStateProjection) )
  frame_hash  = SHA256( FRAME_DOMAIN_SEP(17B) ‖ sv:LeU32 ‖ postcard(FrameProjection) )
  seq_hash    = SHA256( SEQ_DOMAIN_SEP(15B) ‖ sv:LeU32 ‖ frames:LeU32 ‖ 32B×frame_hash )
  scene_hash  = SHA256( SCENE_DOMAIN_SEP(17B) ‖ scene.schema_version:LeU32 ‖ postcard(SceneProjection) )

编码口径（T-ENC，与 gen_gh_p2.py/gen_gh_p3.py 一致）：
  - 标量定长 LE；CanonStr = LeU32 长度 + UTF-8 裸字节；容器长度 = postcard varint；
    Option = 1B tag(0=None/1=Some)；定长数组 [LeI64;3]/[LeI64;6] 不写长度；LogicalHash = 裸 32B。
  - 场景描述 JSON：顶层 11 键声明序、紧凑单行、末尾恰一个 LF、纯整数标量、无浮点。

本脚本**不读取 Rust 实现产物**，纯按公式独立自算；与 Rust 单测 / CLI preview 实测
逐字符一致后才允许回填 `GH_F4_*`（禁预填、禁改公式凑值）。
用法：
  python3 scripts/gen_gh_f4.py                       # 输出三源比对字段向量与黄金值
  python3 scripts/gen_gh_f4.py --check SCENE SVG      # 与 CLI 产出的 JSON/SVG 字节比对
"""
import hashlib
import json
import struct
import sys

DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"
FRAME_DOMAIN_SEP = b"VIBELOOM_FRAME_V1"
SEQ_DOMAIN_SEP = b"VIBELOOM_SEQ_V1"
SCENE_DOMAIN_SEP = b"VIBELOOM_SCENE_V1"

assert len(DOMAIN_SEP) == 17
assert len(FRAME_DOMAIN_SEP) == 17
assert len(SEQ_DOMAIN_SEP) == 15
assert len(SCENE_DOMAIN_SEP) == 17

SCENE_FORMAT_VERSION = 1
SCENE_SCHEMA_VERSION = 1
WORLD_SCHEMA_VERSION = 3
FIXED_SCALE = 1000
UNITS_LENGTH_CODE = 0
UNITS_TIME_CODE = 0
KIND_BOX_CODE = 0
MAX_RENDER_ITEMS = 4096
MAX_SVG_LINES = MAX_RENDER_ITEMS * 12

EDGES = [
    (0, 1), (1, 3), (3, 2), (2, 0),
    (4, 5), (5, 7), (7, 6), (6, 4),
    (0, 4), (1, 5), (2, 6), (3, 7),
]


# ---------- T-ENC 原语 ----------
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
    ordered = sorted(items, key=lambda kv: kv[0].encode("utf-8"))
    out = varint(len(ordered))
    for k, v in ordered:
        out += enc_key(k) + enc_val(v)
    return out


def sha_hex(pre):
    return "0x" + hashlib.sha256(pre).hexdigest()


# ---------- P3 H1 世界（7 节点 + 3 边，tick=2，sv=3） ----------
NODES = [
    ("n1", 5, {"x": 0, "y": 0, "z": 0, "sx": 1000, "sy": 1000, "sz": 200}, {}),
    ("n2", 6, {"radius": 200, "height": 800, "x": 500, "y": 500, "z": 200}, {}),
    ("n3", 8, {"x": 300, "y": 300, "z": 200, "sx": 400, "sy": 400, "sz": 100, "horizon": 3}, {}),
    ("n4", 9, {"x": 2000, "y": 500, "z": 1200, "tx": 500, "ty": 500, "tz": 200,
               "far": 4000, "half_span": 3000}, {}),
    ("n5", 10, {"t": 0, "x": 2000, "y": 500, "z": 1200, "tx": 500, "ty": 500, "tz": 200},
     {"camera": "l1"}),
    ("n6", 10, {"t": 200, "x": 2000, "y": 2400, "z": 1200, "tx": 500, "ty": 2400, "tz": 200},
     {"camera": "l2"}),
    ("n7", 11, {"w": 640, "h": 360, "frames": 3, "t0": 0, "dt": 100}, {"camera": "l3"}),
]
EDGES_H1 = [
    ("l1", "n4", "out", "n5", "camera"),
    ("l2", "n4", "out", "n6", "camera"),
    ("l3", "n4", "out", "n7", "camera"),
]


def logical_projection(nodes, edges, tick=2, eval_mode=0, rng_state=0):
    out = btree([(n[0], n) for n in nodes], canon_str, lambda n: (
        le_u32(n[1])
        + btree(list(n[2].items()), canon_str, le_i64)
        + btree(list(n[3].items()), canon_str, canon_str)
    ))
    out += btree([(e[0], e) for e in edges], canon_str, lambda e: (
        canon_str(e[1]) + canon_str(e[2]) + canon_str(e[3]) + canon_str(e[4])
    ))
    out += le_u32(eval_mode) + le_u64(rng_state) + le_u64(tick)
    out += btree([], canon_str, canon_str)  # pending 空
    return out


def source_hash_of():
    return sha_hex(DOMAIN_SEP + le_u32(WORLD_SCHEMA_VERSION) + logical_projection(NODES, EDGES_H1))


# ---------- P3 时间轴 / 视野锥（独立实现，docs/51 §2.3/§2.4） ----------
def interp(v_lo, v_hi, t_lo, t_hi, t):
    den = t_hi - t_lo
    assert den > 0
    return v_lo + ((v_hi - v_lo) * (t - t_lo)) // den


def axis_and_sign(eye, target):
    d = [target[i] - eye[i] for i in range(3)]
    a = [abs(x) for x in d]
    best = 0
    for i in (1, 2):
        if a[i] > a[best]:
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


def pose_at(keyframes, base_eye, base_target, t):
    ks = sorted(keyframes, key=lambda k: (k[1], k[0].encode("utf-8")))
    if not ks:
        return base_eye, base_target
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
    a, b = ks[lo], ks[lo + 1]
    eye = [interp(a[2][i], b[2][i], a[1], b[1], t) for i in range(3)]
    tgt = [interp(a[3][i], b[3][i], a[1], b[1], t) for i in range(3)]
    return eye, tgt


# ---------- 帧 / 序列哈希 ----------
def frame_projection(compositor, t, width, height, camera, eye, target, axis, visible, source_hash):
    return (
        canon_str(compositor) + le_i64(t) + le_i64(width) + le_i64(height)
        + canon_str(camera)
        + b"".join(le_i64(v) for v in eye)
        + b"".join(le_i64(v) for v in target)
        + le_u32(axis)
        + varint(len(visible)) + b"".join(canon_str(v) for v in visible)
        + bytes.fromhex(source_hash[2:])
    )


def frame_hash(sv, proj):
    return sha_hex(FRAME_DOMAIN_SEP + le_u32(sv) + proj)


def seq_hash(sv, hashes):
    return sha_hex(SEQ_DOMAIN_SEP + le_u32(sv) + le_u32(len(hashes))
                   + b"".join(bytes.fromhex(h[2:]) for h in hashes))


# ---------- SceneProjection 1..10 ----------
def scene_projection(scene, source_hash, frame_hash_hex, seq_hash_hex):
    ri = b""
    for item in scene["render_items"]:
        ri += canon_str(item["node_id"]) + le_u32(KIND_BOX_CODE)
        ri += b"".join(le_i64(v) for v in item["aabb"])
    cam = scene["camera"]
    cam_enc = (
        canon_str(cam["node_id"])
        + b"".join(le_i64(v) for v in cam["eye"])
        + b"".join(le_i64(v) for v in cam["target"])
        + le_i64(cam["far"]) + le_i64(cam["half_span"]) + le_u32(cam["axis"])
    )
    kf_enc = b""
    for k in scene["keyframes"]:
        kf_enc += (
            canon_str(k["node_id"]) + le_i64(k["t"])
            + b"".join(le_i64(v) for v in k["eye"])
            + b"".join(le_i64(v) for v in k["target"])
        )
    fs = scene["frame_summary"]
    fs_enc = (
        canon_str(fs["compositor"])
        + le_i64(fs["width"]) + le_i64(fs["height"]) + le_u32(fs["frames"])
        + le_i64(fs["t0"]) + le_i64(fs["dt"]) + le_i64(fs["t"])
        + varint(len(fs["visible"])) + b"".join(canon_str(v) for v in fs["visible"])
        + bytes.fromhex(frame_hash_hex[2:]) + bytes.fromhex(seq_hash_hex[2:])
    )
    return (
        le_u32(scene["format_version"])
        + le_u32(scene["world_schema_version"])
        + bytes.fromhex(source_hash[2:])
        + le_u32(UNITS_LENGTH_CODE) + le_u32(UNITS_TIME_CODE) + le_u64(FIXED_SCALE)
        + varint(len(scene["render_items"])) + ri
        + b"\x01" + cam_enc
        + varint(len(scene["keyframes"])) + kf_enc
        + b"\x01" + fs_enc
    )


def scene_hash_of(scene, source_hash, frame_hash_hex, seq_hash_hex):
    return sha_hex(
        SCENE_DOMAIN_SEP + le_u32(SCENE_SCHEMA_VERSION)
        + scene_projection(scene, source_hash, frame_hash_hex, seq_hash_hex)
    )


# ---------- 场景描述组装（顶层 11 键声明序） ----------
def build_scene(at):
    h1 = source_hash_of()
    cam = dict(next(n for n in NODES if n[0] == "n4")[2])
    base_eye = [cam["x"], cam["y"], cam["z"]]
    base_tgt = [cam["tx"], cam["ty"], cam["tz"]]
    cam_axis, _ = axis_and_sign(base_eye, base_tgt)
    kfs = []
    for nid, kind, params, _ in NODES:
        if kind == 10:
            kfs.append((nid, params["t"], [params["x"], params["y"], params["z"]],
                        [params["tx"], params["ty"], params["tz"]]))
    kfs.sort(key=lambda k: (k[1], k[0].encode("utf-8")))
    comp = dict(next(n for n in NODES if n[0] == "n7")[2])
    boxes = [(nid, params) for nid, kind, params, _ in NODES if kind == 5]
    boxes.sort(key=lambda b: b[0].encode("utf-8"))

    frame_hashes = []
    visible_at = {}
    eye_at, target_at = {}, {}
    for i in range(comp["frames"]):
        t = comp["t0"] + i * comp["dt"]
        eye, tgt = pose_at(kfs, base_eye, base_tgt, t)
        a, _ = axis_and_sign(eye, tgt)
        vis = [bid for bid, p in boxes
               if in_view(eye, tgt, cam["far"], cam["half_span"], box_center(p))]
        vis.sort(key=lambda s: s.encode("utf-8"))
        fh = frame_hash(WORLD_SCHEMA_VERSION, frame_projection(
            "n7", t, comp["w"], comp["h"], "n4", eye, tgt, a, vis, h1))
        frame_hashes.append(fh)
        visible_at[t] = vis
        eye_at[t], target_at[t] = eye, tgt
    sh = seq_hash(WORLD_SCHEMA_VERSION, frame_hashes)

    eye, tgt = eye_at[at], target_at[at]
    axis, _ = axis_and_sign(eye, tgt)
    render_items = [{"node_id": bid, "kind": "box",
                     "aabb": [p["x"], p["y"], p["z"], p["sx"], p["sy"], p["sz"]]}
                    for bid, p in boxes]
    fs = {
        "compositor": "n7",
        "width": comp["w"],
        "height": comp["h"],
        "frames": comp["frames"],
        "t0": comp["t0"],
        "dt": comp["dt"],
        "t": at,
        "visible": visible_at[at],
        "frame_hash": frame_hashes[at // comp["dt"]],
        "seq_hash": sh,
    }
    scene = {
        "format_version": SCENE_FORMAT_VERSION,
        "schema_version": SCENE_SCHEMA_VERSION,
        "world_schema_version": WORLD_SCHEMA_VERSION,
        "source_hash": h1,
        "scene_hash": "",
        "units": {"length": "mm", "time": "ms", "fixed_scale": FIXED_SCALE},
        "render_items": render_items,
        "camera": {"node_id": "n4", "eye": base_eye, "target": base_tgt,
                   "far": cam["far"], "half_span": cam["half_span"], "axis": cam_axis},
        "keyframes": [{"node_id": k[0], "t": k[1], "eye": k[2], "target": k[3]} for k in kfs],
        "frame_summary": fs,
        "render_settings": {"backend_hint": "auto", "background": [0, 0, 0]},
    }
    scene["scene_hash"] = scene_hash_of(scene, h1, fs["frame_hash"], fs["seq_hash"])
    assert axis in (0, 1, 2)
    return scene


def scene_json_bytes(scene):
    text = json.dumps(scene, separators=(",", ":"), ensure_ascii=False) + "\n"
    return text.encode("utf-8")


# ---------- SVG 线框（与 observe::svg 同源算法，docs/64 §6.4） ----------
def svg_pad(span):
    p = span // 10
    return 1 if p < 1 else p


def svg_view_box(scene):
    items = scene["render_items"]
    if not items:
        return "0 0 1000 1000"
    lo = [min(it["aabb"][k] for it in items) for k in range(3)]
    hi = [max(it["aabb"][k] + it["aabb"][3 + k] for it in items) for k in range(3)]
    span_x = hi[0] - lo[0]
    span_y = hi[1] - lo[1]
    pad_x = svg_pad(span_x)
    pad_y = svg_pad(span_y)
    return f"{lo[0] - pad_x} {lo[1] - pad_y} {span_x + 2 * pad_x} {span_y + 2 * pad_y}"


def svg_bytes(scene):
    vb = svg_view_box(scene)
    vis = set(scene["frame_summary"]["visible"]) if scene["frame_summary"] else set()
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" '
        f'data-source-hash="{scene["source_hash"]}" data-scene-hash="{scene["scene_hash"]}" '
        f'data-render-items="{len(scene["render_items"])}" data-visible="{len(vis)}" '
        f'data-fixed-scale="{FIXED_SCALE}">\n'
    ]
    lines = 0
    for item in scene["render_items"]:
        x, y, z, sx, sy, sz = item["aabb"]
        vs = [
            (x, y), (x + sx, y), (x, y + sy), (x + sx, y + sy),
            (x, y), (x + sx, y), (x, y + sy), (x + sx, y + sy),
        ]
        stroke, width = ("#000000", 2) if item["node_id"] in vis else ("#9ca3af", 1)
        for i, j in EDGES:
            a, b = vs[i], vs[j]
            out.append(f'<line x1="{a[0]}" y1="{a[1]}" x2="{b[0]}" y2="{b[1]}" '
                       f'stroke="{stroke}" stroke-width="{width}"/>\n')
            lines += 1
            assert lines <= MAX_SVG_LINES
    out.append("</svg>\n")
    return "".join(out).encode("utf-8")


def main():
    assert interp(-7, 7, 0, 3, 1) == -3
    assert interp(7, -7, 0, 3, 1) == 2
    s0 = build_scene(0)
    s100 = build_scene(100)
    j0, j100 = scene_json_bytes(s0), scene_json_bytes(s100)
    v0, v100 = svg_bytes(s0), svg_bytes(s100)
    assert len(j0) <= 1_048_576
    assert b"." not in j0  # FV-F4-11：无浮点 token（0x 哈希内不会有小数点）

    gh_f4_00 = s0["scene_hash"]
    gh_f4_00_json = sha_hex(j0)
    gh_f4_01_frame = s100["frame_summary"]["frame_hash"]
    gh_f4_01_scene = s100["scene_hash"]
    gh_f4_02_svg = sha_hex(v0)

    if len(sys.argv) >= 3 and sys.argv[1] == "--check":
        got_j = open(sys.argv[2], "rb").read()
        got_v = open(sys.argv[3], "rb").read()
        ok = (got_j == j0 and got_v == v0)
        print(f"THREE_SOURCE_CHECK={'PASS' if ok else 'FAIL'} (at=0, H1 golden)")
        if not ok:
            print(f"  expect_json_sha={sha_hex(j0)} got_json_sha={sha_hex(got_j)}")
            print(f"  expect_svg_sha ={sha_hex(v0)} got_svg_sha ={sha_hex(got_v)}")
        return 0 if ok else 1

    print(f"FV-F4-01: SCENE_DOMAIN_SEP={SCENE_DOMAIN_SEP.decode()} len={len(SCENE_DOMAIN_SEP)} "
          f"hex={SCENE_DOMAIN_SEP.hex()}")
    print(f"FV-F4-02: format_version={SCENE_FORMAT_VERSION} schema_version={SCENE_SCHEMA_VERSION} "
          f"world_schema_version={WORLD_SCHEMA_VERSION}")
    print(f"FV-F4-03: source_hash={s0['source_hash']}")
    print(f"FV-F4-04: units_length={UNITS_LENGTH_CODE} units_time={UNITS_TIME_CODE} "
          f"fixed_scale={FIXED_SCALE}")
    print(f"FV-F4-05..08: render_items={len(s0['render_items'])} keyframes={len(s0['keyframes'])} "
          f"visible(at=0)={s0['frame_summary']['visible']}")
    print(f"FV-F4-11: json_len(at=0)={len(j0)} json_sha={gh_f4_00_json}")
    print(f"FV-F4-13: svg_len(at=0)={len(v0)} svg_sha={gh_f4_02_svg}")
    print(f"GH_F4_00_SCENE_HASH = {gh_f4_00}")
    print(f"GH_F4_00_JSON_SHA256 = {gh_f4_00_json}")
    print(f"GH_F4_01_FRAME_HASH = {gh_f4_01_frame} (expect GH-P3-02)")
    print(f"GH_F4_01_SCENE_HASH = {gh_f4_01_scene}")
    print(f"GH_F4_02_SVG_SHA256 = {gh_f4_02_svg}")
    print(f"GH_F4_00_JSON_AT100_SHA256 = {sha_hex(j100)}")
    print(f"GH_F4_00_SVG_AT100_SHA256 = {sha_hex(v100)}")
    assert gh_f4_01_frame == "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae"
    return 0


if __name__ == "__main__":
    sys.exit(main())
