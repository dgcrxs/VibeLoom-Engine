#!/usr/bin/env bash
# QA 独立验证脚本 09：F6 最小 2D/3D 场景、几何与材质模型（docs/81 AC-F6-01..30，docs/84 §7.2）
# 纯 CLI 黑盒 + gen_gh_f6.py 三端逐字符比对 + 三静态门禁，零 Rust 单测依赖。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
DATA="$ROOT/tests/data"
BASE="/tmp/qa_f6_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
code() { $V "$@" 2>/dev/null | jget "d['code']"; }
run(){ OUT=$($V "$@" 2>/dev/null); EC=$?; }
tree(){ (cd "$1" && find . -type f | sort | while read -r f; do printf '%s %s\n' "$f" "$(sha256sum "$f" | awk '{print $1}')"; done); }

GH00=0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed
GH01=0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c
GH02=0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b
GH03=0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb
GH04=0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f
GH05=0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96

echo "########## F6-01 版本矩阵与空 v5 世界 ##########"
eq "CLI 版本 0.6.0" "vloom 0.6.0" "$($V --version)"
W="$BASE/w"; mkdir -p "$W"
eq "默认 init → GH-F6-00" "$GH00" "$($V --world "$W" init --seed 0 | jget "d['data']['hash']")"
eq "默认 schema_version=5" "5" "$($V --world "$W" hash | jget "d['data']['schema_version']")"
WBAD="$BASE/bad6"; mkdir -p "$WBAD"
run --world "$WBAD" init --schema-version 6
eq "init --schema-version 6 → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
if [ -e "$WBAD/.vibeloom" ]; then no "越界版本不得建目录"; else ok "越界版本未建目录"; fi

echo "########## F6-02 冻结几何样例构建（6 节点 + Extrude 绑定 + AssetRef + Box） ##########"
$V --world "$W" asset import --file "$DATA/f6_sample.gltf" >/dev/null
$V --world "$W" asset import --file "$DATA/f6_sample.png" >/dev/null
$V --world "$W" node add --type box --params x=0 --params y=0 --params z=0 --params sx=1000 --params sy=1000 --params sz=1000 >/dev/null
$V --world "$W" node add --type shape2d --params h=500 --params kind=0 --params w=1000 --params x=0 --params y=0 >/dev/null
$V --world "$W" node add --type extrude --params bevel=50 --params depth=200 >/dev/null
$V --world "$W" node add --type mesh --params av=1 --params h0=9205060773577721459 --params h1=-4215767038325158175 --params h2=-4751299288142316067 --params h3=2898699797620362005 --params kind=0 --params len=396 --params src=0 >/dev/null
$V --world "$W" node add --type transform --params rx=0 --params ry=0 --params rz=90000 --params sx=1000 --params sy=1000 --params sz=1000 --params tx=100 --params ty=200 --params tz=0 >/dev/null
$V --world "$W" node add --type material --params a=255 --params av=1 --params b=128 --params g=0 --params h0=6551781105158545445 --params h1=-5444096020838188502 --params h2=-6831990385758809603 --params h3=5288232882814926772 --params kind=2 --params len=67 --params metallic=500 --params r=255 --params roughness=750 --params tex=1 >/dev/null
$V --world "$W" node add --type uv --params ot=0 --params ou=0 --params us=2000 --params ut=2000 >/dev/null
$V --world "$W" step --ticks 1 >/dev/null
$V --world "$W" link --from n4 --to n5 --input contour >/dev/null
eq "step 2 逻辑哈希 → GH-F6-01" "$GH01" "$($V --world "$W" step --ticks 1 | jget "d['data']['final_hash']")"

echo "########## F6-03 只读场景图描述与零写断言 ##########"
BASELINE="$(tree "$W")"
D1="$BASE/describe1.json"; D2="$BASE/describe2.json"
OUT1=$($V --world "$W" scene describe --out "$D1" | jget "d['data']['scene_graph_hash']")
OUT2=$($V --world "$W" scene describe --out "$D2" | jget "d['data']['scene_graph_hash']")
eq "scene_graph_hash → GH-F6-02" "$GH02" "$OUT1"
eq "两次 describe 跨进程 scene_graph_hash 一致" "$OUT1" "$OUT2"
cmp -s "$D1" "$D2" && ok "两次 describe --out 文件逐字节一致" || no "两次 describe --out 文件不同"
eq "describe --out 文件字节哈希 → GH-F6-05" "0x$(sha256sum "$D1" | awk '{print $1}')" "$GH05"
cmp -s "$D1" "$DATA/f6_sample.scene_graph.json" && ok "describe --out 与黄金场景图逐字节一致" || no "describe --out 与黄金场景图不同"
# stdout data.scene_graph 与 --out 文件逐字节一致
$V --world "$W" scene describe > "$BASE/stdout.json"
python3 - "$BASE/stdout.json" "$D1" <<'PY' && ok "data.scene_graph canonical + LF 与 --out 逐字节相同" || no "data.scene_graph 与 --out 不一致"
import json,sys
d=json.load(open(sys.argv[1]))
raw=open(sys.argv[2],'rb').read()
s=json.dumps(d['data']['scene_graph'],separators=(',',':'),ensure_ascii=False)+'\n'
sys.exit(0 if raw==s.encode() else 1)
PY
# --pretty 仅排版 stdout，不改写盘字节
$V --world "$W" scene describe --pretty --out "$BASE/pretty.json" >/dev/null
cmp -s "$D1" "$BASE/pretty.json" && ok "--pretty 不影响 --out 字节" || no "--pretty 改变 --out 字节"
# 无浮点 token
if grep -qE '[0-9]\.[0-9]|NaN|Infinity|render_settings' "$D1"; then no "场景图 JSON 出现浮点/禁止字段"; else ok "场景图 JSON 无浮点 token / 无 render_settings"; fi
eq "只读命令前后目录树零变化" "$BASELINE" "$(tree "$W")"

echo "########## F6-04 scene mesh 与派生哈希 ##########"
M=$($V --world "$W" scene mesh)
eq "Box→Mesh 派生哈希 → GH-F6-03" "$GH03" "$(printf '%s' "$M" | jget "d['data']['meshes'][0]['derived_hash']")"
eq "Extrude 派生哈希 → GH-F6-04" "$GH04" "$(printf '%s' "$M" | jget "d['data']['meshes'][1]['derived_hash']")"
eq "scene mesh --node n3 仅 1 项" "1" "$(printf '%s' "$($V --world "$W" scene mesh --node n3)" | jget "str(d['data']['mesh_count'])")"
eq "scene mesh --node n4 (shape2d) → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$W" scene mesh --node n4)"
eq "scene mesh --node n999 → ERR_NODE_NOT_FOUND" "ERR_NODE_NOT_FOUND" "$(code --world "$W" scene mesh --node n999)"
eq "scene mesh 后目录树仍零变化" "$BASELINE" "$(tree "$W")"

echo "########## F6-05 负例矩阵（零副作用） ##########"
W4="$BASE/sv4"; mkdir -p "$W4"
$V --world "$W4" init --schema-version 4 >/dev/null
eq "v4 提交 shape2d → ERR_SCHEMA_VERSION_UNSUPPORTED" "ERR_SCHEMA_VERSION_UNSUPPORTED" \
   "$(code --world "$W4" node add --type shape2d --params h=500 --params kind=0 --params w=1000 --params x=0 --params y=0)"
# 命令类负例可能记录 REJECTED 事件：在独立副本世界执行，主世界零写断言仍严格成立
WNEG="$BASE/neg"; cp -r "$W" "$WNEG"
eq "6 节点缺键 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$WNEG" node add --type extrude --params bevel=10)"
eq "polyline.n=4097 → BUDGET_EXCEEDED" "BUDGET_EXCEEDED" \
   "$(code --world "$WNEG" node add --type shape2d --params kind=2 --params n=4097)"
eq "Extrude.contour 悬空绑定 → ERR_NODE_NOT_FOUND" "ERR_NODE_NOT_FOUND" \
   "$(code --world "$WNEG" link --from n999 --to n5 --input contour)"
eq "--out 落 .vibeloom/ → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$W" scene describe --out "$W/.vibeloom/x.json")"
eq "写失败注入 → PERSIST_FAIL" "PERSIST_FAIL" \
   "$(code --world "$W" scene describe --out "$BASE/missing_dir/x.json")"
if find "$BASE" -name '*.tmp-*' | grep -q .; then no "写失败残留 .tmp-*"; else ok "写失败无 .tmp-* 残留"; fi
eq "负例后目录树零变化" "$BASELINE" "$(tree "$W")"

echo "########## F6-06 verify / Python 三端一致 / 三静态门禁 ##########"
OUT=$($V verify --scenario f6-scene-geometry)
eq "verify f6-scene-geometry → REPLAY_MATCH" "REPLAY_MATCH" "$(printf '%s' "$OUT" | jget "d['code']")"
eq "verify passed=true" "True" "$(printf '%s' "$OUT" | jget "d['data']['passed']")"
python3 "$ROOT/scripts/gen_gh_f6.py" --check "$D1" | grep -q 'GATE_PASS' && ok "gen_gh_f6.py 三端一致" || no "gen_gh_f6.py 三端不一致"
for g in check_no_mut_world.sh check_p2_determinism.sh check_projection_whitelist.sh; do
  if bash "$ROOT/scripts/$g" >/dev/null 2>&1; then ok "$g 通过"; else no "$g 失败"; fi
done

echo "==== 09 小计: PASS=$PASS FAIL=$FAIL ===="
rm -rf "$BASE"
[ "$FAIL" -eq 0 ]
