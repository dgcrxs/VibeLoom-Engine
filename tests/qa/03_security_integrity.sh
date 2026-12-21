#!/usr/bin/env bash
# QA 独立验证脚本 03：事件链防篡改 + 快照损坏原子性 + 轮转 + 派生索引 + 全命令 + 性能基线
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_integ_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)" 2>/dev/null; }
code() { $V "$@" 2>/dev/null | jget "d.get('code')"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
mk(){ mkdir -p "$BASE/$1"; $V --world "$BASE/$1" init >/dev/null; }

echo "########## 事件链防篡改：篡改 events.log → verify 检出 chain 断裂 ##########"
mk tamper
$V --world "$BASE/tamper" node add --type const --params value=5 >/dev/null
$V --world "$BASE/tamper" step --ticks 1 >/dev/null
$V --world "$BASE/tamper" node set-param --id n1 --param value=7 >/dev/null
$V --world "$BASE/tamper" step --ticks 1 >/dev/null
echo "  events 行数=$(wc -l < "$BASE/tamper/.vibeloom/events.log")"
# 篡改第 1 行 tick 值（保持 JSON 合法，仅破坏 chain）
python3 -c "
import json,sys
p='$BASE/tamper/.vibeloom/events.log'
lines=open(p).read().splitlines()
j=json.loads(lines[0]); j['tick']=999
lines[0]=json.dumps(j)
open(p,'w').write('\n'.join(lines)+'\n')
"
TC=$($V --world "$BASE/tamper" verify --scenario save-step-restore 2>/dev/null | jget "d['code']")
eq "篡改事件链 → verify 返回 HASH_MISMATCH" "HASH_MISMATCH" "$TC"
$V --world "$BASE/tamper" verify --scenario save-step-restore >/dev/null 2>&1; EC=$?
if [ "$EC" -ne 0 ]; then ok "verify 失败退出码非0 (exit=$EC)"; else no "verify 失败却 exit 0"; fi

echo "########## 快照损坏 → RESTORE_FAIL + 原 world 字节不变 ##########"
mk snapdam
$V --world "$BASE/snapdam" node add --type const --params value=5 >/dev/null
$V --world "$BASE/snapdam" step --ticks 1 >/dev/null
SID=$($V --world "$BASE/snapdam" snapshot save --tag base | jget "d['data']['snapshot_id']")
SNAP="$BASE/snapdam/.vibeloom/snapshots/${SID}.vlsnap"
WB="$BASE/snapdam/.vibeloom/world.bin"
WB_BEFORE=$(sha256sum "$WB" | awk '{print $1}')
python3 -c "
p='$SNAP'; b=bytearray(open(p,'rb').read()); b[11]^=0xff; open(p,'wb').write(b)
"
RC=$(code --world "$BASE/snapdam" snapshot restore --id "$SID")
eq "损坏快照 → RESTORE_FAIL" "RESTORE_FAIL" "$RC"
WB_AFTER=$(sha256sum "$WB" | awk '{print $1}')
eq "RESTORE_FAIL 后 world.bin 字节不变" "$WB_BEFORE" "$WB_AFTER"

echo "########## replay 错误目标哈希 → HASH_MISMATCH + expected/actual ##########"
mk rhash
CP="$BASE/cmds.json"; printf '[{"kind":"node_add","type":"const","params":{"value":5}},{"kind":"step","ticks":1}]\n' > "$CP"
BADHASH=0xdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef
OUT=$($V --world "$BASE/rhash" replay --commands "$CP" --to-hash "$BADHASH" 2>/dev/null)
RC=$(echo "$OUT" | jget "d['code']")
EXP=$(echo "$OUT" | jget "d['data']['expected']")
ACT=$(echo "$OUT" | jget "d['data']['actual']")
eq "错误目标哈希 → HASH_MISMATCH" "HASH_MISMATCH" "$RC"
eq "HASH_MISMATCH 返回 expected" "$BADHASH" "$EXP"
if [[ "$ACT" == 0x* ]]; then ok "HASH_MISMATCH 返回 actual 哈希"; else no "actual 缺失: $ACT"; fi

echo "########## 快照轮转保留 20 ##########"
mk rot
for i in $(seq 1 23); do $V --world "$BASE/rot" snapshot save --tag "s$i" >/dev/null; done
CNT=$($V --world "$BASE/rot" snapshot list | jget "d['data']['count']")
eq "save 23 次后保留 20" "20" "$CNT"

echo "########## restore 后派生索引 next_node_seq 恢复 ##########"
mk idx
for i in 1 2 3 4 5; do $V --world "$BASE/idx" node add --type const --params value=1 >/dev/null; done
$V --world "$BASE/idx" step --ticks 1 >/dev/null
SID=$($V --world "$BASE/idx" snapshot save --tag base | jget "d['data']['snapshot_id']")
N6=$($V --world "$BASE/idx" node add --type const --params value=9 | jget "d['data']['node_id']")
eq "restore 前新增节点为 n6" "n6" "$N6"
$V --world "$BASE/idx" step --ticks 1 >/dev/null
$V --world "$BASE/idx" snapshot restore --id "$SID" >/dev/null
N6B=$($V --world "$BASE/idx" node add --type const --params value=9 | jget "d['data']['node_id']")
eq "restore 后 next_node_seq 恢复(仍得 n6)" "n6" "$N6B"

echo "########## verify replay 场景 ##########"
mk vr
VR=$($V --world "$BASE/vr" verify --scenario replay --script "$CP" 2>/dev/null | jget "d['code']")
eq "verify --scenario replay 通过" "REPLAY_MATCH" "$VR"

echo "########## CLI 全命令冒烟（20 命令）##########"
# 注：为规避已记录的 BUG-QA-001（同节点对多边误判环），冒烟采用不同上游连 a/b 的 DAG
mk smoke
$V --world "$BASE/smoke" node add --type const --params value=5 >/dev/null
$V --world "$BASE/smoke" node add --type const --params value=3 >/dev/null
$V --world "$BASE/smoke" node add --type add >/dev/null
$V --world "$BASE/smoke" node list >/dev/null
$V --world "$BASE/smoke" step --ticks 1 >/dev/null
$V --world "$BASE/smoke" link --from n1 --to n3 --input a >/dev/null
$V --world "$BASE/smoke" link --from n2 --to n3 --input b >/dev/null
$V --world "$BASE/smoke" step --ticks 1 >/dev/null
# 单独记录 BUG-QA-001 断言（预期失败，证明缺陷存在）
BUGC=$(mk bugqa001 >/dev/null 2>&1; $V --world "$BASE/bugqa001" node add --type const --params value=5 >/dev/null; $V --world "$BASE/bugqa001" node add --type add >/dev/null; $V --world "$BASE/bugqa001" step --ticks 1 >/dev/null; $V --world "$BASE/bugqa001" link --from n1 --to n2 --input a >/dev/null; $V --world "$BASE/bugqa001" link --from n1 --to n2 --input b >/dev/null; $V --world "$BASE/bugqa001" step --ticks 1 >/dev/null; $V --world "$BASE/bugqa001" validate --rule acyclic 2>/dev/null | jget "d['data']['results'][0]['result']")
echo "  [BUG-QA-001] 同节点对多边 DAG 的 acyclic=$BUGC (期望 PASS，实际 FAIL 即为缺陷复现)"
C1=$(code --world "$BASE/smoke" graph --format json); C2=$(code --world "$BASE/smoke" graph --format dot)
C3=$(code --world "$BASE/smoke" eval); C4=$(code --world "$BASE/smoke" eval --node n2)
C5=$(code --world "$BASE/smoke" query --kind state --target n1); C6=$(code --world "$BASE/smoke" query --kind result --target n2)
C7=$(code --world "$BASE/smoke" query --kind slice --target n2); C8=$(code --world "$BASE/smoke" validate)
C9=$(code --world "$BASE/smoke" validate --rule acyclic); C10=$(code --world "$BASE/smoke" events --since 0 --limit 2)
C11=$(code --world "$BASE/smoke" audit --node n2); C12=$(code --world "$BASE/smoke" hash)
C13=$(code --world "$BASE/smoke" snapshot save --tag x); C14=$(code --world "$BASE/smoke" snapshot list)
LID=$($V --world "$BASE/smoke" graph | jget "d['data']['links'][0]['link_id']")
C15=$(code --world "$BASE/smoke" unlink --link "$LID")
C16=$(code --world "$BASE/smoke" node remove --id n3)
C17=$(code --world "$BASE/smoke" node set-param --id n1 --param value=8)
C18=$(code --world "$BASE/smoke" step --ticks 1)
ALL="$C1 $C2 $C3 $C4 $C5 $C6 $C7 $C8 $C9 $C10 $C11 $C12 $C13 $C14 $C15 $C16 $C17 $C18"
BAD=$(echo "$ALL" | tr ' ' '\n' | grep -vE '^(QUERY_RESULT|HASH_OK|VALIDATE_OK|AUDIT_OK|SNAPSHOT_OK|QUEUED|OK|REPLAY_MATCH|BUDGET_QUEUED)$' | tr '\n' ' ')
if [ -z "$BAD" ]; then ok "18 个只读/变更命令全部返回成功码"; else no "存在异常码: $BAD"; fi
eq "非法 graph format → ERR_SCHEMA_INVALID" "ERR_SCHEMA_INVALID" "$(code --world "$BASE/smoke" graph --format xml)"

echo "########## 性能轻量基线：step 1000 ticks ##########"
mk perf
$V --world "$BASE/perf" node add --type const --params value=5 >/dev/null
START=$(date +%s%N)
$V --world "$BASE/perf" step --ticks 1000 >/dev/null
END=$(date +%s%N)
MS=$(( (END-START)/1000000 ))
echo "  1000 ticks 耗时=${MS}ms (含进程启动+落盘+2000 事件写入)"
if [ "$MS" -lt 60000 ]; then ok "性能基线 <60s"; else no "性能基线过慢 ${MS}ms"; fi

echo ""
echo "==== 03 小计: PASS=$PASS FAIL=$FAIL ===="
