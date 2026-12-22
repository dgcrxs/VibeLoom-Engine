#!/usr/bin/env bash
# scripts/check_projection_whitelist.sh —— 哈希投影白名单门禁（docs/22 §6, docs/26 §2.1, R-P2-04）
# `logical_state_projection` 函数体只允许出现 6 个白名单字段名，
# 严禁 `value_cache` / `cache_fingerprint` / `layout` / `support` / `components` / `resources` 等。
# 退出码：0=通过；1=命中（CI 阻断）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SRC="engine/vibeloom-world/src/world.rs"
if [ ! -f "$SRC" ]; then
  echo "GATE_FAIL: 缺少 $SRC" >&2
  exit 1
fi

# 抽取 fn logical_state_projection 函数体（到下一个顶层 `    }` 结束）
BODY="$(awk '/pub fn logical_state_projection/{flag=1} flag{print} flag && /^    }$/{exit}' "$SRC")"
if [ -z "$BODY" ]; then
  echo "GATE_FAIL: 未找到 logical_state_projection 函数体" >&2
  exit 1
fi

BAD="$(printf '%s\n' "$BODY" | grep -nE 'value_cache|cache_fingerprint|layout|support_box|grounded|components|resources' || true)"
if [ -n "$BAD" ]; then
  echo "GATE_FAIL: 哈希投影出现白名单外字段：" >&2
  echo "$BAD" >&2
  exit 1
fi

# 投影结构体字段固定 6 项（顺序即编码序）
FIELDS="$(awk '/pub struct LogicalStateProjection/{flag=1} flag{print} flag && /^}$/{exit}' \
  engine/vibeloom-world/src/types.rs | grep -cE '^[[:space:]]*pub [a-z_]+:' || true)"
if [ "$FIELDS" != "6" ]; then
  echo "GATE_FAIL: LogicalStateProjection 必须恰 6 字段（实测 $FIELDS）" >&2
  exit 1
fi

# NodeProjection 固定 3 字段
NFIELDS="$(awk '/pub struct NodeProjection/{flag=1} flag{print} flag && /^}$/{exit}' \
  engine/vibeloom-world/src/types.rs | grep -cE '^[[:space:]]*pub [a-z_]+:' || true)"
if [ "$NFIELDS" != "3" ]; then
  echo "GATE_FAIL: NodeProjection 必须恰 3 字段（实测 $NFIELDS）" >&2
  exit 1
fi

# F4 追加：场景投影白名单（SceneProjection 恰 10 字段，排除 scene_hash 自身/
# render_settings/布局字段；SCENE_DOMAIN_SEP 17B）。不改动既有逻辑投影检查语义。
OBSERVE_HASH="engine/vibeloom-observe/src/hash.rs"
if [ ! -f "$OBSERVE_HASH" ]; then
  echo "GATE_FAIL: 缺少 $OBSERVE_HASH" >&2
  exit 1
fi
SP_BODY="$(awk '/pub struct SceneProjection/{flag=1} flag{print} flag && /^}$/{exit}' "$OBSERVE_HASH")"
SP_FIELDS="$(printf '%s\n' "$SP_BODY" | grep -cE '^[[:space:]]*pub [a-z_]+:' || true)"
if [ "$SP_FIELDS" != "10" ]; then
  echo "GATE_FAIL: SceneProjection 必须恰 10 字段（实测 $SP_FIELDS）" >&2
  exit 1
fi
SP_BAD="$(printf '%s\n' "$SP_BODY" | grep -nE 'scene_hash|render_settings|layout|pan|zoom|selected' || true)"
if [ -n "$SP_BAD" ]; then
  echo "GATE_FAIL: 场景投影出现白名单外字段：" >&2
  echo "$SP_BAD" >&2
  exit 1
fi
SEP_LEN="$(grep -n 'SCENE_DOMAIN_SEP: &\[u8\] = b"VIBELOOM_SCENE_V1"' "$OBSERVE_HASH" | wc -l)"
if [ "$SEP_LEN" != "1" ]; then
  echo "GATE_FAIL: SCENE_DOMAIN_SEP 必须为字面量 VIBELOOM_SCENE_V1" >&2
  exit 1
fi

echo "GATE_PASS: check_projection_whitelist (projection 6 字段 / NodeProjection 3 字段 / SceneProjection 10 字段，无派生字段泄露)"
