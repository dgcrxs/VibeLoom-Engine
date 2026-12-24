#!/usr/bin/env bash
# scripts/check_no_mut_world.sh —— 只读契约面静态门禁（NFR-05 / IV-03 / docs/43 §七 / docs/55 §3.1）
# 只读命令（query / 语义查询 / validate / frame / export）不得出现 `&mut World` 或可变借用。
# 覆盖：契约面只读文件 + 整个 `vibeloom-video` 领域 crate（只读观察者）。
# 退出码：0=通过；1=命中（CI 阻断）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

TARGETS=(
  "engine/vibeloom-contract/src/query.rs"
  "engine/vibeloom-contract/src/semantic.rs"
  "engine/vibeloom-contract/src/validation.rs"
  "engine/vibeloom-contract/src/frame.rs"
  "engine/vibeloom-video/src"
  # F4：只读观察者契约面 + 领域 crate + CLI preview 入口（docs/64 §8.1）
  "engine/vibeloom-contract/src/observe.rs"
  "engine/vibeloom-observe/src"
  "cli/vloom/src/commands/preview.rs"
  # F5：资产领域 crate（只读函数全 &self/&World，零可变 World / persist / record_event / recompute_hash）
  "engine/vibeloom-asset/src"
  # F6：只读场景几何领域 crate + 契约面 + CLI scene 入口（docs/82 §11.4）
  "engine/vibeloom-scene/src"
  "engine/vibeloom-contract/src/scene.rs"
  "cli/vloom/src/commands/scene.rs"
)

HIT=0
for f in "${TARGETS[@]}"; do
  if [ -d "$f" ]; then
    # 目录（领域 crate）：递归扫描
    if [ "$f" = "engine/vibeloom-asset/src" ] || [ "$f" = "engine/vibeloom-scene/src" ]; then
      PAT='&mut[[:space:]]+([a-z_]+::)*World|&mut[[:space:]]+self\.world|mem::replace|\bpersist\b|\brecord_event\b|\brecompute_hash\b|\bapply_command\b'
    else
      PAT='&mut[[:space:]]+([a-z_]+::)*World|&mut[[:space:]]+self\.world|mem::replace'
    fi
    OUT="$(grep -rnE "$PAT" "$f" \
            | grep -vE ':[0-9]+:[[:space:]]*//' || true)"
  elif [ -f "$f" ]; then
    # 仅扫描代码行（跳过 // 注释与文档注释行）
    OUT="$(grep -nE '&mut[[:space:]]+([a-z_]+::)*World|&mut[[:space:]]+self\.world|mem::replace' "$f" \
            | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
  else
    echo "GATE_FAIL: 缺少只读契约面文件: $f" >&2
    exit 1
  fi
  if [ -n "$OUT" ]; then
    echo "GATE_FAIL: 只读面出现可变 World：$f" >&2
    echo "$OUT" >&2
    HIT=1
  fi
done

# 语义查询 / 帧求值 trait 方法必须全部 `&self`（docs/55 §3.1）
TRAIT_OUT="$(grep -nE 'fn[[:space:]]+(actor_state|reach)\(&mut' engine/vibeloom-contract/src/semantic.rs \
  | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$TRAIT_OUT" ]; then
  echo "GATE_FAIL: SemanticApi 方法签名必须为 &self" >&2
  echo "$TRAIT_OUT" >&2
  HIT=1
fi
FRAME_TRAIT_OUT="$(grep -nE 'fn[[:space:]]+(frame_at|export_sequence)\(&mut' engine/vibeloom-contract/src/frame.rs \
  | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$FRAME_TRAIT_OUT" ]; then
  echo "GATE_FAIL: FrameApi 方法签名必须为 &self" >&2
  echo "$FRAME_TRAIT_OUT" >&2
  HIT=1
fi
# F4：ObserveApi::project_scene 必须全 &self（docs/64 §7.1）
OBSERVE_TRAIT_OUT="$(grep -nE 'fn[[:space:]]+project_scene\(&mut' engine/vibeloom-contract/src/observe.rs \
  | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$OBSERVE_TRAIT_OUT" ]; then
  echo "GATE_FAIL: ObserveApi::project_scene 签名必须为 &self" >&2
  echo "$OBSERVE_TRAIT_OUT" >&2
  HIT=1
fi

# F5：AssetApi/BundleApi 六个只读方法签名必须全 &self（docs/75 §2.1）
F5_MUT="$(grep -nE 'fn[[:space:]]+(asset_ledger|asset_manifest|asset_export_bytes|bundle_export|bundle_verify|bundle_replay)\(&mut' \
  engine/vibeloom-contract/src/asset.rs | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$F5_MUT" ]; then
  echo "GATE_FAIL: F5 只读契约方法签名必须为 &self" >&2
  echo "$F5_MUT" >&2
  HIT=1
fi
# F5：bundle_verify / bundle_replay 的 impl 体内零 self.world（docs/75 §2.1 / §5.6）
for FN in bundle_verify bundle_replay; do
  COUNT="$(awk "/fn ${FN}\(/{flag=1;next} flag{print} flag && /^    }$/{exit}" \
    engine/vibeloom-contract/src/asset.rs | grep -c 'self\.world' || true)"
  if [ "$COUNT" != "0" ]; then
    echo "GATE_FAIL: fn ${FN} impl 体内 self.world 出现 $COUNT 次（须为 0）" >&2
    HIT=1
  fi
done

# F6：SceneApi 三个只读方法签名必须全 &self（docs/82 §8.1 / §11.4）
F6_TRAIT_OUT="$(grep -nE 'fn[[:space:]]+(project_scene_graph|scene_graph_json|scene_meshes)\(&mut' engine/vibeloom-contract/src/scene.rs \
  | grep -vE '^[0-9]+:[[:space:]]*//' || true)"
if [ -n "$F6_TRAIT_OUT" ]; then
  echo "GATE_FAIL: SceneApi 方法签名必须为 &self" >&2
  echo "$F6_TRAIT_OUT" >&2
  HIT=1
fi

if [ "$HIT" -ne 0 ]; then
  exit 1
fi
echo "GATE_PASS: check_no_mut_world (只读面零 &mut World；F5 资产层/F6 场景层 persist/record_event/recompute_hash 零命中；bundle verify/replay 零 self.world；SceneApi 全 &self)"
