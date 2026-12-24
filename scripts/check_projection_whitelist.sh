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

# F5/F6 追加：逻辑投影函数体不得出现 F5/F6 节点类型名（防投影分叉，docs/73 §11.5 / docs/82 §11.4）
PROJ_F6="$(printf '%s\n' "$BODY" | grep -nE '\b(Asset|Shape2D|Mesh|Transform|Material|UV|Extrude)\b' || true)"
if [ -n "$PROJ_F6" ]; then
  echo "GATE_FAIL: logical_state_projection 出现 F5/F6 节点类型名：" >&2
  echo "$PROJ_F6" >&2
  exit 1
fi
# F5 追加：两个独立哈希域字面量各恰 1 处
for PAIR in \
  'engine/vibeloom-asset/src/hash.rs:ASSET_MANIFEST_DOMAIN_SEP:b"VIBELOOM_ASSET_MANIFEST_V1"' \
  'engine/vibeloom-asset/src/hash.rs:BUNDLE_DOMAIN_SEP:b"VIBELOOM_BUNDLE_V1"'; do
  FILE="$(echo "$PAIR" | cut -d: -f1)"
  NAME="$(echo "$PAIR" | cut -d: -f2)"
  LIT="$(echo "$PAIR" | cut -d: -f3)"
  CNT="$(grep -c "${NAME}: &\[u8\] = ${LIT}" "$FILE" || true)"
  if [ "$CNT" != "1" ]; then
    echo "GATE_FAIL: ${NAME} 必须为字面量 ${LIT}（实测 $CNT 处）" >&2
    exit 1
  fi
done
# F5 追加：ManifestPreimage 恰 6 字段、BundlePreimage 恰 8 字段，均排除自身与 render_settings
for PAIR in 'ManifestPreimage:6:manifest_hash|render_settings' 'BundlePreimage:8:bundle_hash|render_settings'; do
  NAME="$(echo "$PAIR" | cut -d: -f1)"
  N="$(echo "$PAIR" | cut -d: -f2)"
  BAD="$(echo "$PAIR" | cut -d: -f3)"
  B="$(awk "/pub struct ${NAME}/{flag=1} flag{print} flag && /^}$/{exit}" engine/vibeloom-asset/src/hash.rs)"
  C="$(printf '%s\n' "$B" | grep -cE '^[[:space:]]*pub [a-z_]+:' || true)"
  if [ "$C" != "$N" ]; then
    echo "GATE_FAIL: ${NAME} 必须恰 ${N} 字段（实测 $C）" >&2
    exit 1
  fi
  H="$(printf '%s\n' "$B" | grep -nE "$BAD" || true)"
  if [ -n "$H" ]; then
    echo "GATE_FAIL: ${NAME} 出现排除字段：$H" >&2
    exit 1
  fi
done
# SnapshotPayload 固定 10 字段
SPAY_FIELDS="$(awk '/pub struct SnapshotPayload/{flag=1} flag{print} flag && /^}$/{exit}' \
  engine/vibeloom-world/src/types.rs | grep -cE '^[[:space:]]*pub [a-z_]+:' || true)"
if [ "$SPAY_FIELDS" != "10" ]; then
  echo "GATE_FAIL: SnapshotPayload 必须恰 10 字段（实测 $SPAY_FIELDS）" >&2
  exit 1
fi


# F6 追加：SceneGraphPreimage 恰 12 字段且排除自身/布局/渲染设置；23B 独立域字面量恰 1 处（docs/82 §7.4 / §11.4）
SG_HASH="engine/vibeloom-scene/src/hash.rs"
if [ ! -f "$SG_HASH" ]; then
  echo "GATE_FAIL: 缺少 $SG_HASH" >&2
  exit 1
fi
SGP_BODY="$(awk '/pub struct SceneGraphPreimage/{flag=1} flag{print} flag && /^}$/{exit}' "$SG_HASH")"
SGP_FIELDS="$(printf '%s\n' "$SGP_BODY" | grep -cE '^[[:space:]]*pub [a-z0-9_]+:' || true)"
if [ "$SGP_FIELDS" != "12" ]; then
  echo "GATE_FAIL: SceneGraphPreimage 必须恰 12 字段（实测 $SGP_FIELDS）" >&2
  exit 1
fi
SGP_BAD="$(printf '%s\n' "$SGP_BODY" | grep -nE 'scene_graph_hash|render_settings|render_hints|layout|pan|zoom|selected' || true)"
if [ -n "$SGP_BAD" ]; then
  echo "GATE_FAIL: SceneGraphPreimage 出现排除字段：$SGP_BAD" >&2
  exit 1
fi
SG_SEP="$(grep -c 'SCENE_GRAPH_DOMAIN_SEP: &\[u8\] = b"VIBELOOM_SCENE_GRAPH_V1"' "$SG_HASH" || true)"
if [ "$SG_SEP" != "1" ]; then
  echo "GATE_FAIL: SCENE_GRAPH_DOMAIN_SEP 必须为字面量 VIBELOOM_SCENE_GRAPH_V1（实测 $SG_SEP 处）" >&2
  exit 1
fi
SG_LEN="$(grep -c 'SCENE_GRAPH_DOMAIN_SEP_LEN: usize = 23' "$SG_HASH" || true)"
if [ "$SG_LEN" != "1" ]; then
  echo "GATE_FAIL: SCENE_GRAPH_DOMAIN_SEP_LEN 必须为 23（实测 $SG_LEN 处）" >&2
  exit 1
fi

echo "GATE_PASS: check_projection_whitelist (projection 6 字段 / NodeProjection 3 字段 / SceneProjection 10 字段 / SceneGraphPreimage 12 字段，无派生字段泄露)"
