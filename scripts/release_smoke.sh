#!/usr/bin/env bash
# scripts/release_smoke.sh —— VibeLoom v0.6.0 发布冒烟 / CI 硬门禁
# 用法: ./scripts/release_smoke.sh [vloom二进制路径，默认 ./target/release/vloom]
# 退出码: 0=GATE_PASS；非0=GATE_FAIL（可直接作 CI gate）
#
# 口径变更（docs/40 §6 → docs/52 §八，已登记）：
#   `init` 默认 schema_version 1 → 2 → 3；GH-01/GH-04 属 v0.1(sv=1)、GH-02 属 v0.2(sv=2)，
#   v0.6.0（docs/72 C-1/C-3 + docs/81 C-9/C-11）：`init` 默认 sv=5 → GH-F6-00；
#   sv=1|2|3|4 复现旧黄金值（sv=4 → GH-F5-00），越界 6 → ERR_SCHEMA_INVALID；F6 场景几何门禁 GH-F6-00~05。
set -euo pipefail

BIN="${1:-./target/release/vloom}"
GH01="0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1"
GH02="0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984"
GH04="0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782"
GHP201="0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06"
GHP202="0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56"
GHP203="0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c"
GHP204="0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5"
GHP300="0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274"
GHP301="0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c"
GHP302="0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae"
GHP303="0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5"
GHP304="0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee"
GHF500="0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad"
GHF501="0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a"
GHF502="0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc"
GHF503="0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e"
GHF504="0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a"
GHF600="0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed"
GHF601="0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c"
GHF602="0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b"
GHF603="0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb"
GHF604="0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f"
GHF605="0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96"
W="$(mktemp -d /tmp/vloom_smoke.XXXXXX)"
trap 'rm -rf "$W"' EXIT

fail() { echo "GATE_FAIL: $*" >&2; exit 1; }

[ -x "$BIN" ] || fail "binary not found or not executable: $BIN"
"$BIN" --version | grep -q '0.6.0' || fail "version mismatch (expect 0.6.0, F6 版本升级)"

# 1) init --schema-version 1 -> GH-01（v0.1 黄金值回归）
W1="$W/v1"; mkdir -p "$W1"
out="$("$BIN" init --world "$W1" --seed 0 --schema-version 1 --json)"
echo "$out" | grep -q "$GH01" || fail "GH-01 mismatch: $out"

# 2) node add -> QUEUED
out="$("$BIN" node add --world "$W1" --type const --params value=5 --json)"
echo "$out" | grep -q '"code":"QUEUED"' || fail "node add not QUEUED: $out"

# 3) step --ticks 1 -> GH-04
out="$("$BIN" step --world "$W1" --ticks 1 --json)"
echo "$out" | grep -q "$GH04" || fail "GH-04 mismatch: $out"

# 4) hash -> GH-04
out="$("$BIN" hash --world "$W1" --json)"
echo "$out" | grep -q "$GH04" || fail "hash mismatch: $out"

# 5) snapshot save
out="$("$BIN" snapshot save --world "$W1" --tag base --json)"
echo "$out" | grep -q 'SNAPSHOT_OK' || fail "snapshot save failed: $out"

# 6) verify CI 硬门禁 + 零副作用（v0.1 门禁不退化）
before="$(sha256sum "$W1/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$W1" --scenario save-step-restore --json)"
echo "$out" | grep -q '"passed":true' || fail "verify passed!=true: $out"
after="$(sha256sum "$W1/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify mutated world.bin (non-deterministic side effect)"

# 7) P2 冒烟：init --schema-version 2 → GH-02；5 节点 + 规则 → GH-P2-01/02/03/04
W2="$W/v2"; mkdir -p "$W2"
out="$("$BIN" init --world "$W2" --seed 0 --schema-version 2 --json)"
echo "$out" | grep -q "$GH02" || fail "GH-02 mismatch (--schema-version 2): $out"
"$BIN" node add --world "$W2" --type box   --params x=0    --params y=0   --params z=0   --params sx=1000 --params sy=1000 --params sz=200   --json >/dev/null
"$BIN" node add --world "$W2" --type box   --params x=1000 --params y=0   --params z=0   --params sx=1000 --params sy=1000 --params sz=400   --json >/dev/null
"$BIN" node add --world "$W2" --type actor --params radius=200 --params height=800 --params x=500 --params y=500 --params z=200           --json >/dev/null
"$BIN" node add --world "$W2" --type move  --params dx=500 --params dy=0 --params step_max=300 --params fall_dz=100                        --json >/dev/null
"$BIN" node add --world "$W2" --type goal  --params x=1200 --params y=300 --params z=400 --params sx=600 --params sy=400 --params sz=100 --params horizon=3 --json >/dev/null
out="$("$BIN" step --world "$W2" --ticks 1 --json)"
echo "$out" | grep -q "$GHP201" || fail "GH-P2-01 mismatch: $out"
"$BIN" link --world "$W2" --from n3 --to n4 --input actor --json >/dev/null
out="$("$BIN" step --world "$W2" --ticks 1 --json)"
echo "$out" | grep -q "$GHP202" || fail "GH-P2-02 mismatch: $out"
out="$("$BIN" validate --world "$W2" --json)"
echo "$out" | grep -q '"code":"VALIDATE_OK"' || fail "validate not OK: $out"
out="$("$BIN" step --world "$W2" --ticks 1 --json)"
echo "$out" | grep -q "$GHP203" || fail "GH-P2-03 mismatch: $out"
out="$("$BIN" node set-param --world "$W2" --id n2 --param z=300 --json)"
echo "$out" | grep -q '"code":"QUEUED"' || fail "set-param not QUEUED: $out"
out="$("$BIN" step --world "$W2" --ticks 1 --json)"
echo "$out" | grep -q "$GHP204" || fail "GH-P2-04 mismatch: $out"

# 8) P2 硬门禁场景（自包含，不触碰 --world）
before="$(sha256sum "$W2/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$W2" --scenario p2-cross-domain --json)"
echo "$out" | grep -q '"passed":true' || fail "verify p2-cross-domain passed!=true: $out"
after="$(sha256sum "$W2/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify p2-cross-domain mutated world.bin"

# 9) P3 冒烟：显式 init sv=3 → GH-P3-00；7 节点 + 3 边 → export GH-P3-01~04；verify p3 硬门禁
W3="$W/v3"; mkdir -p "$W3"
out="$("$BIN" init --world "$W3" --seed 0 --schema-version 3 --json)"
echo "$out" | grep -q "$GHP300" || fail "GH-P3-00 mismatch (sv=3): $out"
"$BIN" node add --world "$W3" --type box        --params x=0    --params y=0    --params z=0    --params sx=1000 --params sy=1000 --params sz=200                             --json >/dev/null
"$BIN" node add --world "$W3" --type actor      --params radius=200 --params height=800 --params x=500 --params y=500 --params z=200                                         --json >/dev/null
"$BIN" node add --world "$W3" --type goal       --params x=300  --params y=300  --params z=200  --params sx=400  --params sy=400  --params sz=100 --params horizon=3           --json >/dev/null
"$BIN" node add --world "$W3" --type camera     --params x=2000 --params y=500  --params z=1200 --params tx=500 --params ty=500 --params tz=200 --params far=4000 --params half_span=3000 --json >/dev/null
"$BIN" node add --world "$W3" --type keyframe   --params t=0    --params x=2000 --params y=500  --params z=1200 --params tx=500 --params ty=500 --params tz=200              --json >/dev/null
"$BIN" node add --world "$W3" --type keyframe   --params t=200  --params x=2000 --params y=2400 --params z=1200 --params tx=500 --params ty=2400 --params tz=200             --json >/dev/null
"$BIN" node add --world "$W3" --type compositor --params w=640  --params h=360  --params frames=3 --params t0=0 --params dt=100                                               --json >/dev/null
"$BIN" step --world "$W3" --ticks 1 --json >/dev/null
"$BIN" link --world "$W3" --from n4 --to n5 --input camera --json >/dev/null
"$BIN" link --world "$W3" --from n4 --to n6 --input camera --json >/dev/null
"$BIN" link --world "$W3" --from n4 --to n7 --input camera --json >/dev/null
"$BIN" step --world "$W3" --ticks 1 --json >/dev/null
# CLI 分次提交的 link 由事件派生 cmd 序号（c8/c9/c10）→ 应用序按 CmdId 字节序（c10<c8<c9），
# 故边 id 与自包含场景不同 → CLI 侧断言形状/确定性/零污染，绝对黄金值由 verify 自包含场景断言（docs/56 D-04）。
out="$("$BIN" export --world "$W3" --compositor n7 --out "$W/p3a.json" --json)"
echo "$out" | grep -q '"code":"EXPORT_OK"' || fail "export not EXPORT_OK: $out"
echo "$out" | grep -q '"frames":3' || fail "export frames!=3: $out"
out2="$("$BIN" export --world "$W3" --compositor n7 --out "$W/p3b.json" --json)"
cmp -s "$W/p3a.json" "$W/p3b.json" || fail "两次 export 字节不同"
echo "$out" | grep -q '"seq_hash":"' || fail "export missing seq_hash: $out"
echo "$out2" | grep -q "$(printf '%s' "$out" | sed -E 's/.*"seq_hash":"(0x[0-9a-f]+)".*/\1/')" || fail "两次 export seq_hash 不同"
out="$("$BIN" frame --world "$W3" --compositor n7 --at 100 --json)"
echo "$out" | grep -q '"code":"FRAME_OK"' || fail "frame not FRAME_OK: $out"
echo "$out" | grep -q '"eye":\[2000,1450,1200\]' || fail "frame(at=100) eye mismatch: $out"
out="$("$BIN" validate --world "$W3" --json)"
echo "$out" | grep -q '"code":"VALIDATE_OK"' || fail "P3 validate not OK: $out"
echo "$out" | grep -q '"all_passed":true' || fail "P3 validate not all_passed: $out"
before="$(sha256sum "$W3/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$W3" --scenario p3-timeline-video --json)"
echo "$out" | grep -q '"passed":true' || fail "verify p3-timeline-video passed!=true: $out"
for g in "$GHP301" "$GHP302" "$GHP303" "$GHP304"; do
  echo "$out" | grep -q "$g" || fail "verify p3-timeline-video 缺黄金值 $g: $out"
done
after="$(sha256sum "$W3/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify p3-timeline-video mutated world.bin"

# 10) F4 只读 preview（GH-F4-00~02 + 双产物确定性 + 零污染 + 独立 Python 三源一致）
before="$(sha256sum "$W3/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" preview --world "$W3" --compositor n7 --at 100 \
  --scene-out "$W/f4a.json" --svg-out "$W/f4a.svg" --json)"
echo "$out" | grep -q '"code":"PREVIEW_OK"' || fail "preview not PREVIEW_OK: $out"
out2="$("$BIN" preview --world "$W3" --compositor n7 --at 100 \
  --scene-out "$W/f4b.json" --svg-out "$W/f4b.svg" --json)"
cmp -s "$W/f4a.json" "$W/f4b.json" || fail "两次 preview scene-out 字节不同"
cmp -s "$W/f4a.svg" "$W/f4b.svg" || fail "两次 preview svg-out 字节不同"
python3 - "$W/f4a.json" "$out" <<'PY' || fail "data.scene 与 scene-out 不逐字节相等"
import json,sys
raw=open(sys.argv[1],'rb').read()
stdout=json.loads(sys.argv[2])
scene=json.dumps(stdout['data']['scene'],separators=(',',':'),ensure_ascii=False)
# stdout 的 data.scene 以结构体固定键序序列化，与文件去掉末尾 LF 后逐字节相同
import sys
sys.exit(0 if raw == (scene+'\n').encode() else 1)
PY
out="$("$BIN" verify --world "$W3" --scenario f4-readonly-preview --json)"
echo "$out" | grep -q '"passed":true' || fail "verify f4-readonly-preview passed!=true: $out"
after="$(sha256sum "$W3/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "preview/verify f4 mutated world.bin"
python3 scripts/gen_gh_f4.py --check tests/golden/gh_f4_at0.scene.json tests/golden/gh_f4_at0.scene.svg \
  | grep -q 'THREE_SOURCE_CHECK=PASS' || fail "GH-F4 三源比对失败"

# 11) F6 冒烟：默认 init（sv=5）→ GH-F6-00；越界 6 → ERR_SCHEMA_INVALID 且不建目录
W6="$W/v6_default"; mkdir -p "$W6"
out="$("$BIN" init --world "$W6" --seed 0 --json)"
echo "$out" | grep -q "$GHF600" || fail "GH-F6-00 mismatch (default sv=5): $out"
W7="$W/v6_bad"
out="$("$BIN" init --world "$W7" --seed 0 --schema-version 6 --json || true)"
echo "$out" | grep -q 'ERR_SCHEMA_INVALID' || fail "init --schema-version 6 未被拒: $out"
[ ! -e "$W7/.vibeloom" ] || fail "init --schema-version 6 不得创建 .vibeloom"

# 12) F5 冒烟：显式 sv=4 → GH-F5-00；三资产导入 → step → manifest → bundle export/verify/replay + GH-F5 三端一致
W4="$W/v4"; mkdir -p "$W4"
out="$("$BIN" init --world "$W4" --seed 0 --schema-version 4 --json)"
echo "$out" | grep -q "$GHF500" || fail "GH-F5-00 mismatch (sv=4): $out"
for kind in gltf obj png; do
  out="$("$BIN" asset import --world "$W4" --file "tests/data/f5_sample.${kind}" --json)"
  echo "$out" | grep -q '"code":"ASSET_OK"' || fail "asset import ${kind} 失败: $out"
done
out="$("$BIN" step --world "$W4" --ticks 1 --json)"
echo "$out" | grep -q "$GHF501" || fail "GH-F5-01 mismatch: $out"
out="$("$BIN" asset manifest --world "$W4" --out "$W/f5_manifest.json" --json)"
echo "$out" | grep -q "$GHF502" || fail "GH-F5-02 mismatch: $out"
out="$("$BIN" bundle export --world "$W4" --out "$W/f5_bundle.json" --json)"
echo "$out" | grep -q "$GHF503" || fail "GH-F5-03 mismatch: $out"
cmp -s "$W/f5_manifest.json" tests/data/f5_sample.manifest.json || fail "manifest 与黄金样例字节不同"
cmp -s "$W/f5_bundle.json" tests/data/f5_sample.bundle.json || fail "bundle 与黄金样例字节不同"
out="$("$BIN" bundle verify --bundle "$W/f5_bundle.json" --json)"
echo "$out" | grep -q '"verified":true' || fail "bundle verify 失败: $out"
out="$("$BIN" bundle replay --bundle "$W/f5_bundle.json" --expect "$GHF501" --json)"
echo "$out" | grep -q "$GHF504" || fail "GH-F5-04 mismatch: $out"
before="$(sha256sum "$W4/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$W4" --scenario f5-asset-bundle --json)"
echo "$out" | grep -q '"passed":true' || fail "verify f5-asset-bundle passed!=true: $out"
after="$(sha256sum "$W4/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify f5-asset-bundle mutated world.bin"
python3 scripts/gen_gh_f5.py --check tests/data/f5_sample.manifest.json tests/data/f5_sample.bundle.json \
  | grep -q 'GATE_PASS' || fail "GH-F5 三端比对失败"

# 13) F6 快路径：init v5 → 6 类节点 → scene describe → scene mesh → GH-F6-00~05 + 三端一致
WF6="$W/f6_geom"; mkdir -p "$WF6"
out="$("$BIN" init --world "$WF6" --seed 0 --schema-version 5 --json)"
echo "$out" | grep -q "$GHF600" || fail "GH-F6-00 mismatch: $out"
"$BIN" asset import --world "$WF6" --file tests/data/f6_sample.gltf --json >/dev/null
"$BIN" asset import --world "$WF6" --file tests/data/f6_sample.png --json >/dev/null
"$BIN" node add --world "$WF6" --type box --params x=0 --params y=0 --params z=0 --params sx=1000 --params sy=1000 --params sz=1000 --json >/dev/null
"$BIN" node add --world "$WF6" --type shape2d --params h=500 --params kind=0 --params w=1000 --params x=0 --params y=0 --json >/dev/null
"$BIN" node add --world "$WF6" --type extrude --params bevel=50 --params depth=200 --json >/dev/null
"$BIN" node add --world "$WF6" --type mesh --params av=1 --params h0=9205060773577721459 --params h1=-4215767038325158175 --params h2=-4751299288142316067 --params h3=2898699797620362005 --params kind=0 --params len=396 --params src=0 --json >/dev/null
"$BIN" node add --world "$WF6" --type transform --params rx=0 --params ry=0 --params rz=90000 --params sx=1000 --params sy=1000 --params sz=1000 --params tx=100 --params ty=200 --params tz=0 --json >/dev/null
"$BIN" node add --world "$WF6" --type material --params a=255 --params av=1 --params b=128 --params g=0 --params h0=6551781105158545445 --params h1=-5444096020838188502 --params h2=-6831990385758809603 --params h3=5288232882814926772 --params kind=2 --params len=67 --params metallic=500 --params r=255 --params roughness=750 --params tex=1 --json >/dev/null
"$BIN" node add --world "$WF6" --type uv --params ot=0 --params ou=0 --params us=2000 --params ut=2000 --json >/dev/null
"$BIN" step --world "$WF6" --ticks 1 --json >/dev/null
"$BIN" link --world "$WF6" --from n4 --to n5 --input contour --json >/dev/null
out="$("$BIN" step --world "$WF6" --ticks 1 --json)"
echo "$out" | grep -q "$GHF601" || fail "GH-F6-01 mismatch: $out"
out="$("$BIN" scene describe --world "$WF6" --out "$W/f6_scene.json" --json)"
echo "$out" | grep -q "$GHF602" || fail "GH-F6-02 mismatch: $out"
out="$("$BIN" scene mesh --world "$WF6" --json)"
echo "$out" | grep -q "$GHF603" || fail "GH-F6-03 mismatch: $out"
echo "$out" | grep -q "$GHF604" || fail "GH-F6-04 mismatch: $out"
cmp -s "$W/f6_scene.json" tests/data/f6_sample.scene_graph.json || fail "scene describe 与黄金场景图字节不同"
before="$(sha256sum "$WF6/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$WF6" --scenario f6-scene-geometry --json)"
echo "$out" | grep -q '"passed":true' || fail "verify f6-scene-geometry passed!=true: $out"
for g in "$GHF600" "$GHF601" "$GHF602" "$GHF603" "$GHF604" "$GHF605"; do
  echo "$out" | grep -q "$g" || fail "verify f6-scene-geometry 缺黄金值 $g: $out"
done
after="$(sha256sum "$WF6/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify f6-scene-geometry mutated world.bin"
python3 scripts/gen_gh_f6.py --check "$W/f6_scene.json" | grep -q 'GATE_PASS' || fail "GH-F6 三端比对失败"

echo "GATE_PASS (GH-01/GH-02/GH-04 + GH-P2-01..04 + GH-P3-00..04 + GH-F4-00..02 + GH-F5-00..04 + GH-F6-00..05 matched, validate OK, verify all 6 scenarios passed, zero side-effect)"
