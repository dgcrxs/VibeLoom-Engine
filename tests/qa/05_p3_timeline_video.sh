#!/usr/bin/env bash
# QA 独立验证脚本 05：P3 时间轴与视频求值（docs/51 §六/§七，docs/54 §四/§六）
# 只通过 CLI 黑盒断言：P3 节点准入、frame/export 契约、零污染、11 条规则、负例精确 FAIL 集合、
# restore 复原、verify p3-timeline-video 黄金值、--out 守卫、静态门禁。
# 说明（docs/56 D-04）：CLI 分次提交的 link 由事件派生 cmd 序号（c8/c9/c10 → 字节序 c10<c8<c9），
# 应用序与自包含 verify 场景不同 → CLI 侧断言"姿态/可见集合/交叉一致/零污染"，
# 绝对帧哈希黄金值（GH-P3-01~04）由 `verify --scenario p3-timeline-video`（自包含场景）断言。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_p3_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)" 2>/dev/null; }
code() { $V "$@" 2>/dev/null | jget "d['code']"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
sha(){ sha256sum "$1" 2>/dev/null | awk '{print $1}'; }
lines(){ if [ -f "$1" ]; then wc -l < "$1" | tr -d ' '; else echo 0; fi; }

GH_P3_00=0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274
GH_P3_01=0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c
GH_P3_02=0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae
GH_P3_03=0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5
GH_P3_04=0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee

echo "########## S-P3-01 场景（docs/51 §六 步 1~15） ##########"
D="$BASE/s-p3-01"; mkdir -p "$D"
eq "① init --schema-version 3 → GH-P3-00" "3,$GH_P3_00" \
   "$($V --world "$D" init --schema-version 3 | jget "str(d['data']['schema_version'])+','+d['data']['hash']")"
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
  C=$($V --world "$D" node add --type "$T" $ARGS | jget "d['code']")
  eq "② node add $T → QUEUED" "QUEUED" "$C"
done
$V --world "$D" step --ticks 1 >/dev/null
eq "③ step1 tick=1（7 节点应用）" "1" "$($V --world "$D" hash | jget "d['data']['tick']")"
for to in n5 n6 n7; do
  eq "④ link n4→$to camera → QUEUED" "QUEUED" "$(code --world "$D" link --from n4 --to "$to" --input camera)"
done
$V --world "$D" step --ticks 1 >/dev/null
eq "⑤ tick=2" "2" "$($V --world "$D" hash | jget "d['data']['tick']")"
eq "⑤ graph 7 节点 3 边" "7,3" "$($V --world "$D" graph --format json | jget "str(len(d['data']['nodes']))+','+str(len(d['data']['links']))")"
SID=$($V --world "$D" snapshot save --tag p3-base | jget "d['data']['snapshot_id']")
H1_B=$($V --world "$D" hash | jget "d['data']['hash']")
eq "⑥ snapshot save 哈希 == 当前哈希" "$H1_B" "$($V --world "$D" snapshot list | jget "d['data']['snapshots'][-1]['hash']")"

# ⑦ 只读基线向量
B_SHA=$(sha "$D/.vibeloom/world.bin"); B_EV=$(lines "$D/.vibeloom/events.log")
B_HASH=$H1_B; B_TICK=$($V --world "$D" hash | jget "d['data']['tick']"); B_RNG=$($V --world "$D" hash | jget "d['data']['rng_pos']")

echo "########## FV-P3-04/06 frame（姿态/可见集合与手算表一致） ##########"
eq "⑪ frame(at=0) eye/target/axis/visible" "0|[2000, 500, 1200]|[500, 500, 200]|0|['n1']" \
   "$($V --world "$D" frame --compositor n7 --at 0 | jget "str(d['data']['axis'])+'|'+str(d['data']['eye'])+'|'+str(d['data']['target'])+'|'+str(d['data']['axis'])+'|'+str(d['data']['visible'])")"
eq "⑪ frame(at=100) eye/target/visible" "[2000, 1450, 1200]|[500, 1450, 200]|['n1']" \
   "$($V --world "$D" frame --compositor n7 --at 100 | jget "str(d['data']['eye'])+'|'+str(d['data']['target'])+'|'+str(d['data']['visible'])")"
eq "⑪ frame(at=200) eye/target/visible=[]" "[2000, 2400, 1200]|[500, 2400, 200]|[]" \
   "$($V --world "$D" frame --compositor n7 --at 200 | jget "str(d['data']['eye'])+'|'+str(d['data']['target'])+'|'+str(d['data']['visible'])")"
eq "⑧ source_hash == H1" "$H1_B" "$($V --world "$D" frame --compositor n7 --at 0 | jget "d['data']['source_hash']")"
eq "⑫ frame(at=250) 右端夹取 == n6 姿态" "[2000, 2400, 1200]|[500, 2400, 200]" \
   "$($V --world "$D" frame --compositor n7 --at 250 | jget "str(d['data']['eye'])+'|'+str(d['data']['target'])")"
OUT=$($V --world "$D" frame --compositor n7 --at=-1 2>/dev/null); EC=$?
eq "--at=-1 → ERR_PARAM_TYPE (exit 2)" "2,ERR_PARAM_TYPE" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
eq "非 Compositor → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$D" frame --compositor n1 --at 0)"
eq "节点不存在 → ERR_NODE_NOT_FOUND" "ERR_NODE_NOT_FOUND" "$(code --world "$D" frame --compositor nX --at 0)"

echo "########## FV-P3-05 export（确定性 + 交叉一致） ##########"
F1="$BASE/f1.json"; F2="$BASE/f2.json"
O1=$($V --world "$D" export --compositor n7 --out "$F1"); O2=$($V --world "$D" export --compositor n7 --out "$F2")
eq "export code = EXPORT_OK" "EXPORT_OK" "$(printf '%s' "$O1" | jget "d['code']")"
eq "frames=3 t0=0 dt=100 w=640 h=360" "3,0,100,640,360" \
   "$(printf '%s' "$O1" | jget "','.join(str(d['data'][k]) for k in ['frames','t0','dt','width','height'])")"
if cmp -s "$F1" "$F2"; then ok "两次 export 文件字节完全相同"; else no "两次 export 文件字节不同"; fi
eq "两次 bytes 相等" "$(printf '%s' "$O1" | jget "d['data']['bytes']")" "$(printf '%s' "$O2" | jget "d['data']['bytes']")"
eq "frame 哈希与 export 逐帧哈希交叉一致" "True" \
   "$(python3 - "$F1" <<'PY'
import json,sys,subprocess
f=json.load(open(sys.argv[1]))
print(f['frame_hashes'][1] == f['items'][1]['frame_hash'] and f['items'][1]['t']==100)
PY
)"
eq "导出 JSON 键序/单行/末尾 LF" "True" \
   "$(python3 - "$F1" <<'PY'
import sys
raw=open(sys.argv[1],'rb').read()
t=raw.decode()
print(t.count('\n')==1 and t.endswith('\n') and t.startswith('{"format_version":1,"kind":"vloom.frame_sequence","schema_version":3,'))
PY
)"
eq "导出失败不产生半截文件（父目录不存在 → PERSIST_FAIL）" "1,PERSIST_FAIL" \
   "$(OUT=$($V --world "$D" export --compositor n7 --out "$BASE/nope/o.json" 2>/dev/null); EC=$?; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
G=$($V --world "$D" export --compositor n7 --out "$D/.vibeloom/f1.json" 2>/dev/null); EC=$?
eq "FV-P3-10 --out 落 .vibeloom 内 → ERR_PARAM_TYPE (exit 2)" "2,ERR_PARAM_TYPE" "$EC,$(printf '%s' "$G" | jget "d['code']")"
eq ".vibeloom 内无新导出文件" "0" "$(ls "$D/.vibeloom" | grep -c '^f1.json$')"

echo "########## ⑨ 零污染（帧求值/导出/校验前后基线向量不变） ##########"
eq "world.bin sha256 不变" "$B_SHA" "$(sha "$D/.vibeloom/world.bin")"
eq "events.log 行数不变" "$B_EV" "$(lines "$D/.vibeloom/events.log")"
eq "hash/tick/rng 不变" "$B_HASH,$B_TICK,$B_RNG" "$($V --world "$D" hash | jget "d['data']['hash']+','+str(d['data']['tick'])+','+str(d['data']['rng_pos'])")"

echo "########## ⑬ validate 11 条（规则名序 V01∪P2∪P3） ##########"
VO=$($V --world "$D" validate); VC=$?
eq "validate VALIDATE_OK exit 0" "0,VALIDATE_OK" "$VC,$(printf '%s' "$VO" | jget "d['code']")"
eq "恰 11 条且全 PASS" "11,True" "$(printf '%s' "$VO" | jget "str(len(d['data']['results']))+','+str(d['data']['all_passed'])")"
eq "规则名序列 == RULES_V01∪RULES_P2∪RULES_P3" \
   "acyclic,no_dangling_port,no_detached_state,reach_goal,actor_supported,no_penetration,goal_grounded,camera_clear,camera_track_clear,keyframe_monotonic,view_target_framed" \
   "$(printf '%s' "$VO" | jget "','.join(r['rule'] for r in d['data']['results'])")"

echo "########## ⑭ 负例 set-param(n5.t=400) → FAIL 精确集合 ##########"
$V --world "$D" node set-param --id n5 --param t=400 >/dev/null
$V --world "$D" step --ticks 1 >/dev/null
VN=$($V --world "$D" validate 2>/dev/null); VC=$?
eq "validate FAIL exit 4 / ok=false / VALIDATE_FAIL" "4,False,VALIDATE_FAIL" \
   "$VC,$(printf '%s' "$VN" | jget "str(d['ok'])+','+d['code']")"
eq "FAIL 集合恰为 {keyframe_monotonic: non_monotonic:n4:n6}" \
   "keyframe_monotonic:non_monotonic:n4:n6" \
   "$(printf '%s' "$VN" | jget "'|'.join(r['rule']+':'+r.get('detail','') for r in d['data']['results'] if r['result']=='FAIL')")"
eq "其余 10 条 PASS" "10" "$(printf '%s' "$VN" | jget "sum(1 for r in d['data']['results'] if r['result']=='PASS')")"

echo "########## ⑮ restore(S0) → 状态与帧哈希复原 ##########"
$V --world "$D" snapshot restore --id "$SID" >/dev/null
eq "restore 后 hash == H1" "$H1_B" "$($V --world "$D" hash | jget "d['data']['hash']")"
$V --world "$D" export --compositor n7 --out "$BASE/f3.json" >/dev/null
eq "restore 后导出帧哈希与首次导出相同" "True" \
   "$(python3 - "$F1" "$BASE/f3.json" <<'PY'
import json,sys
a=json.load(open(sys.argv[1])); b=json.load(open(sys.argv[2]))
print(a['frame_hashes']==b['frame_hashes'] and a['seq_hash']==b['seq_hash'])
PY
)"

echo "########## RF-P3-01 verify p3-timeline-video（自包含黄金值门禁） ##########"
VP=$($V --world "$D" verify --scenario p3-timeline-video); VC=$?
eq "verify p3-timeline-video exit 0 / REPLAY_MATCH / passed" "0,REPLAY_MATCH,True" \
   "$VC,$(printf '%s' "$VP" | jget "d['code']+','+str(d['data']['passed'])")"
eq "verify 输出含 GH-P3-01~03 与 GH-P3-04" "True" \
   "$(printf '%s' "$VP" | jget "str(d['data']['frame_hashes']==['$GH_P3_01','$GH_P3_02','$GH_P3_03'] and d['data']['expected']=='$GH_P3_04' and d['data']['actual']=='$GH_P3_04')")"
eq "verify rules == 11" "11" "$(printf '%s' "$VP" | jget "d['data']['rules']")"
for sc in save-step-restore p2-cross-domain; do
  eq "既有场景 $sc 仍 passed" "True" "$($V --world "$D" verify --scenario "$sc" | jget "str(d['data']['passed'])")"
done

echo "########## FV-P3-02/03 参数与版本准入 ##########"
D2="$BASE/param"; mkdir -p "$D2"; $V --world "$D2" init >/dev/null
B2=$(sha "$D2/.vibeloom/world.bin")
eq "camera far=0 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D2" node add --type camera --params x=0 --params y=0 --params z=0 --params tx=0 --params ty=0 --params tz=0 --params far=0 --params half_span=1)"
eq "keyframe t=-1 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D2" node add --type keyframe --params t=-1 --params x=0 --params y=0 --params z=0 --params tx=0 --params ty=0 --params tz=0)"
eq "compositor frames=121 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" \
   "$(code --world "$D2" node add --type compositor --params w=1 --params h=1 --params frames=121 --params t0=0 --params dt=1)"
eq "参数拒绝后 world.bin 字节不变" "$B2" "$(sha "$D2/.vibeloom/world.bin")"
eq "--type cam 不缩写 → ERR_NODE_TYPE_UNKNOWN" "ERR_NODE_TYPE_UNKNOWN" \
   "$(code --world "$D2" node add --type cam --params x=0)"
D3="$BASE/sv2"; mkdir -p "$D3"; $V --world "$D3" init --schema-version 2 >/dev/null
eq "sv=2 加 P3 节点 → ERR_SCHEMA_VERSION_UNSUPPORTED" "ERR_SCHEMA_VERSION_UNSUPPORTED" \
   "$(code --world "$D3" node add --type camera --params x=0 --params y=0 --params z=0 --params tx=1 --params ty=0 --params tz=0 --params far=10 --params half_span=1)"
D5="$BASE/sv5"; mkdir -p "$D5"
eq "init --schema-version 6 → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" \
   "$(OUT=$($V --world "$D5" init --schema-version 6 2>/dev/null); EC=$?; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"

echo "########## 静态门禁（docs/55 §3.3） ##########"
if bash "$ROOT/scripts/check_p2_determinism.sh" >/dev/null 2>&1; then ok "check_p2_determinism.sh 通过"; else no "check_p2_determinism.sh 失败"; fi
if bash "$ROOT/scripts/check_no_mut_world.sh" >/dev/null 2>&1; then ok "check_no_mut_world.sh 通过"; else no "check_no_mut_world.sh 失败"; fi
if bash "$ROOT/scripts/check_projection_whitelist.sh" >/dev/null 2>&1; then ok "check_projection_whitelist.sh 通过"; else no "check_projection_whitelist.sh 失败"; fi
FL=$(grep -rnE 'f32|f64|sqrt|powf|to_radians|sin\(|cos\(' "$ROOT/engine/vibeloom-video/src" "$ROOT/engine/vibeloom-contract/src/frame.rs" || true)
if [ -z "$FL" ]; then ok "禁浮点（video + contract/frame）"; else no "出现浮点：$FL"; fi
CW=$(grep -rnE 'SystemTime|Instant::now|thread_rng|rand::|UNIX_EPOCH' "$ROOT/engine" "$ROOT/cli" --include=*.rs | grep -vE ':[0-9]+:[[:space:]]*//' || true)
if [ -z "$CW" ]; then ok "禁壁钟/随机（全仓）"; else no "出现壁钟/随机：$CW"; fi
FS=$(grep -rnE 'std::fs|File::|OpenOptions|fs::' "$ROOT/engine/vibeloom-video/src" || true)
if [ -z "$FS" ]; then ok "vibeloom-video 零文件 IO"; else no "video 出现文件 IO：$FS"; fi
# F4 合法落地 web/ 只读预览壳后，将 P3「web/ 与 desktop/ 仍为空目录」口径最小更新为：
# desktop/ 仍须为空；web/ 仅允许只读预览壳，禁止写 World/命令提交/编辑 UI（防护意图不降低）。
if [ -z "$(ls -A "$ROOT/desktop" 2>/dev/null)" ]; then
  ok "desktop/ 仍为空目录（RF-P3-06 范围纯净）"; else no "desktop/ 非空"; fi
WW=$(grep -rniE 'CommandApi|record_event|persist\(|recompute_hash|contenteditable|XMLHttpRequest|method[[:space:]]*:[[:space:]]*["\x27](POST|PUT|DELETE|PATCH)|["\x27]method["\x27][[:space:]]*[:,][[:space:]]*["\x27](POST|PUT|DELETE|PATCH)' \
  "$ROOT/web/src" "$ROOT/web/index.html" "$ROOT/web/serve.mjs" 2>/dev/null | grep -vE ':[0-9]+:[[:space:]]*(//|\*)' || true)
if [ -z "$WW" ]; then ok "web/ 只读壳无写入口/命令提交/编辑 UI"; else no "web/ 出现写类调用：$WW"; fi
if [ "$(grep -c "req.method !== 'GET' && req.method !== 'HEAD'" "$ROOT/web/serve.mjs" 2>/dev/null || true)" = "1" ]; then
  ok "web/serve.mjs 静态服务仅允许 GET/HEAD"; else no "web/serve.mjs 未限制只读方法"; fi
if git -C "$ROOT" diff --quiet -- engine/vibeloom-eval/src/render.rs 2>/dev/null; then
  ok "render.rs（RenderFrame 占位）零改动"; else no "render.rs 被改动"; fi

echo ""
echo "==== 05 小计: PASS=$PASS FAIL=$FAIL ===="
