#!/usr/bin/env bash
# QA 独立验证脚本 02：边界/异常 + affected_nodes + 审计 + 只读零副作用
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_bound_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)" 2>/dev/null; }
code() { $V "$@" 2>/dev/null | jget "d.get('code')"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
hashof(){ $V --world "$1" hash 2>/dev/null | jget "d['data']['hash']"; }
mk(){ mkdir -p "$BASE/$1"; $V --world "$BASE/$1" init >/dev/null; }

echo "########## 边界/异常错误码 ##########"
mk t0; eq "ticks=0 → ERR_TICKS_INVALID" "ERR_TICKS_INVALID" "$(code --world "$BASE/t0" step --ticks 0)"

mk ty; eq "非法类型 div → ERR_NODE_TYPE_UNKNOWN" "ERR_NODE_TYPE_UNKNOWN" "$(code --world "$BASE/ty" node add --type div)"

mk pt; eq "非法参数 value=abc → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/pt" node add --type const --params value=abc)"

mk pt2; eq "Add 节点带 value 参数 → ERR_PARAM_TYPE" "ERR_PARAM_TYPE" "$(code --world "$BASE/pt2" node add --type add --params value=5)"

mk nf; eq "删除不存在 node → ERR_NODE_NOT_FOUND" "ERR_NODE_NOT_FOUND" "$(code --world "$BASE/nf" node remove --id n99)"

mk dup; mkdir -p "$BASE/dup"; $V --world "$BASE/dup" init >/dev/null
eq "重复 init → ERR_SCHEMA_INVALID" "ERR_SCHEMA_INVALID" "$(code --world "$BASE/dup" init)"

echo "########## 成环检测 + 状态零变更 ##########"
mk cyc
for i in 1 2 3; do $V --world "$BASE/cyc" node add --type add >/dev/null; done
$V --world "$BASE/cyc" step --ticks 1 >/dev/null
$V --world "$BASE/cyc" link --from n1 --to n2 --input a >/dev/null
$V --world "$BASE/cyc" link --from n2 --to n3 --input a >/dev/null
$V --world "$BASE/cyc" step --ticks 1 >/dev/null
H_BEFORE=$(hashof "$BASE/cyc")
eq "自环 n1→n1 → ERR_CYCLE_DETECTED" "ERR_CYCLE_DETECTED" "$(code --world "$BASE/cyc" link --from n1 --to n1 --input a)"
eq "间接成环 n3→n1 → ERR_CYCLE_DETECTED" "ERR_CYCLE_DETECTED" "$(code --world "$BASE/cyc" link --from n3 --to n1 --input a)"
H_AFTER=$(hashof "$BASE/cyc")
eq "成环拒绝后状态哈希零变更" "$H_BEFORE" "$H_AFTER"

echo "########## EVAL_ERROR 溢出（禁 wrap）##########"
mk ovf
$V --world "$BASE/ovf" node add --type const --params value=9223372036854775807 >/dev/null
$V --world "$BASE/ovf" node add --type const --params value=1 >/dev/null
$V --world "$BASE/ovf" node add --type add >/dev/null
$V --world "$BASE/ovf" step --ticks 1 >/dev/null
$V --world "$BASE/ovf" link --from n1 --to n3 --input a >/dev/null
$V --world "$BASE/ovf" link --from n2 --to n3 --input b >/dev/null
eq "i64::MAX+1 → EVAL_ERROR" "EVAL_ERROR" "$(code --world "$BASE/ovf" step --ticks 1)"

echo "########## affected_nodes 依赖子图（P0-2/DR-02）##########"
mk aff
$V --world "$BASE/aff" node add --type const --params value=5 >/dev/null
for i in 2 3; do $V --world "$BASE/aff" node add --type add >/dev/null; done
$V --world "$BASE/aff" step --ticks 1 >/dev/null
$V --world "$BASE/aff" link --from n1 --to n2 --input a >/dev/null
$V --world "$BASE/aff" link --from n1 --to n2 --input b >/dev/null
$V --world "$BASE/aff" link --from n2 --to n3 --input a >/dev/null
$V --world "$BASE/aff" step --ticks 1 >/dev/null
AFF=$(code --world "$BASE/aff" node set-param --id n1 --param value=7)
AFFN=$($V --world "$BASE/aff" node set-param --id n1 --param value=7 2>/dev/null | jget "','.join(sorted(d['data']['affected_nodes']))")
echo "  set-param 返回 code=$AFF affected_nodes=$AFFN"
eq "set-param affected_nodes = n1,n2,n3 依赖子图" "n1,n2,n3" "$AFFN"

echo "########## 只读命令零副作用（IV-03/FV-06）##########"
mk ro
$V --world "$BASE/ro" node add --type const --params value=5 >/dev/null
$V --world "$BASE/ro" step --ticks 1 >/dev/null
H0=$(hashof "$BASE/ro")
$V --world "$BASE/ro" node list >/dev/null
$V --world "$BASE/ro" graph >/dev/null
$V --world "$BASE/ro" query --kind state --target n1 >/dev/null
$V --world "$BASE/ro" query --kind result --target n1 >/dev/null
$V --world "$BASE/ro" events >/dev/null
$V --world "$BASE/ro" validate >/dev/null
$V --world "$BASE/ro" audit --node n1 >/dev/null
$V --world "$BASE/ro" hash >/dev/null
H1=$(hashof "$BASE/ro")
eq "只读命令前后 hash 不变" "$H0" "$H1"

echo "########## audit 结构化因果链（P0-3/DR-03）##########"
mk aud
$V --world "$BASE/aud" node add --type const --params value=5 >/dev/null
$V --world "$BASE/aud" step --ticks 1 >/dev/null
$V --world "$BASE/aud" node set-param --id n1 --param value=7 >/dev/null
$V --world "$BASE/aud" step --ticks 1 >/dev/null
ACODE=$($V --world "$BASE/aud" audit --node n1 2>/dev/null | jget "d['code']")
ALEN=$($V --world "$BASE/aud" audit --node n1 2>/dev/null | jget "len(d['data']['causal_chain'])")
DIFF=$($V --world "$BASE/aud" audit --node n1 2>/dev/null | jget "d['data']['diff_sources']")
echo "  audit code=$ACODE causal_chain_len=$ALEN diff_sources=$DIFF"
eq "audit 返回 AUDIT_OK" "AUDIT_OK" "$ACODE"
if [ "$ALEN" -ge 1 ]; then ok "audit 因果链非空(结构化)"; else no "audit 因果链为空"; fi
LAYOUT=$($V --world "$BASE/aud" audit --node n1 2>/dev/null | grep -o 'layout' | head -1)
if [ -z "$LAYOUT" ]; then ok "audit 输出无 layout 字段(DR-01)"; else no "audit 出现 layout 字段"; fi
eq "audit 同时 node+hash → ERR_SCHEMA_INVALID" "ERR_SCHEMA_INVALID" "$(code --world "$BASE/aud" audit --node n1 --hash 0xabc)"

echo "########## 事件链 chain_hash 字段 ##########"
EV=$($V --world "$BASE/aud" events 2>/dev/null | jget "d['data']['events'][0]['chain_hash']")
if [[ "$EV" == 0x* ]]; then ok "事件含 chain_hash 字段"; else no "事件 chain_hash 缺失/格式错: $EV"; fi

echo ""
echo "==== 02 小计: PASS=$PASS FAIL=$FAIL ===="
