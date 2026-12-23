#!/usr/bin/env bash
# QA 独立验证脚本 04：P2 跨域切片（建模 + 游戏最小集）—— 独立复现 GH-P2-01~04、
# 7 条不变量、改高翻转、restore 原子回退、版本准入与 verify 双门禁。
# 本脚本不依赖后端脚本/单元测试，只通过 CLI 黑盒断言（docs/40 §4, docs/43 §五）。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_p2_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)" 2>/dev/null; }
code() { $V "$@" 2>/dev/null | jget "d['code']"; }
eq(){ if [ "$2" = "$3" ]; then echo "  [PASS] $1"; PASS=$((PASS+1)); else echo "  [FAIL] $1 (expect=$2 actual=$3)"; FAIL=$((FAIL+1)); fi; }
mk(){ mkdir -p "$BASE/$1"; $V --world "$BASE/$1" init --schema-version 2 >/dev/null; }

GH02=0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984
GHP201=0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06
GHP202=0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56
GHP203=0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c
GHP204=0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5

echo "########## S-P2-01 全流程（docs/40 §4） ##########"
D="$BASE/s-p2-01"; mkdir -p "$D"
eq "① init --schema-version 2 → GH-02" "$GH02" "$($V --world "$D" init --schema-version 2 | jget "d['data']['hash']")"
$V --world "$D" node add --type box   --params x=0    --params y=0   --params z=0   --params sx=1000 --params sy=1000 --params sz=200 >/dev/null
$V --world "$D" node add --type box   --params x=1000 --params y=0   --params z=0   --params sx=1000 --params sy=1000 --params sz=400 >/dev/null
$V --world "$D" node add --type actor --params radius=200 --params height=800 --params x=500 --params y=500 --params z=200 >/dev/null
$V --world "$D" node add --type move  --params dx=500 --params dy=0 --params step_max=300 --params fall_dz=100 >/dev/null
$V --world "$D" node add --type goal  --params x=1200 --params y=300 --params z=400 --params sx=600 --params sy=400 --params sz=100 --params horizon=3 >/dev/null
eq "② tick=1 哈希 = GH-P2-01" "$GHP201" "$($V --world "$D" step --ticks 1 | jget "d['data']['per_tick_hash'][0]")"
eq "② actor 未移动 (500,500,200)" "500,500,200" "$($V --world "$D" query --kind actor_state --target n3 | jget "','.join(str(d['data'][k]) for k in ['x','y','z'])")"
$V --world "$D" link --from n3 --to n4 --input actor >/dev/null
eq "④ tick=2 哈希 = GH-P2-02" "$GHP202" "$($V --world "$D" step --ticks 1 | jget "d['data']['per_tick_hash'][0]")"
eq "⑤ actor_state (1000,500,400) grounded/support=n2" "1000,500,400,True,n2" \
   "$($V --world "$D" query --kind actor_state --target n3 | jget "','.join(str(d['data'][k]) for k in ['x','y','z','grounded','support_box'])")"
eq "⑥ reach = REACHED reached_tick=1" "True,1,REACHED" \
   "$($V --world "$D" query --kind reach --target n3:n5 | jget "','.join(str(d['data'][k]) for k in ['reachable','reached_tick','reason'])")"
eq "⑦ validate 7 条全 PASS" "True,7" \
   "$($V --world "$D" validate | jget "str(d['data']['all_passed'])+','+str(len(d['data']['results']))")"
SID=$($V --world "$D" snapshot save --tag p2-base | jget "d['data']['snapshot_id']")
eq "⑧ 快照 hash = GH-P2-02" "$GHP202" "$($V --world "$D" snapshot list | jget "d['data']['snapshots'][-1]['hash']")"
eq "⑨ tick=3 哈希 = GH-P2-03" "$GHP203" "$($V --world "$D" step --ticks 1 | jget "d['data']['per_tick_hash'][0]")"
eq "⑩ tick=3 validate 7 条全 PASS" "True,7" \
   "$($V --world "$D" validate | jget "str(d['data']['all_passed'])+','+str(len(d['data']['results']))")"
eq "⑩ reach = ALREADY_IN_GOAL (reached_tick=0)" "True,0,ALREADY_IN_GOAL" \
   "$($V --world "$D" query --kind reach --target n3:n5 | jget "','.join(str(d['data'][k]) for k in ['reachable','reached_tick','reason'])")"
$V --world "$D" node set-param --id n2 --param z=300 >/dev/null
eq "⑪ set-param PENDING，图状态未变（n2.z 仍 0）" "0" "$($V --world "$D" query --kind state --target n2 | jget "d['data']['params']['z']")"
eq "⑫ tick=4 哈希 = GH-P2-04" "$GHP204" "$($V --world "$D" step --ticks 1 | jget "d['data']['per_tick_hash'][0]")"
eq "⑫ actor (2000,500,700)" "2000,500,700" "$($V --world "$D" query --kind actor_state --target n3 | jget "','.join(str(d['data'][k]) for k in ['x','y','z'])")"
VOUT=$($V --world "$D" validate 2>/dev/null); VEC=$?
eq "⑬ validate FAIL 退出码 4" "4" "$VEC"
eq "⑬ ok=false / code=VALIDATE_FAIL" "False,VALIDATE_FAIL" "$(printf '%s' "$VOUT" | jget "str(d['ok'])+','+d['code']")"
eq "⑬ FAIL 规则集合与 detail 精确匹配" \
   "reach_goal:not_reached:n5:HORIZON_EXCEEDED|goal_grounded:goal_not_on_support:n5" \
   "$(printf '%s' "$VOUT" | jget "('|'.join(r['rule']+':'+r.get('detail','') for r in d['data']['results'] if r['result']=='FAIL'))")"
eq "⑬ 其余 5 条 PASS" "5" "$(printf '%s' "$VOUT" | jget "sum(1 for r in d['data']['results'] if r['result']=='PASS')")"
eq "⑭ reach = HORIZON_EXCEEDED / 3 tick / (3500,500,400)" "False,None,HORIZON_EXCEEDED,3,3500,500,400" \
   "$($V --world "$D" query --kind reach --target n3:n5 | jget "','.join(str(d['data'][k]) for k in ['reachable','reached_tick','reason','ticks_simulated','final_x','final_y','final_z'])")"
eq "⑮ restore 后 hash = GH-P2-02" "$GHP202" "$($V --world "$D" snapshot restore --id "$SID" | jget "d['data']['hash']")"
eq "⑯ restore 后 validate 全 PASS" "True" "$($V --world "$D" validate | jget "str(d['data']['all_passed'])")"
eq "⑰ 重演 tick=3 = GH-P2-03" "$GHP203" "$($V --world "$D" step --ticks 1 | jget "d['data']['per_tick_hash'][0]")"
eq "⑱ verify p2-cross-domain passed" "True" "$($V --world "$D" verify --scenario p2-cross-domain | jget "str(d['data']['passed'])")"
eq "⑱ verify save-step-restore 不退化" "True" "$($V --world "$D" verify --scenario save-step-restore | jget "str(d['data']['passed'])")"

echo "########## 参数校验（FV-P2-02） ##########"
mk p; B=$(sha256sum "$BASE/p/.vibeloom/world.bin" 2>/dev/null | awk '{print $1}')
eq "box 缺 sz → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type box --params x=0 --params y=0 --params z=0 --params sx=1 --params sy=1)"
eq "box sx=0 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type box --params x=0 --params y=0 --params z=0 --params sx=0 --params sy=1 --params sz=1)"
eq "goal horizon=0 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type goal --params x=0 --params y=0 --params z=0 --params sx=1 --params sy=1 --params sz=1 --params horizon=0)"
eq "goal horizon=61 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type goal --params x=0 --params y=0 --params z=0 --params sx=1 --params sy=1 --params sz=1 --params horizon=61)"
eq "actor radius=0 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type actor --params radius=0 --params height=1 --params x=0 --params y=0 --params z=0)"
eq "move step_max=-1 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/p" node add --type move --params dx=0 --params dy=0 --params step_max=-1 --params fall_dz=0)"
A=$(sha256sum "$BASE/p/.vibeloom/world.bin" 2>/dev/null | awk '{print $1}')
eq "参数拒绝后 world.bin 字节不变" "$B" "$A"

echo "########## 版本准入（sv=1 拒 P2 节点） ##########"
D="$BASE/sv1"; mkdir -p "$D"; $V --world "$D" init --schema-version 1 >/dev/null
eq "init --schema-version 1 → GH-01" "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1" "$($V --world "$D" hash | jget "d['data']['hash']")"
OUT=$($V --world "$D" node add --type box --params x=0 --params y=0 --params z=0 --params sx=10 --params sy=10 --params sz=10 2>/dev/null); EC=$?
eq "sv=1 加 box → ERR_SCHEMA_VERSION_UNSUPPORTED (exit 2)" "2,ERR_SCHEMA_VERSION_UNSUPPORTED" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
eq "拒绝后 sv=1 世界 hash 不变" "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1" "$($V --world "$D" hash | jget "d['data']['hash']")"
D="$BASE/svbad"; mkdir -p "$D"
# F5 口径（docs/72 §8.2 C-2/C-3）：支持集 [1,2,3,4]，越界取值改为 5
OUT=$($V --world "$D" init --schema-version 5 2>/dev/null); EC=$?
eq "init --schema-version 5 → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
if [ -d "$BASE/svbad/.vibeloom" ]; then echo "  [FAIL] 越界版本不应建目录"; FAIL=$((FAIL+1)); else echo "  [PASS] 越界版本未建目录"; PASS=$((PASS+1)); fi

echo "########## 只读命令零副作用（FV-P2-05） ##########"
D="$BASE/ro"; mkdir -p "$D"; $V --world "$D" init >/dev/null
$V --world "$D" node add --type box   --params x=0 --params y=0 --params z=0 --params sx=1000 --params sy=1000 --params sz=200 >/dev/null
$V --world "$D" node add --type actor --params radius=200 --params height=800 --params x=500 --params y=500 --params z=200 >/dev/null
$V --world "$D" step --ticks 1 >/dev/null
H0=$($V --world "$D" hash | jget "d['data']['hash']")
B0=$(sha256sum "$D/.vibeloom/world.bin" | awk '{print $1}')
L0=$(wc -l < "$D/.vibeloom/events.log")
$V --world "$D" query --kind actor_state --target n2 >/dev/null
$V --world "$D" validate >/dev/null 2>&1
A0=$($V --world "$D" hash | jget "d['data']['hash']")
B1=$(sha256sum "$D/.vibeloom/world.bin" | awk '{print $1}')
L1=$(wc -l < "$D/.vibeloom/events.log")
eq "只读命令后 hash 不变" "$H0" "$A0"
eq "只读命令后 world.bin 字节不变" "$B0" "$B1"
eq "只读命令后 events.log 行数不变" "$L0" "$L1"

echo "########## 溢出原子回滚（FV-P2-06 / T-P2-17） ##########"
mk ovf
$V --world "$BASE/ovf" node add --type box   --params x=0 --params y=0 --params z=0 --params sx=1000 --params sy=1000 --params sz=200 >/dev/null
$V --world "$BASE/ovf" node add --type actor --params radius=200 --params height=800 --params x=500 --params y=500 --params z=200 >/dev/null
$V --world "$BASE/ovf" node add --type move  --params dx=500 --params dy=0 --params step_max=300 --params fall_dz=100 >/dev/null
$V --world "$BASE/ovf" step --ticks 1 >/dev/null
$V --world "$BASE/ovf" link --from n2 --to n3 --input actor >/dev/null
$V --world "$BASE/ovf" step --ticks 1 >/dev/null
$V --world "$BASE/ovf" node set-param --id n3 --param dx=9223372036854775807 >/dev/null
H_OVF=$($V --world "$BASE/ovf" hash | jget "d['data']['hash']")
B_OVF=$(sha256sum "$BASE/ovf/.vibeloom/world.bin" | awk '{print $1}')
L_OVF=$(wc -l < "$BASE/ovf/.vibeloom/events.log")
OUT=$($V --world "$BASE/ovf" step --ticks 1 2>/dev/null); EC=$?
eq "dx=i64::MAX → EVAL_ERROR (exit 1)" "1,EVAL_ERROR" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
eq "溢出 tick 原子回滚：hash 不变" "$H_OVF" "$($V --world "$BASE/ovf" hash | jget "d['data']['hash']")"
eq "溢出 tick 原子回滚：world.bin 字节不变" "$B_OVF" "$(sha256sum "$BASE/ovf/.vibeloom/world.bin" | awk '{print $1}')"
eq "溢出 tick：不写事件（行数不变）" "$L_OVF" "$(wc -l < "$BASE/ovf/.vibeloom/events.log")"
eq "溢出后 pending 保留（再 step 仍失败）" "EVAL_ERROR" "$(code --world "$BASE/ovf" step --ticks 1)"

echo "########## 静态门禁（禁浮点/禁壁钟/只读面/投影白名单/依赖方向） ##########"
if bash "$ROOT/scripts/check_p2_determinism.sh" >/dev/null 2>&1; then
  echo "  [PASS] check_p2_determinism.sh 通过"; PASS=$((PASS+1))
else
  echo "  [FAIL] check_p2_determinism.sh 失败"; FAIL=$((FAIL+1))
fi

echo ""
echo "==== 04 小计: PASS=$PASS FAIL=$FAIL ===="
