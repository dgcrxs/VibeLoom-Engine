#!/usr/bin/env bash
# scripts/check_p2_determinism.sh —— P2/P3 确定性 / 领域纪律静态门禁（docs/44 §四 / docs/55 §3.2）
#
# 检查项：
#  1. 领域 crate 禁浮点（f32/f64/sqrt/powf/to_radians）
#  2. 领域 crate 禁状态（static/thread_local/lazy_static/OnceLock）
#  3. 全仓禁壁钟 / 线程随机 / HashMap / HashSet（源码，排除 #[cfg(test)] 行内）
#  4. 依赖方向：world 不得依赖 geom/game；geom 零内部依赖；game 不得依赖 eval/contract
#  5. 只读契约面零 &mut World（转调 check_no_mut_world.sh）
#  6. 哈希投影白名单（转调 check_projection_whitelist.sh）
#
# 退出码：0=全通过；1=有命中（CI 阻断）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

P2_CRATES=(
  "engine/vibeloom-geom/src"
  "engine/vibeloom-game/src"
  "engine/vibeloom-video/src"
  "engine/vibeloom-observe/src"
)

FAIL=0
hit() { echo "GATE_FAIL: $*" >&2; FAIL=1; }

# 1) 禁浮点（P3 追加 vibeloom-video）
OUT="$(grep -rnE 'f32|f64|sqrt|powf|to_radians|sin\(|cos\(' engine/vibeloom-geom/src engine/vibeloom-game/src engine/vibeloom-video/src engine/vibeloom-observe/src || true)"
[ -z "$OUT" ] || hit "领域 crate 出现浮点：$OUT"

# 2) 禁状态
OUT="$(grep -rnE '\bstatic\b|thread_local|lazy_static|OnceLock|Mutex|RwLock' engine/vibeloom-geom/src engine/vibeloom-game/src engine/vibeloom-video/src engine/vibeloom-observe/src || true)"
[ -z "$OUT" ] || hit "领域 crate 出现全局/可变共享状态：$OUT"

# 2b) 领域 crate 禁文件 IO 与哈希容器（docs/55 §3.2：vibeloom-video 只读观察者，无 std::fs）
OUT="$(grep -rnE 'std::fs|File::|OpenOptions|fs::|HashMap|HashSet' engine/vibeloom-video/src engine/vibeloom-game/src engine/vibeloom-observe/src || true)"
[ -z "$OUT" ] || hit "领域 crate 出现文件 IO / 非确定容器：$OUT"

# F4：observe 依赖白名单（world + geom + video + serde/postcard/sha2，禁 eval/contract/...）
OBSERVE_DEPS="$(grep -nE 'vibeloom-(eval|contract|game|abi)|clap|anyhow|serde_json|thiserror' engine/vibeloom-observe/Cargo.toml || true)"
[ -z "$OBSERVE_DEPS" ] || hit "vibeloom-observe 依赖越界：$OBSERVE_DEPS"
# F4：world 不得反向依赖 observe（防环）
WORLD_OBSERVE_DEPS="$(grep -nE 'vibeloom-(observe|video|game|eval|contract)' engine/vibeloom-world/Cargo.toml || true)"
[ -z "$WORLD_OBSERVE_DEPS" ] || hit "vibeloom-world 反向依赖 observe：$WORLD_OBSERVE_DEPS"

# 3) 禁壁钟 / 随机 / 非确定容器
OUT="$(grep -rnE 'SystemTime|Instant::now|thread_rng|HashMap|HashSet|UNIX_EPOCH' engine cli --include='*.rs' \
        | grep -vE ':[0-9]+:[[:space:]]*//' || true)"
[ -z "$OUT" ] || hit "出现壁钟/线程随机/非确定容器：$OUT"

# 4) 依赖方向（Cargo.toml 白名单）
WORLD_DEPS="$(grep -nE 'vibeloom-(geom|game|eval|contract)' engine/vibeloom-world/Cargo.toml || true)"
[ -z "$WORLD_DEPS" ] || hit "vibeloom-world 出现反向依赖：$WORLD_DEPS"

# 依赖行 = 排除节头/元信息/注释/空行后的所有行；geom 必须一条也没有
GEOM_DEPS="$(grep -vE '^[[:space:]]*(#|\[|name|version|edition|license|$)' engine/vibeloom-geom/Cargo.toml || true)"
[ -z "$GEOM_DEPS" ] || hit "vibeloom-geom 必须零依赖：$GEOM_DEPS"

GAME_DEPS="$(grep -nE 'vibeloom-(eval|contract|abi)|clap|anyhow' engine/vibeloom-game/Cargo.toml || true)"
[ -z "$GAME_DEPS" ] || hit "vibeloom-game 依赖越界：$GAME_DEPS"

# P3：vibeloom-video 依赖白名单（world + geom + serde/postcard/sha2），禁 eval/contract/game/abi/cli/serde_json
VIDEO_DEPS="$(grep -nE 'vibeloom-(eval|contract|game|abi)|clap|anyhow|serde_json' engine/vibeloom-video/Cargo.toml || true)"
[ -z "$VIDEO_DEPS" ] || hit "vibeloom-video 依赖越界：$VIDEO_DEPS"

# P3：world 不得反向依赖 video（防环）
WORLD_VIDEO_DEPS="$(grep -nE 'vibeloom-(video|game|eval|contract)' engine/vibeloom-world/Cargo.toml || true)"
[ -z "$WORLD_VIDEO_DEPS" ] || hit "vibeloom-world 反向依赖：$WORLD_VIDEO_DEPS"

# F5：vibeloom-asset 依赖白名单（零新增第三方依赖：仅 world + serde/serde_json/sha2）
ASSET_DEPS="$(grep -vE '^[[:space:]]*(#|\[|name|version|edition|license|$)' engine/vibeloom-asset/Cargo.toml || true)"
OUT="$(printf '%s\n' "$ASSET_DEPS" | grep -vE '^(vibeloom-world|serde|serde_json|sha2)(\.workspace)?[[:space:]]*=' || true)"
[ -z "$OUT" ] || hit "vibeloom-asset 依赖越界（零新增第三方依赖）：$OUT"
# F5：资产层禁浮点（确定性），禁世界反向依赖 asset
OUT="$(grep -rnE 'f32|f64|sqrt|powf' engine/vibeloom-asset/src || true)"
[ -z "$OUT" ] || hit "vibeloom-asset 出现浮点：$OUT"
WORLD_ASSET_DEPS="$(grep -nE 'vibeloom-asset' engine/vibeloom-world/Cargo.toml || true)"
[ -z "$WORLD_ASSET_DEPS" ] || hit "vibeloom-world 反向依赖 asset（防环）：$WORLD_ASSET_DEPS"

# F6：vibeloom-scene 专项确定性门禁（docs/82 §7.6 / §9.2 / §11.4）
SCENE_SRC="engine/vibeloom-scene/src"
# ① 禁浮点，唯一豁免 float_view.rs；断言其存在且唯一
FV="$(find "$SCENE_SRC" -name 'float_view.rs' | wc -l)"
if [ "$FV" != "1" ]; then
  hit "vibeloom-scene 必须恰有 1 个 float_view.rs（实测 $FV）"
fi
OUT="$(grep -rnE --exclude=float_view.rs 'f32|f64|sqrt|powf|to_radians|sin\(|cos\(' "$SCENE_SRC" || true)"
[ -z "$OUT" ] || hit "vibeloom-scene（除 float_view.rs）出现浮点：$OUT"
# ② 反向依赖：hash/canonical/derive/scene_graph 不得引用 float_view
OUT="$(grep -nE 'float_view' "$SCENE_SRC/hash.rs" "$SCENE_SRC/canonical.rs" "$SCENE_SRC/derive.rs" "$SCENE_SRC/scene_graph.rs" || true)"
[ -z "$OUT" ] || hit "哈希/规范化/派生/场景图模块不得引用 float_view：$OUT"
# ③ 禁全局/可变共享状态/非确定容器
OUT="$(grep -rnE '\bstatic\b|thread_local|lazy_static|OnceLock|Mutex|RwLock|HashMap|HashSet' "$SCENE_SRC" \
  | grep -vE ":[0-9]+:[[:space:]]*//|&'static" || true)"
[ -z "$OUT" ] || hit "vibeloom-scene 出现全局状态/非确定容器：$OUT"
# ④ 依赖白名单：仅 world + asset + serde/serde_json/sha2
SCENE_DEPS="$(grep -vE '^[[:space:]]*(#|\[|name|version|edition|license|$)' engine/vibeloom-scene/Cargo.toml || true)"
OUT="$(printf '%s\n' "$SCENE_DEPS" | grep -vE '^(vibeloom-world|vibeloom-asset|serde|serde_json|sha2)(\.workspace)?[[:space:]]*=' || true)"
[ -z "$OUT" ] || hit "vibeloom-scene 依赖越界：$OUT"
# ⑤ world / asset 不得反向依赖 scene（防环）
OUT="$(grep -nE 'vibeloom-scene' engine/vibeloom-world/Cargo.toml engine/vibeloom-asset/Cargo.toml || true)"
[ -z "$OUT" ] || hit "world/asset 反向依赖 scene：$OUT"

# 5/6) 只读面与投影白名单
bash scripts/check_no_mut_world.sh || FAIL=1
bash scripts/check_projection_whitelist.sh || FAIL=1

if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
echo "GATE_PASS: check_p2_determinism (禁浮点/禁状态/禁壁钟/依赖方向/只读面/投影白名单 全部通过)"
