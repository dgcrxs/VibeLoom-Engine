#!/usr/bin/env bash
# QA 独立验证脚本 01：黄金值 + DH-01/03/04/05/07 + Bug 回归
# 由质量保障工程师「严过关」独立编写运行，不依赖后端脚本/golden_baseline 测试。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
BASE="/tmp/qa_core_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
hash_files(){ for f in "$1/.vibeloom/world.bin" "$1/.vibeloom/events.log"; do if [ -f "$f" ]; then sha256sum "$f"; else echo "NONE $f"; fi; done; }

echo "########## 01 黄金值独立 CLI 复现（v0.1 口径：--schema-version 1） ##########"
# 口径变更（docs/40 §6 → docs/52 §八 → docs/72 C-1 → docs/81 C-9）：init 默认 schema_version 1 → 2 → 3 → 4 → 5。
# GH-01/GH-04 属 v0.1（sv=1）黄金值、GH-02 属 v0.2（sv=2），回归时显式指定 --schema-version 1|2；
# 默认 init 现为 sv=5 → GH-F6-00；sv=4 复现 GH-F5-00，GH-P3-00 由 --schema-version 3 复现。
D="$BASE/gh"; mkdir -p "$D"
GH01=0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1
GH02=0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984
GH04=0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782
H_INIT=$($V --world "$D" init --schema-version 1 | jget "d['data']['hash']")
eq "GH-01 空 World init (sv=1)" "$GH01" "$H_INIT"
D2="$BASE/gh2"; mkdir -p "$D2"
H_INIT2=$($V --world "$D2" init --schema-version 2 | jget "d['data']['hash']")
eq "GH-02 空 World init --schema-version 2" "$GH02" "$H_INIT2"
D3="$BASE/gh3"; mkdir -p "$D3"
GHP300=0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274
H_INIT3=$($V --world "$D3" init --schema-version 3 | jget "d['data']['hash']")
eq "GH-P3-00 空 World init --schema-version 3" "$GHP300" "$H_INIT3"
D4="$BASE/gh4"; mkdir -p "$D4"
GHF500=0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad
H_INIT4=$($V --world "$D4" init --schema-version 4 | jget "d['data']['hash']")
eq "GH-F5-00 空 World init --schema-version 4" "$GHF500" "$H_INIT4"
D4F6="$BASE/gh_f6"; mkdir -p "$D4F6"
eq "GH-F6-00 空 World init 默认 sv=5" "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed" "$($V --world "$D4F6" init | jget "d['data']['hash']")"
$V --world "$D" node add --type const --params value=5 >/dev/null
H_STEP=$($V --world "$D" step --ticks 1 | jget "d['data']['final_hash']")
eq "GH-04 n1=5 step1 final_hash" "$GH04" "$H_STEP"
H_EVAL=$($V --world "$D" eval | jget "d['data']['hash']")
eq "GH-04 eval 后 hash 不变" "$GH04" "$H_EVAL"

echo "########## DH-01 save→step N→restore→step N 逐 tick 一致 ##########"
D="$BASE/dh01"; mkdir -p "$D"
$V --world "$D" init >/dev/null
$V --world "$D" node add --type const --params value=5 >/dev/null
$V --world "$D" step --ticks 1 >/dev/null
SID=$($V --world "$D" snapshot save --tag base | jget "d['data']['snapshot_id']")
SEQ_A=$($V --world "$D" step --ticks 3 | jget "json.dumps(d['data']['per_tick_hash'])")
$V --world "$D" snapshot restore --id "$SID" >/dev/null
SEQ_B=$($V --world "$D" step --ticks 3 | jget "json.dumps(d['data']['per_tick_hash'])")
echo "  seq_a=$SEQ_A"
echo "  seq_b=$SEQ_B"
eq "DH-01 两序列逐 tick 相等" "$SEQ_A" "$SEQ_B"

echo "########## DH-02 replay --to-hash 匹配（GH-04 为 sv=1 口径） ##########"
D="$BASE/dh02"; mkdir -p "$D"
$V --world "$D" init --schema-version 1 >/dev/null
CP="$BASE/cmds.json"; printf '[{"kind":"node_add","type":"const","params":{"value":5}},{"kind":"step","ticks":1}]\n' > "$CP"
RCODE=$($V --world "$D" replay --commands "$CP" --to-hash "$GH04" | jget "d['code']")
eq "DH-02 replay to-hash GH-04" "REPLAY_MATCH" "$RCODE"
RHASH=$($V --world "$D" hash | jget "d['data']['hash']")
eq "DH-02 replay 后原 world 未被修改(仍空)" "$GH01" "$RHASH"

echo "########## DH-03 同序列两次独立执行 final_hash 一致 ##########"
for tag in a b; do
  D="$BASE/dh03_$tag"; mkdir -p "$D"
  $V --world "$D" init --schema-version 1 >/dev/null
  $V --world "$D" node add --type const --params value=5 >/dev/null
  $V --world "$D" node add --type add >/dev/null
  $V --world "$D" step --ticks 1 >/dev/null
  $V --world "$D" link --from n1 --to n2 --input a >/dev/null
  $V --world "$D" link --from n1 --to n2 --input b >/dev/null
  $V --world "$D" step --ticks 2 >/dev/null
  eval "FH_$tag=\$($V --world \"$D\" hash | jget \"d['data']['hash']\")"
done
echo "  run_a=$FH_a  run_b=$FH_b"
eq "DH-03 两次独立执行 final_hash 一致" "$FH_a" "$FH_b"

echo "########## DH-05 seed 设置 + save/restore RNG 状态恢复 ##########"
D="$BASE/dh05"; mkdir -p "$D"
$V --world "$D" --seed 12345 init >/dev/null
RP0=$($V --world "$D" hash | jget "d['data']['rng_pos']")
eq "DH-05 seed=12345 初始 rng_pos" "12345" "$RP0"
$V --world "$D" node add --type const --params value=5 >/dev/null
$V --world "$D" step --ticks 1 >/dev/null
SID=$($V --world "$D" snapshot save --tag s | jget "d['data']['snapshot_id']")
$V --world "$D" step --ticks 3 >/dev/null
RPA=$($V --world "$D" hash | jget "d['data']['rng_pos']")
$V --world "$D" snapshot restore --id "$SID" >/dev/null
$V --world "$D" step --ticks 3 >/dev/null
RPB=$($V --world "$D" hash | jget "d['data']['rng_pos']")
eq "DH-05 restore 后 rng_pos 一致" "$RPA" "$RPB"

echo "########## DH-04 禁读壁钟（源码扫描）##########"
CW=$(grep -rnE "SystemTime|Instant::now|thread_rng|std::time|UNIX_EPOCH|rand::thread" "$ROOT/engine" "$ROOT/cli" --include=*.rs | grep -v '#\[cfg(test)\]' || true)
if [ -z "$CW" ]; then ok "DH-04 源码无壁钟/线程随机源"; else no "DH-04 发现壁钟调用: $CW"; fi

echo "########## DH-07 两次 init world.bin 字节级一致 ##########"
D1="$BASE/dh07a"; D2="$BASE/dh07b"; mkdir -p "$D1" "$D2"
$V --world "$D1" init >/dev/null; $V --world "$D2" init >/dev/null
S1=$(sha256sum "$D1/.vibeloom/world.bin" | awk '{print $1}')
S2=$(sha256sum "$D2/.vibeloom/world.bin" | awk '{print $1}')
eq "DH-07 两次 init world.bin sha256 一致" "$S1" "$S2"

echo "########## Bug 回归：verify/replay 前后 world.bin + events.log 字节不变 ##########"
D="$BASE/bug"; mkdir -p "$D"
$V --world "$D" init --schema-version 1 >/dev/null
BEFORE=$(hash_files "$D")
$V --world "$D" verify --scenario save-step-restore >/dev/null
$V --world "$D" replay --commands "$CP" --to-hash "$GH04" >/dev/null
AFTER=$(hash_files "$D")
if [ "$BEFORE" = "$AFTER" ]; then ok "Bug 回归 verify/replay 前后 world.bin+events.log 完全一致"; else no "Bug 回归 文件被修改"; echo "--before--"; echo "$BEFORE"; echo "--after--"; echo "$AFTER"; fi

echo "########## 命令预算：每 tick 256 命令上限 ##########"
D="$BASE/budget"; mkdir -p "$D"
$V --world "$D" init >/dev/null
for i in $(seq 1 256); do $V --world "$D" node add --type const --params value=1 >/dev/null 2>&1; done
B257=$($V --world "$D" node add --type const --params value=1 2>/dev/null | jget "d['code']")
eq "超预算第257命令 BUDGET_EXCEEDED" "BUDGET_EXCEEDED" "$B257"

echo ""
echo "==== 01 小计: PASS=$PASS FAIL=$FAIL ===="
echo "$PASS $FAIL" > "$BASE/count01"
