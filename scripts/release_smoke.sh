#!/usr/bin/env bash
# scripts/release_smoke.sh —— VibeLoom v0.1.0 发布冒烟 / CI 硬门禁
# 用法: ./scripts/release_smoke.sh [vloom二进制路径，默认 ./target/release/vloom]
# 退出码: 0=GATE_PASS；非0=GATE_FAIL（可直接作 CI gate）
set -euo pipefail

BIN="${1:-./target/release/vloom}"
GH01="0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1"
GH04="0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782"
W="$(mktemp -d /tmp/vloom_smoke.XXXXXX)"
trap 'rm -rf "$W"' EXIT

fail() { echo "GATE_FAIL: $*" >&2; exit 1; }

[ -x "$BIN" ] || fail "binary not found or not executable: $BIN"
"$BIN" --version | grep -q '0.1.0' || fail "version mismatch (expect 0.1.0)"

# 1) init -> GH-01
out="$("$BIN" init --world "$W" --seed 0 --json)"
echo "$out" | grep -q "$GH01" || fail "GH-01 mismatch: $out"

# 2) node add -> QUEUED
out="$("$BIN" node add --world "$W" --type const --params value=5 --json)"
echo "$out" | grep -q '"code":"QUEUED"' || fail "node add not QUEUED: $out"

# 3) step --ticks 1 -> GH-04
out="$("$BIN" step --world "$W" --ticks 1 --json)"
echo "$out" | grep -q "$GH04" || fail "GH-04 mismatch: $out"

# 4) hash -> GH-04
out="$("$BIN" hash --world "$W" --json)"
echo "$out" | grep -q "$GH04" || fail "hash mismatch: $out"

# 5) snapshot save
out="$("$BIN" snapshot save --world "$W" --tag base --json)"
echo "$out" | grep -q 'SNAPSHOT_OK' || fail "snapshot save failed: $out"

# 6) verify CI 硬门禁 + 零副作用
before="$(sha256sum "$W/.vibeloom/world.bin" | awk '{print $1}')"
out="$("$BIN" verify --world "$W" --scenario save-step-restore --json)"
echo "$out" | grep -q '"passed":true' || fail "verify passed!=true: $out"
after="$(sha256sum "$W/.vibeloom/world.bin" | awk '{print $1}')"
[ "$before" = "$after" ] || fail "verify mutated world.bin (non-deterministic side effect)"

echo "GATE_PASS (GH-01/GH-04 matched, verify passed, zero side-effect)"
