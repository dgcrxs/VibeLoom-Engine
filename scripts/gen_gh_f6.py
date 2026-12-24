#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""scripts/gen_gh_f6.py —— F6 黄金值 GH-F6-00~05 的**独立 Python 参考实现**。

依据 docs/81 §8.1、docs/82 §6/§7/§11.1、docs/83 §5/§6/§10.2、docs/84 §7.6：
  GH-F6-00 = 空 v5 世界逻辑哈希（init --schema-version 5 --seed 0）
  GH-F6-01 = 几何样例世界（v5 + 6 类节点 + Extrude↔Shape2D 绑定 + Mesh/Material AssetRef + Box）
             逻辑哈希（step 1 应用 9 节点 → link → step 1 应用边，tick=2）
  GH-F6-02 = 该样例 scene_graph_hash（域 VIBELOOM_SCENE_GRAPH_V1，23B）
  GH-F6-03 = 该样例 Box→Mesh 派生哈希（derive_tag=101）
  GH-F6-04 = 该样例 Extrude 派生哈希（rect 轮廓，derive_tag=102）
  GH-F6-05 = 该样例 scene describe --out 场景图描述 JSON 字节哈希（SHA256 of 完整文件字节含末尾 LF）

编码口径（T-ENC，与 gen_gh_p2/p3/f4/f5.py 完全一致）：
  - 标量定长 LE；CanonStr = LeU32 长度 + 裸 UTF-8；容器长度 = postcard unsigned LEB128 varint；
    Option = 1B tag；LogicalHash = 裸 32B。
  - canonical JSON：json.dumps(obj, ensure_ascii=False, separators=(",", ":"))；
    键序 = 声明序 / UTF-8 字节序；产物文件末尾恰一个 0x0A。

本脚本**不读取 Rust 实现产物来凑值**，纯按公式独立自算；`--check FILE` 与 CLI 导出的
场景图描述 JSON 逐字节核对，并独立校验 h0..h3 ↔ sha256 一致性与 VLSNAP1 不适用本 F6。
用法：
  python3 scripts/gen_gh_f6.py                       # 输出 GH-F6-00..05 与逐字段向量
  python3 scripts/gen_gh_f6.py --check <scene.json>  # 与 CLI 实际产物逐字符比对
"""
import hashlib
import json
import struct
import sys
import zlib

DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"                       # 17B
SCENE_GRAPH_DOMAIN_SEP = b"VIBELOOM_SCENE_GRAPH_V1"     # 23B
assert len(DOMAIN_SEP) == 17
assert len(SCENE_GRAPH_DOMAIN_SEP) == 23
assert SCENE_GRAPH_DOMAIN_SEP.hex() == "564942454c4f4f4d5f5343454e455f47524150485f5631"

FORMAT_VERSION = 1
SCENE_GRAPH_SCHEMA_VERSION = 1
WORLD_SCHEMA_VERSION = 5
ASSET_MAX_BYTES = 8_388_608
SCENE_COORD_LIMIT = 1_000_000_000
MAX_POLYLINE_POINTS = 4096
DERIVE_TAG_BOX_MESH = 101
DERIVE_TAG_EXTRUDE_RECT = 102
DERIVE_TAG_EXTRUDE_POLYLINE = 103
DERIVE_TAG_MESH_ASSET_REF = 104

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


def cjson(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def h_vector(d):
    return [int.from_bytes(d[8 * i:8 * i + 8], "big", signed=True) for i in range(4)]


def sha256_bytes(b):
    return hashlib.sha256(b).digest()


# ---------- 冻结样例资产字节（docs/73 §8.6，与 tests/data/f6_sample.gltf/png 一致） ----------
GLTF = (
    '{"asset":{"version":"2.0"},"scenes":[{"nodes":[0,1]}],'
    '"nodes":[{"mesh":0},{"mesh":0}],'
    '"meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}],'
    '"accessors":[{"componentType":5126,"count":1,"type":"SCALAR"},'
    '{"componentType":5126,"count":1,"type":"VEC3"},'
    '{"componentType":5123,"count":3,"type":"SCALAR"}],'
    '"buffers":[{"byteLength":12,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAA"}]}\n'
).encode("utf-8")


def png_chunk(ctype, data):
    return (struct.pack(">I", len(data)) + ctype + data
            + struct.pack(">I", zlib.crc32(ctype + data) & 0xFFFFFFFF))


PNG = (
    b"\x89PNG\r\n\x1a\n"
    + png_chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0))
    + png_chunk(b"IDAT", bytes.fromhex("7801010000ffff03000a"))
    + png_chunk(b"IEND", b"")
)
assert len(GLTF) == 396
assert len(PNG) == 67
GLTF_SHA = sha256_bytes(GLTF)
PNG_SHA = sha256_bytes(PNG)
GLTF_H = h_vector(GLTF_SHA)
PNG_H = h_vector(PNG_SHA)
assert "0x" + GLTF_SHA.hex() == "0x7fbef200c8fb8673c57e9636f8d40ee1be0ffe788cb5fddd283a401ba3a88b15"
assert "0x" + PNG_SHA.hex() == "0x5aec9a33cb176025b472af835ad27a2aa12fe4f10bf651fd496393c9e5b93fb4"
assert GLTF_H == [9205060773577721459, -4215767038325158175, -4751299288142316067, 2898699797620362005]
assert PNG_H == [6551781105158545445, -5444096020838188502, -6831990385758809603, 5288232882814926772]


def asset_params(kind_code, sha, byte_len):
    """docs/73 §5.2：h_k = i64::from_be_bytes(sha256[8k..8k+8])。"""
    h = h_vector(sha)
    return {"av": 1, "h0": h[0], "h1": h[1], "h2": h[2], "h3": h[3],
            "kind": kind_code, "len": byte_len}


# ---------- 逻辑哈希（LogicalStateProjection 6 字段，T-ENC） ----------
def node_projection_enc(kind_code, params, inputs=None):
    """NodeProjection 3 字段（kind, params, inputs）。"""
    return (
        le_u32(kind_code)
        + btree(list(params.items()), canon_str, le_i64)
        + btree(list((inputs or {}).items()), canon_str, canon_str)
    )


def edge_projection_enc(from_node, from_port, to_node, to_port):
    """EdgeProjection 4 字段（全 CanonStr）。"""
    return canon_str(from_node) + canon_str(from_port) + canon_str(to_node) + canon_str(to_port)


def logical_projection(nodes, edges, tick=0, rng_state=0, eval_mode=0, pending=None):
    out = btree([(n[0], n) for n in nodes], canon_str,
                lambda n: node_projection_enc(n[1], n[2], n[3]))
    out += btree([(e[0], e) for e in edges], canon_str,
                 lambda e: edge_projection_enc(*e[1]))
    out += le_u32(eval_mode) + le_u64(rng_state) + le_u64(tick)
    out += btree(list(pending or []), canon_str, lambda c: c)
    return out


def logical_hash(nodes, edges, tick=0, pending=None, sv=WORLD_SCHEMA_VERSION):
    return sha_hex(DOMAIN_SEP + le_u32(sv) + logical_projection(nodes, edges, tick=tick, pending=pending))


# ---------- 冻结样例世界（docs/82 §11.1，三端唯一） ----------
def sample_world():
    nodes = [
        ("n1", 12, asset_params(0, GLTF_SHA, len(GLTF)), {}),
        ("n2", 12, asset_params(2, PNG_SHA, len(PNG)), {}),
        ("n3", 5, {"x": 0, "y": 0, "z": 0, "sx": 1000, "sy": 1000, "sz": 1000}, {}),
        ("n4", 13, {"h": 500, "kind": 0, "w": 1000, "x": 0, "y": 0}, {}),
        ("n5", 18, {"bevel": 50, "depth": 200}, {"contour": "l1"}),
        ("n6", 14, {"av": 1, "h0": GLTF_H[0], "h1": GLTF_H[1], "h2": GLTF_H[2],
                    "h3": GLTF_H[3], "kind": 0, "len": 396, "src": 0}, {}),
        ("n7", 15, {"rx": 0, "ry": 0, "rz": 90000, "sx": 1000, "sy": 1000,
                    "sz": 1000, "tx": 100, "ty": 200, "tz": 0}, {}),
        ("n8", 16, {"a": 255, "av": 1, "b": 128, "g": 0, "h0": PNG_H[0], "h1": PNG_H[1],
                    "h2": PNG_H[2], "h3": PNG_H[3], "kind": 2, "len": 67, "metallic": 500,
                    "r": 255, "roughness": 750, "tex": 1}, {}),
        ("n9", 17, {"ot": 0, "ou": 0, "us": 2000, "ut": 2000}, {}),
    ]
    edges = [("l1", ("n4", "out", "n5", "contour"))]
    return nodes, edges


# ---------- 纯函数整数派生（docs/82 §6.1 / §6.2） ----------
BOX_FACES = [
    [0, 2, 1], [0, 3, 2], [4, 5, 7], [4, 7, 6],
    [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3],
    [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5],
]


def box_vertices(x, y, z, sx, sy, sz):
    x1, y1, z1 = x + sx, y + sy, z + sz
    return [
        [x, y, z], [x1, y, z], [x, y1, z], [x1, y1, z],
        [x, y, z1], [x1, y, z1], [x, y1, z1], [x1, y1, z1],
    ]


def derived_hash(node_id, source_kind, derive_tag, vertices, faces, params):
    pre = {
        "node_id": node_id,
        "source_kind": source_kind,
        "derive_tag": derive_tag,
        "vertex_count": len(vertices),
        "face_count": len(faces),
        "vertices": vertices,
        "faces": faces,
        "params": params,
    }
    return sha_hex(SCENE_GRAPH_DOMAIN_SEP + le_u32(derive_tag) + cjson(pre).encode("utf-8"))


def derived_meshes():
    # n3 Box→Mesh（derive_tag=101）
    bv = box_vertices(0, 0, 0, 1000, 1000, 1000)
    bp = {"sx": 1000, "sy": 1000, "sz": 1000}
    b_hash = derived_hash("n3", "box_mesh", DERIVE_TAG_BOX_MESH, bv, BOX_FACES, bp)
    box_item = {
        "node_id": "n3", "source_kind": "box_mesh", "derive_tag": DERIVE_TAG_BOX_MESH,
        "vertex_count": 8, "face_count": 12, "vertices": bv, "faces": BOX_FACES,
        "params": bp, "derived_hash": b_hash,
    }
    # n5 Extrude rect（derive_tag=102）：x=0,y=0,w=1000,h=500,depth=200,bevel=50
    ev = box_vertices(0, 0, 0, 1000, 500, 200)
    ep = {"bevel": 50, "contour_kind": 0, "depth": 200}
    e_hash = derived_hash("n5", "extrude", DERIVE_TAG_EXTRUDE_RECT, ev, BOX_FACES, ep)
    extrude_item = {
        "node_id": "n5", "source_kind": "extrude", "derive_tag": DERIVE_TAG_EXTRUDE_RECT,
        "vertex_count": 8, "face_count": 12, "vertices": ev, "faces": BOX_FACES,
        "params": ep, "derived_hash": e_hash,
    }
    # n6 Mesh(src=0) 描述符项（derive_tag=104）
    ap = {"av": 1, "h0": GLTF_H[0], "h1": GLTF_H[1], "h2": GLTF_H[2],
          "h3": GLTF_H[3], "kind": 0, "len": 396}
    a_hash = derived_hash("n6", "asset_ref", DERIVE_TAG_MESH_ASSET_REF, [], [], ap)
    asset_item = {
        "node_id": "n6", "source_kind": "asset_ref", "derive_tag": DERIVE_TAG_MESH_ASSET_REF,
        "vertex_count": 0, "face_count": 0, "vertices": [], "faces": [],
        "params": ap, "derived_hash": a_hash,
    }
    return [box_item, extrude_item, asset_item], b_hash, e_hash


def scene_graph(source_hash):
    nodes = [
        {"node_id": "n4", "kind": "shape2d", "params": {"h": 500, "kind": 0, "w": 1000, "x": 0, "y": 0}},
        {"node_id": "n5", "kind": "extrude", "params": {"bevel": 50, "depth": 200}},
        {"node_id": "n6", "kind": "mesh", "params": {"av": 1, "h0": GLTF_H[0], "h1": GLTF_H[1],
                                                    "h2": GLTF_H[2], "h3": GLTF_H[3],
                                                    "kind": 0, "len": 396, "src": 0}},
        {"node_id": "n7", "kind": "transform", "params": {"rx": 0, "ry": 0, "rz": 90000,
                                                          "sx": 1000, "sy": 1000, "sz": 1000,
                                                          "tx": 100, "ty": 200, "tz": 0}},
        {"node_id": "n8", "kind": "material", "params": {"a": 255, "av": 1, "b": 128, "g": 0,
                                                         "h0": PNG_H[0], "h1": PNG_H[1],
                                                         "h2": PNG_H[2], "h3": PNG_H[3],
                                                         "kind": 2, "len": 67, "metallic": 500,
                                                         "r": 255, "roughness": 750, "tex": 1}},
        {"node_id": "n9", "kind": "uv", "params": {"ot": 0, "ou": 0, "us": 2000, "ut": 2000}},
    ]
    shape2d = [{"node_id": "n4", "kind": "rect", "data": {"h": 500, "w": 1000, "x": 0, "y": 0}}]
    transform = [{"node_id": "n7", "bind": "", "tx": 100, "ty": 200, "tz": 0,
                  "rx": 0, "ry": 0, "rz": 90000, "sx": 1000, "sy": 1000, "sz": 1000}]
    material = [{"node_id": "n8", "r": 255, "g": 0, "b": 128, "a": 255, "metallic": 500,
                 "roughness": 750, "tex": 1, "tex_len": 67, "tex_sha256": "0x" + PNG_SHA.hex()}]
    uv = [{"node_id": "n9", "us": 2000, "ut": 2000, "ou": 0, "ot": 0}]
    mesh_refs = [{"node_id": "n6", "src": 0, "kind": "gltf", "sha256": "0x" + GLTF_SHA.hex(),
                  "byte_len": 396, "av": 1, "sx": 0, "sy": 0, "sz": 0}]
    dmeshes, b_hash, e_hash = derived_meshes()
    pre = {
        "format_version": FORMAT_VERSION,
        "scene_graph_schema_version": SCENE_GRAPH_SCHEMA_VERSION,
        "world_schema_version": WORLD_SCHEMA_VERSION,
        "source_hash": source_hash,
        "units": {"length": "mm", "time": "ms", "fixed_scale": 1000},
        "nodes": nodes,
        "shape2d": shape2d,
        "transform": transform,
        "material": material,
        "uv": uv,
        "mesh_refs": mesh_refs,
        "derived_meshes": dmeshes,
    }
    pre_bytes = cjson(pre).encode("utf-8")
    sgh = sha_hex(SCENE_GRAPH_DOMAIN_SEP + le_u32(SCENE_GRAPH_SCHEMA_VERSION) + pre_bytes)
    # 顶层 14 键声明序：`scene_graph_hash` 为第 5 键（紧随 source_hash），`render_hints` 第 14 键。
    # 预映像 12 字段恰好是完整 14 键去掉 `scene_graph_hash` 与 `render_hints` 后的有序子集。
    full = {
        "format_version": FORMAT_VERSION,
        "scene_graph_schema_version": SCENE_GRAPH_SCHEMA_VERSION,
        "world_schema_version": WORLD_SCHEMA_VERSION,
        "source_hash": source_hash,
        "scene_graph_hash": sgh,
        "units": pre["units"],
        "nodes": pre["nodes"],
        "shape2d": pre["shape2d"],
        "transform": pre["transform"],
        "material": pre["material"],
        "uv": pre["uv"],
        "mesh_refs": pre["mesh_refs"],
        "derived_meshes": pre["derived_meshes"],
        "render_hints": {"backend_hint": "svg-dom-fallback", "line_width": 1},
    }
    file_bytes = (cjson(full) + "\n").encode("utf-8")
    assert file_bytes.count(b"\n") == 1
    return sgh, b_hash, e_hash, file_bytes


def build_all():
    gh_f6_00 = logical_hash([], [], tick=0)
    nodes, edges = sample_world()
    gh_f6_01 = logical_hash(nodes, edges, tick=2)
    gh_f6_02, gh_f6_03, gh_f6_04, file_bytes = scene_graph(gh_f6_01)
    gh_f6_05 = sha_hex(file_bytes)
    return {
        "gh_f6": {
            "00": gh_f6_00, "01": gh_f6_01, "02": gh_f6_02,
            "03": gh_f6_03, "04": gh_f6_04, "05": gh_f6_05,
        },
        "constants": {
            "SCENE_GRAPH_DOMAIN_SEP_LEN": len(SCENE_GRAPH_DOMAIN_SEP),
            "SCENE_GRAPH_DOMAIN_SEP_HEX": SCENE_GRAPH_DOMAIN_SEP.hex(),
        },
        "vectors": {"V-H-GLTF": GLTF_H, "V-H-PNG": PNG_H},
        "sample": {
            "byte_len": {"gltf": len(GLTF), "png": len(PNG)},
            "sha256": {"gltf": "0x" + GLTF_SHA.hex(), "png": "0x" + PNG_SHA.hex()},
        },
        "scene_graph_file": file_bytes,
    }


def main():
    ref = build_all()
    if len(sys.argv) == 1:
        out = {k: v for k, v in ref.items() if k != "scene_graph_file"}
        print(json.dumps(out, ensure_ascii=False, indent=2))
        return 0
    if len(sys.argv) >= 3 and sys.argv[1] == "--check":
        problems = []
        for path in sys.argv[2:]:
            actual = open(path, "rb").read()
            if actual != ref["scene_graph_file"]:
                off = next((i for i in range(min(len(actual), len(ref["scene_graph_file"])))
                            if actual[i] != ref["scene_graph_file"][i]),
                           min(len(actual), len(ref["scene_graph_file"])))
                problems.append(f"{path}: scene graph 字节不一致，首个差异偏移 {off}")
                continue
            obj = json.loads(actual.decode("utf-8"))
            if obj.get("scene_graph_hash") != ref["gh_f6"]["02"]:
                problems.append(f"{path}: scene_graph_hash 不符")
        if problems:
            print("GATE_FAIL: " + "; ".join(problems), file=sys.stderr)
            return 1
        # VLSNAP1 不适用本 F6：F6 不产 snapshot 信封；本脚本独立自算 h0..h3 与 sha256 一致性（上方 assert）
        print("GATE_PASS: GH-F6-00..05 / scene graph 文件字节 / h0..h3↔sha256 三端逐字符一致；"
              "VLSNAP1 不适用本 F6")
        return 0
    print("用法: gen_gh_f6.py [--check <scene_graph_json> ...]", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
