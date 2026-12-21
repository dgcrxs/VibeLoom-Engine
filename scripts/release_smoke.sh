#!/usr/bin/env bash
# scripts/release_smoke.sh —— VibeLoom v0.2.0 发布冒烟 / CI 硬门禁
# 用法: ./scripts/release_smoke.sh [vloom二进制路径，默认 ./target/release/vloom]
# 退出码: 0=GATE_PASS；非0=GATE_FAIL（可直接作 CI gate）
#
# v0.2.0 口径变更（docs/40 §6 / docs/44 §七-1，已登记）：
#   `init` 默认 schema_version 1 → 2；GH-01/GH-04 属 v0.1(sv=1) 黄金值，
#   本脚本用 `init --schema-version 1` 复现，另用默认 init 断言 GH-02。
set -euo pipefail

BIN="${1:-./target/release/vloom}"
GH01="0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1"
GH02="0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984"
GH04="0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782"
GHP201="0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06"
GHP202="0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56"
GHP203="0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c"
GHP204="0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5"
W="$(mktemp -d /tmp/vloom_smoke.XXXXXX)"
trap 'rm -rf "$W"' EXIT

fail() { echo "GATE_FAIL: $*" >&2; exit 1; }

[ -x "$BIN" ] || fail "binary not found or not executable: $BIN"
"$BIN" --version | grep -q '0.2.0' || fail "version mismatch (expect 0.2.0)"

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

# 7) P2 冒烟：默认 init（sv=2）→ GH-02；5 节点 + 规则 → GH-P2-01/02/03/04
W2="$W/v2"; mkdir -p "$W2"
out="$("$BIN" init --world "$W2" --seed 0 --json)"
echo "$out" | grep -q "$GH02" || fail "GH-02 mismatch (default sv=2): $out"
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

echo "GATE_PASS (GH-01/GH-02/GH-04 + GH-P2-01..04 matched, validate OK, verify both scenarios passed, zero side-effect)"
