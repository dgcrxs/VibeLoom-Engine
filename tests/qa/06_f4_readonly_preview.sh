#!/usr/bin/env bash
# QA 独立验证脚本 06：F4 只读观察者 + CLI preview（docs/62 §七/§八、docs/65 §九、docs/66 §六/§七）
# 只通过 CLI 黑盒断言：preview 五要素/键序/无浮点/末尾 LF、双产物原子写与路径守卫、
# 7 项基线向量零污染（world.bin 字节覆盖 pending/eval_mode）、两次产物逐字节一致、
# GH-F4-00~02 三源一致（Python / Rust / CLI）、旧 verify 全回归、静态门禁。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_f4_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)" 2>/dev/null; }
code() { $V "$@" 2>/dev/null | jget "d['code']"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
sha(){ sha256sum "$1" 2>/dev/null | awk '{print $1}'; }

GH_F4_00=0xd8e09ca93540b3ea043e05d0a1947fad4464770df44a750767fd012180258bb3
GH_F4_01_SERVER=0x51212913fe80f606c8184b8b49f868cfe90c9199812cfb53e1797a6bd2f0e428
GH_F4_01_FRAME=0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae
GH_F4_02_SVG=0x6b7a72c8ddf324f9ddc982e16fe39b3bf9094ab63ca99ea5269fc017d7513771

echo "########## S-F4-01 构造 Box+Camera+Keyframe+Compositor 场景 ##########"
D="$BASE/s-f4-01"; mkdir -p "$D"
$V --world "$D" init --json >/dev/null
for a in \
  "box x=0 y=0 z=0 sx=1000 sy=1000 sz=200" \
  "actor radius=200 height=800 x=500 y=500 z=200" \
  "goal x=300 y=300 z=200 sx=400 sy=400 sz=100 horizon=3" \
  "camera x=2000 y=500 z=1200 tx=500 ty=500 tz=200 far=4000 half_span=3000" \
  "keyframe t=0 x=2000 y=500 z=1200 tx=500 ty=500 tz=200" \
  "keyframe t=200 x=2000 y=2400 z=1200 tx=500 ty=2400 tz=200" \
  "compositor w=640 h=360 frames=3 t0=0 dt=100"; do
  set -- $a; T=$1; shift
  ARGS=""; for kv in "$@"; do ARGS="$ARGS --params $kv"; done
  eq "node add $T → QUEUED" "QUEUED" "$($V --world "$D" node add --type "$T" $ARGS | jget "d['code']")"
done
$V --world "$D" step --ticks 1 >/dev/null
for to in n5 n6 n7; do
  eq "link n4→$to camera → QUEUED" "QUEUED" "$(code --world "$D" link --from n4 --to "$to" --input camera)"
done
$V --world "$D" step --ticks 1 >/dev/null

# 7 项基线向量：world.bin sha（覆盖 pending/eval_mode）+ events.log 内容 + hash/tick/rng
B_BIN=$(sha "$D/.vibeloom/world.bin"); B_EV=$(sha "$D/.vibeloom/events.log")
B_HASH=$($V --world "$D" hash | jget "d['data']['hash']")
B_TICK=$($V --world "$D" hash | jget "d['data']['tick']")
B_RNG=$($V --world "$D" hash | jget "d['data']['rng_pos']")

echo "########## FV-F4-01..11 preview 五要素与 JSON 形态 ##########"
OUT="$BASE/o1.json"; OUT2="$BASE/o2.json"; SVG="$BASE/o1.svg"; SVG2="$BASE/o2.svg"
R1=$($V --world "$D" preview --compositor n7 --at 100 --scene-out "$OUT" --svg-out "$SVG")
eq "preview code = PREVIEW_OK" "PREVIEW_OK" "$(printf '%s' "$R1" | jget "d['code']")"
eq "backend = static-svg-fallback" "static-svg-fallback" "$(printf '%s' "$R1" | jget "d['data']['backend']")"
eq "五要素齐备" "True" "$(printf '%s' "$R1" | jget "all(k in d['data']['scene'] for k in ['source_hash','schema_version','render_items','camera','keyframes','frame_summary'])")"
eq "source_hash == world.hash()" "$B_HASH" "$(printf '%s' "$R1" | jget "d['data']['scene']['source_hash']")"
eq "source_hash/data.scene 一致" "True" "$(printf '%s' "$R1" | jget "d['data']['source_hash']==d['data']['scene']['source_hash']")"
eq "units.fixed_scale = 1000" "1000" "$(printf '%s' "$R1" | jget "d['data']['scene']['units']['fixed_scale']")"
eq "render_items = 1 个 box" "True" "$(printf '%s' "$R1" | jget "d['data']['scene']['render_items']==[{'node_id':'n1','kind':'box','aabb':[0,0,0,1000,1000,200]}]")"
eq "frame_summary.frame_hash 与 frame --at 100 交叉一致" \
   "$($V --world "$D" frame --compositor n7 --at 100 | jget "d['data']['frame_hash']")" \
   "$(printf '%s' "$R1" | jget "d['data']['scene']['frame_summary']['frame_hash']")"
eq "JSON 顶层 11 键固定序" "format_version,schema_version,world_schema_version,source_hash,scene_hash,units,render_items,camera,keyframes,frame_summary,render_settings" \
   "$(python3 -c "import json,sys;print(','.join(json.loads(open(sys.argv[1]).read(),object_pairs_hook=dict).keys()))" "$OUT")"
eq "紧凑单行 / 末尾恰一个 LF / 无浮点 token" "True" \
   "$(python3 - "$OUT" <<'PY'
import sys
raw=open(sys.argv[1],'rb').read()
print(raw.count(b'\n')==1 and raw.endswith(b'\n') and b'.' not in raw)
PY
)"
eq "SVG 末尾恰一个 LF / 同 source_hash" "True" \
   "$(python3 - "$SVG" "$B_HASH" <<'PY'
import sys
raw=open(sys.argv[1],'rb').read(); h=sys.argv[2]
print(raw.endswith(b'\n') and not raw.endswith(b'\n\n') and h in raw.decode())
PY
)"

echo "########## AC-F4-03/16 确定性 + 7 项零污染 ##########"
R2=$($V --world "$D" preview --compositor n7 --at 100 --scene-out "$OUT2" --svg-out "$SVG2")
eq "两次 data.scene 相同" "True" \
   "$(python3 - "$R1" "$R2" <<'PY'
import json,sys
a=json.loads(sys.argv[1]);b=json.loads(sys.argv[2])
print(a['data']['scene']==b['data']['scene'])
PY
)"
if cmp -s "$OUT" "$OUT2" && cmp -s "$SVG" "$SVG2"; then ok "两次 JSON/SVG 文件逐字节相同"; else no "两次产物字节不同"; fi
eq "两次 scene_hash/source_hash 相等" "True" \
   "$(python3 - "$R1" "$R2" <<'PY'
import json,sys
a=json.loads(sys.argv[1]);b=json.loads(sys.argv[2])
print(a['data']['scene_hash']==b['data']['scene_hash'] and a['data']['source_hash']==b['data']['source_hash'])
PY
)"
eq "world.bin sha256 不变" "$B_BIN" "$(sha "$D/.vibeloom/world.bin")"
eq "events.log 内容不变" "$B_EV" "$(sha "$D/.vibeloom/events.log")"
eq "hash/tick/rng 不变" "$B_HASH,$B_TICK,$B_RNG" "$($V --world "$D" hash | jget "d['data']['hash']+','+str(d['data']['tick'])+','+str(d['data']['rng_pos'])")"

echo "########## EX-F4 异常矩阵与路径守卫 ##########"
eq "--at 无 compositor → ERR_PARAM_TYPE (exit 2)" "2,ERR_PARAM_TYPE" \
   "$(OUT=$($V --world "$D" preview --at 100 2>/dev/null); EC=$?; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
eq "--at<0 → ERR_PARAM_TYPE (exit 2)" "2,ERR_PARAM_TYPE" \
   "$(OUT=$($V --world "$D" preview --compositor n7 --at=-1 2>/dev/null); EC=$?; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
eq "compositor 不存在 → ERR_NODE_NOT_FOUND" "ERR_NODE_NOT_FOUND" \
   "$(code --world "$D" preview --compositor nX)"
eq "非 Compositor → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D" preview --compositor n1)"
eq "--scene-out 落 .vibeloom → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D" preview --scene-out "$D/.vibeloom/f.json")"
eq ".. 归一后落 .vibeloom → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D" preview --scene-out "$D/foo/../.vibeloom/f.json")"
eq "父目录不存在 → PERSIST_FAIL (exit 1)" "1,PERSIST_FAIL" \
   "$(OUT=$($V --world "$D" preview --scene-out "$BASE/nope/f.json" 2>/dev/null); EC=$?; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
eq "异常后 world.bin 仍不变" "$B_BIN" "$(sha "$D/.vibeloom/world.bin")"

echo "########## GH-F4 三源一致 + 旧回归 ##########"
VP=$($V --world "$D" verify --scenario f4-readonly-preview); VC=$?
eq "verify f4-readonly-preview exit 0 / REPLAY_MATCH / passed" "0,REPLAY_MATCH,True" \
   "$VC,$(printf '%s' "$VP" | jget "d['code']+','+str(d['data']['passed'])")"
eq "verify GH-F4-00/01/02 与 Python 独立自算一致" "True" \
   "$(printf '%s' "$VP" | python3 -c "
import json,sys
v=json.load(sys.stdin)['data']; assert v['expected']=='$GH_F4_00'; assert v['scene_hash_at_100']=='$GH_F4_01_SERVER'; assert v['frame_hash_at_100']=='$GH_F4_01_FRAME'; assert v['svg_sha256']=='$GH_F4_02_SVG'; print(True)")"
eq "Python 独立脚本复核黄金值文件" "PASS" \
   "$(python3 "$ROOT/scripts/gen_gh_f4.py" --check "$ROOT/tests/golden/gh_f4_at0.scene.json" "$ROOT/tests/golden/gh_f4_at0.scene.svg" | sed -E 's/ .*//' | cut -d= -f2)"
eq "fixture 可被 JSON 解析且 11 键" "11" \
   "$(python3 -c "import json;print(len(json.load(open('$ROOT/tests/data/f4_sample.scene.json'))))")"
for sc in save-step-restore p2-cross-domain p3-timeline-video; do
  eq "旧 verify 场景 $sc 仍 passed" "True" "$($V --world "$D" verify --scenario "$sc" | jget "str(d['data']['passed'])")"
done
eq "verify 后 world.bin 仍不变" "$B_BIN" "$(sha "$D/.vibeloom/world.bin")"

echo "########## 静态门禁 ##########"
for g in check_no_mut_world.sh check_p2_determinism.sh check_projection_whitelist.sh; do
  if bash "$ROOT/scripts/$g" >/dev/null 2>&1; then ok "$g 通过"; else no "$g 失败"; fi
done
NOFLOAT=$(grep -rnE 'f32|f64|sqrt|powf|to_radians|sin\(|cos\(' "$ROOT/engine/vibeloom-observe/src" || true)
if [ -z "$NOFLOAT" ]; then ok "observe 禁浮点"; else no "observe 出现浮点：$NOFLOAT"; fi
NOW=$(grep -rnE '&mut[[:space:]]+World|persist\(|record_event\(|recompute_hash\(|budget\.check' "$ROOT/engine/vibeloom-observe/src" "$ROOT/engine/vibeloom-contract/src/observe.rs" \
  | grep -vE ':[0-9]+:[[:space:]]*//' | grep -vE 'recompute_hash\(\)' || true)
if [ -z "$NOW" ]; then ok "观察者链零写状态"; else no "观察者链出现写调用：$NOW"; fi

echo ""
echo "==== 06 小计: PASS=$PASS FAIL=$FAIL ===="
[ "$FAIL" -eq 0 ]
