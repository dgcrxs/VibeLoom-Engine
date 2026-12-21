#!/usr/bin/env bash
# scripts/check_no_mut_world.sh —— 只读契约面静态门禁（NFR-05 / IV-03 / docs/43 §七）
# 只读命令（query / 语义查询 / validate）不得出现 `&mut World` 或可变借用。
# 退出码：0=通过；1=命中（CI 阻断）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

TARGETS=(
  "engine/vibeloom-contract/src/query.rs"
  "engine/vibeloom-contract/src/semantic.rs"
  "engine/vibeloom-contract/src/validation.rs"
)

HIT=0
for f in "${TARGETS[@]}"; do
  if [ ! -f "$f" ]; then
    echo "GATE_FAIL: 缺少只读契约面文件: $f" >&2
    exit 1
  fi
  # 仅扫描代码行（跳过 // 注释与文档注释行）
  OUT="$(grep -nE '&mut[[:space:]]+World|&mut[[:space:]]+self\.world|mem::replace' "$f" \
          | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
  if [ -n "$OUT" ]; then
    echo "GATE_FAIL: 只读面出现可变 World：$f" >&2
    echo "$OUT" >&2
    HIT=1
  fi
done

# 语义查询 trait 方法必须全部 `&self`
TRAIT_OUT="$(grep -nE 'fn[[:space:]]+(actor_state|reach)\(&mut' engine/vibeloom-contract/src/semantic.rs \
  | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$TRAIT_OUT" ]; then
  echo "GATE_FAIL: SemanticApi 方法签名必须为 &self" >&2
  echo "$TRAIT_OUT" >&2
  HIT=1
fi

if [ "$HIT" -ne 0 ]; then
  exit 1
fi
echo "GATE_PASS: check_no_mut_world (只读面零 &mut World)"
