<div align="center">

**English** ｜ [简体中文](README.md)

# VibeLoom · 织界

**A deterministic creative foundation designed natively for Vibecoding · Built for 2D / 3D creation**

*VibeLoom — a deterministic creative world loom for vibecoding*

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.75%2B%20%7C%20edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.6.0-22D3EE.svg)](https://github.com/dgcrxs/VibeLoom-Engine/releases/tag/v0.6.0)
[![Docs](https://img.shields.io/badge/docs-90%20docs-818CF8.svg)](docs/00-交付总报告.md)
[![Tests](https://img.shields.io/badge/tests-179%20passed-brightgreen.svg)](#development--verification)
[![Status](https://img.shields.io/badge/status-F6%20scene%20geometry-22D3EE.svg)](#current-status)

</div>

---

**VibeLoom (织界)** is a deterministic creative foundation designed natively for Vibecoding, built for 2D / 3D creation. It weaves modeling, games, video, and AI Agent operations into **one executable creative graph**, sharing one set of transactions, snapshots, queries, validations, and replays.

> **Current release v0.6.0**: adds **minimal 2D/3D scene, geometry & material models** on top of the deterministic headless kernel — schema v5, 6 integer/fixed-point descriptor nodes (`Shape2D`/`Mesh`/`Transform`/`Material`/`UV`/`Extrude`), pure-function `Box→Mesh` and `Extrude` derivations, an independent read-only scene graph projection `SceneGraphDescription` with its own hash domain `VIBELOOM_SCENE_GRAPH_V1`, `SceneApi` and `vloom scene describe|mesh`, plus Web read-only preview shell loading of F6 scene graphs with SVG DOM BigInt wireframe rendering.
> The logical layer is entirely integer/fixed-point with no floating point (float conversion happens only in the render layer); the scene graph is a **deterministic integer descriptor and wireframe preview**, with no pixel rasterization, no real GPU 3D, no B-rep/NURBS/boolean/sculpting/UV unwrapping, no full glTF material library, and no writable Web canvas. This is a **verifiable creative-kernel and preview foundation**, not a complete game / modeling / video / image engine.

---

## Table of Contents

- [Highlights](#highlights)
- [Current Status](#current-status)
- [Architecture Overview](#architecture-overview)
- [Quick Start](#quick-start)
- [Experience Determinism](#experience-determinism)
- [CLI Cheat Sheet](#cli-cheat-sheet)
- [Asset Ledger & Reproducible Bundle](#asset-ledger--reproducible-bundle)
- [Read-Only Preview Shell](#read-only-preview-shell)
- [Scene Graph & Material Models](#scene-graph--material-models)
- [Determinism & Golden Values](#determinism--golden-values)
- [Quality & Security](#quality--security)
- [Roadmap](#roadmap)
- [Documentation Index](#documentation-index)
- [Project Structure](#project-structure)
- [Development & Verification](#development--verification)
- [Contributing](#contributing)
- [License](#license)

---

## Highlights

- **Determinism is a contract, not "best effort"**: `same state + same input ⇒ same logical hash` (SHA-256). No floating point in the logical layer (`i64` params, `i128` intermediates, overflow → `Err`); simulation never reads the wall clock; RNG (SplitMix64) rolls back exactly.
- **One domain-agnostic executable graph**: nodes carry types, parameters, explicit input dependencies, and outputs. There are **19 node types** today (5 arithmetic + 4 modeling/game + 3 video + 1 asset + 6 scene/geometry/material), sharing transactions, snapshots, queries, validation, and cross-domain invariants.
- **Agent-native contract surface**: Command (pure-data commands + schema + budget/rate limiting) / Query (read-only, zero mutable references) / Validation (pure-function invariants) / Snapshot-Replay / Read-only Observer / Asset & Bundle APIs. Unified `{ok, code, data, error}` response and **32 `vloom` leaf commands (21 top-level command groups)**.
- **Read-only render observer**: `vibeloom-observe` purely projects a World snapshot into a deterministic scene description JSON (with `source_hash` / `schema_version` / render items / camera & keyframes / `frame_summary`). The observer is all `&self`, writes zero state, and `world.bin` is byte-identical before and after rendering.
- **Minimal 2D/3D scene graph & material descriptors**: `vibeloom-scene` purely projects a `SceneGraphDescription` (14 top-level keys, independent domain `VIBELOOM_SCENE_GRAPH_V1` 23B) in integer/fixed-point arithmetic, with pure-function `Box→Mesh` (8 vertices / 12 faces) and `Extrude` derivations; `Material` PBR parameters and PNG texture `AssetRef` hook into the F5 asset store. Layout and `render_hints` never enter any hash; float conversion happens only in the render layer.
- **Content-addressed asset ledger & reproducible bundle**: `vibeloom-asset` stores blobs by SHA-256 (`<world>/.vibeloom/assets/<64hex>`), with deterministic manifest and single-file bundle in separate hash domains. `bundle verify` / `bundle replay` are fully read-only, ignore `--world`, write zero disk, and can rebuild in isolation to compare logical hashes.
- **Reversible and auditable**: `VLSNAP1` snapshots + atomic restore + same-hash replay; append-only event log + `chain_hash` tamper detection + causal `audit`.
- **Versioned evolution**: `schema_version` supports 1 / 2 / 3 / 4 / 5 (`init` defaults to 5); enum discriminants are append-only; old golden values are reproducible with `--schema-version 1|2|3|4`, and v1~4 world bytes and logical hashes have zero drift.
- **Determinism gates**: **179 tests and 6 `verify` scenarios**, runnable locally or in CI; quality gates and security re-verification passed for v0.1 ~ v0.6.

---

## Current Status

**v0.6.0 — F6 Minimal 2D/3D Scene, Geometry & Material Models**

| Release | Delivered | Summary |
|---|---|---|
| **v0.1.0** | Deterministic unified kernel | World / transactions / EDIT incremental + SIM tick / logical hash / snapshot-replay / event log & audit / four contract surfaces / budget / `vloom` |
| **v0.2.0** | Modeling × game minimal slice | `box` / `actor` / `move` / `goal`; integer AABB, motion/landing/blocking, reachability & cross-domain invariants; `verify p2-cross-domain` |
| **v0.3.0** | Timeline & video abstract evaluation | `camera` / `keyframe` / `compositor`; pure-function frame sampling, `frame_hash` / `seq_hash`, JSON sequence export, camera/keyframe invariants; `verify p3-timeline-video` |
| **v0.4.0** | Read-only render observer & live preview | `vibeloom-observe` + `ObserveApi::project_scene`, `vloom preview`, scene description JSON + deterministic SVG wireframe fallback, `web/` read-only preview shell (WebGPU → WebGL2 → SVG DOM fallback), `verify f4-readonly-preview` |
| **v0.5.0** | Asset ledger & reproducible creation bundle | schema v4 + `NodeType::Asset=12`, `vibeloom-asset`, content-addressed asset store & `AssetApi`/`BundleApi`, `vloom asset` (import/list/export/manifest) + `vloom bundle` (export/verify/replay), minimal glTF/OBJ/PNG validation, deterministic manifest/bundle, `verify f5-asset-bundle`, Web shell schema v4 compatibility |
| **v0.6.0** | Minimal 2D/3D scene, geometry & material models | schema v5 + 6 descriptor nodes `Shape2D`/`Mesh`/`Transform`/`Material`/`UV`/`Extrude` (disc 13..18), `vibeloom-scene`, pure-function `Box→Mesh` & `Extrude` derivations, `SceneApi`, `vloom scene describe|mesh`, independent `SceneGraphDescription` & `VIBELOOM_SCENE_GRAPH_V1` (23B), `verify f6-scene-geometry`, Web shell F6 scene graph & SVG DOM BigInt wireframe |

**Implemented**: headless kernel, CLI contract surface, snapshot/replay/audit, 6 verify gates, **11 Rust crates**, **Web read-only preview shell**, **90 design & acceptance documents**.

**Not implemented (do not mistake for existing capability)**:

- No real pixel frames / rasterization / shaders / lighting / particles (F4 preview is a deterministic wireframe projection; F6 is a deterministic integer descriptor scene graph with SVG DOM wireframe; WebGPU/WebGL2 hardware tiers are not tested in the container, the fallback tier is tested);
- No Web infinite canvas / blueprint editing / node CRUD / command submission (`web/` is a read-only preview shell; the writable canvas is F7; `desktop/` remains empty);
- Asset support is limited to minimal structural validation, metadata digest, and byte-exact restoration: no `.glb`, no image/pixel decoding, no mesh/B-rep/DCC decoding, no external URI references (self-contained only); F6 `Mesh`/`Material` are readable descriptors with pure integer derivations only — no full glTF material library / UV unwrapping / boolean / sculpting;
- No animation / audio / physics engine / image & video codecs (P3 "frames" remain **abstract descriptors** — hashable and exportable as JSON only).

> See [`docs/50-能力评估与测试任务结论.md`](docs/50-能力评估与测试任务结论.md) for the full capability assessment, and `docs/72-F5需求与验收.md` §1.2 for F5 scope boundaries, or `docs/81-F6需求与验收.md` §1.2 for F6 scope boundaries.

---

## Architecture Overview

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ L3 Shells        Web read-only preview shell (web/, 3-tier fallback) · CLI · Desktop (not built) │
│                  ↑ read-only scene description JSON (single shared contract, zero writes)      │
├──────────────────────────────────────────────────────────────────────────┤
│ L2 Agent Contract   Command │ Query │ Validation │ Snapshot-Replay │ Observer │ Scene │ Asset/Bundle │
├──────────────────────────────────────────────────────────────────────────┤
│ L1 Kernel        vibeloom-eval → vibeloom-world (state sovereignty)                  │
│                  vibeloom-geom · vibeloom-game · vibeloom-video · abi                │
│ Views / Assets   vibeloom-observe (scene / SVG) · vibeloom-scene (scene graph / derive)│
│                  vibeloom-asset (ledger / bundle)                                     │
└──────────────────────────────────────────────────────────────────────────┘
```

| Crate | Responsibility |
|---|---|
| `vibeloom-world` | **State sovereignty**: World / graph / dependencies / RNG / tick / pending commands / event log / canonical encoding / logical hash / snapshots |
| `vibeloom-eval` | Unified evaluator: EDIT incremental recompute, SIM fixed tick, RENDER reserved; Asset & 6 F6 descriptor branches |
| `vibeloom-geom` | Integer AABB geometry predicates (open/closed intervals, regions, step-up) |
| `vibeloom-game` | Actor stepping / rules / reachability rollout / cross-domain checks |
| `vibeloom-video` | Timeline interpolation, view frustum, pure-function frame evaluation, frame/seq hashes |
| `vibeloom-observe` | **Read-only observer**: World → scene description JSON, `scene_hash`, deterministic SVG wireframe (zero writes, no floating point) |
| `vibeloom-scene` | **Read-only scene graph & geometry derivation**: 6 descriptor parsers, pure-function `Box→Mesh` & `Extrude`, `SceneGraphDescription` & `scene_graph_hash`, scale guards (`float_view.rs` isolated from hash paths) |
| `vibeloom-asset` | **Asset ledger & bundle**: minimal glTF/OBJ/PNG validation, content-addressed blob store, deterministic manifest/bundle, base64 & hash domains (pure read-only functions) |
| `vibeloom-contract` | Contract surfaces + budget + frame/export APIs + `ObserveApi` / `SceneApi` / `AssetApi` / `BundleApi` (read-only) |
| `vibeloom-abi` | Narrow C ABI skeleton (reserved; C never owns state) |
| `vloom` | CLI binary: one command = one contract call (32 leaf commands / 21 top-level groups) |

---

## Quick Start

**Requirements**: Rust 1.75+ (edition 2021); Linux / macOS; no GUI dependencies. The Web read-only shell needs any GET/HEAD static file server (optional Node ≥ 18).

```bash
git clone https://github.com/dgcrxs/VibeLoom-Engine.git
cd VibeLoom-Engine

# Build (release)
cargo build --release --locked

# Full test suite (expect 179 passed / 0 failed)
cargo test --workspace --locked

# Version
./target/release/vloom --version    # vloom 0.6.0

# Optional: install into PATH
cargo install --path cli/vloom --locked
```

---

## Experience Determinism

```bash
export VLOOM=./target/release/vloom
export WORLD="$(mktemp -d)"

# 1) Initialize (v1 schema reproduces the classic golden value GH-01)
$VLOOM init --world "$WORLD" --schema-version 1
# → logical_hash = GH-01 = 0xefa0a4dc...03393d1

# 2) Submit pure-data commands (enqueued as PENDING, applied next tick)
$VLOOM node add --world "$WORLD" --type const --params value=5
$VLOOM step --world "$WORLD" --ticks 1
# → final_hash = GH-04 = 0xfc4f7d7b...21782

# 3) Read-only query / hash
$VLOOM hash --world "$WORLD"
$VLOOM query --world "$WORLD" --kind result --target n1

# 4) Snapshot → advance → atomic restore → advance again
$VLOOM snapshot save --world "$WORLD" --tag base       # → s1-base
$VLOOM step --world "$WORLD" --ticks 2
$VLOOM snapshot restore --world "$WORLD" --id s1-base
$VLOOM step --world "$WORLD" --ticks 2

# 5) CI determinism gate: save → step N → restore → step N, identical per-tick hashes
$VLOOM verify --world "$WORLD" --scenario save-step-restore
# → {"code":"REPLAY_MATCH","data":{"passed":true,...}}
```

The other five gate scenarios are self-contained in temporary directories (they do not touch the current world):

```bash
$VLOOM verify --scenario p2-cross-domain       # platform → actor → reachability → rollback height
$VLOOM verify --scenario p3-timeline-video     # pure frame sampling/export + invariants + zero pollution
$VLOOM verify --scenario f4-readonly-preview   # read-only scene projection + SVG parity + zero pollution
$VLOOM verify --scenario f5-asset-bundle       # 3 assets import → manifest → bundle → verify → replay
$VLOOM verify --scenario f6-scene-geometry     # 6 nodes → scene graph → Box→Mesh/Extrude → zero-write & negative cases
```

> `init` defaults to `schema_version = 5`; `--schema-version 1` / `2` / `3` / `4` reproduces the v0.1 / v0.2 / v0.3 / v0.5 golden values with zero byte/hash drift; `6` returns `ERR_SCHEMA_INVALID`.

---

## CLI Cheat Sheet

Global options: `--world <DIR>`, `--json` (default) / `--pretty`, `--seed <U64>`, `--budget <N>` (≤ 256).

| Group | Commands |
|---|---|
| Init / graph editing | `init` · `node add/list/remove/set-param` · `link` · `unlink` · `graph` |
| Evaluation / query / validation | `eval` · `step --ticks <N>` (1..5000, `ticks×2` cost) · `query` · `hash` · `validate` · `events` · `audit` |
| Snapshot / replay / gates | `snapshot save/list/restore` · `replay` · `verify` |
| Timeline / export | `frame --compositor <id> --at <t>` · `export --compositor <id> --out <file>` |
| Read-only preview (F4) | `preview [--compositor <id>] [--at <t_ms>] [--scene-out <file>] [--svg-out <file>]` |
| Asset ledger (F5) | `asset import --file <path> [--kind gltf\|obj\|png]` · `asset list` · `asset export --id <id> --out <file>` · `asset manifest --out <file>` |
| Reproducible bundle (F5) | `bundle export --out <file>` · `bundle verify --bundle <file>` · `bundle replay --bundle <file> [--expect <hash>]` |
| Scene graph & meshes (F6) | `scene describe [--out <file>]` · `scene mesh [--node <id>]` |

- Response: `{"ok": bool, "code": string, "data": object|null, "error": string|null}`
- Exit codes: `0` success / `1` general or eval error / `2` usage & schema / `3` budget / `4` validation failure / `5` restore failure / `6` determinism gate failure
- Node types (19): `const` `add` `sub` `mul` `neg`｜`box` `actor` `move` `goal`｜`camera` `keyframe` `compositor`｜`asset`｜`shape2d` `mesh` `transform` `material` `uv` `extrude`

---

## Asset Ledger & Reproducible Bundle

`vloom asset` and `vloom bundle` provide an end-to-end, reproducible minimal asset path: external files undergo minimal structural validation and are stored by SHA-256 content address at `<world>/.vibeloom/assets/<64hex>`, while an `Asset` descriptor node (7 integer parameters `av,h0..h3,kind,len`; large byte streams never enter the logical hash) is registered. Manifest and bundle are deterministic canonical JSON in separate hash domains.

```bash
export VLOOM=./target/release/vloom
export D=tests/data
export W="$(mktemp -d /tmp/vloom_f5-XXXX)"

# 1) Initialize a v4 world (default), import three minimal assets, and apply
$VLOOM --world "$W" init
for kind in gltf obj png; do
  $VLOOM --world "$W" asset import --file "$D/f5_sample.$kind"
done
$VLOOM --world "$W" step --ticks 1

# 2) Read-only ledger and byte-exact restoration (re-importing the same hash dedupes)
$VLOOM --world "$W" asset list
$VLOOM --world "$W" asset export --id <asset_node_id> --out /tmp/out.gltf

# 3) Deterministic manifest and single-file bundle (base64 blobs + VLSNAP1 snapshot + events)
$VLOOM --world "$W" asset manifest --out /tmp/f5.manifest.json
$VLOOM --world "$W" bundle export --out /tmp/f5.bundle.json

# 4) Read-only verification and isolated replay (fully ignores --world, zero writes)
$VLOOM bundle verify --bundle /tmp/f5.bundle.json
$VLOOM bundle replay --bundle /tmp/f5.bundle.json --expect <0x...64hex>
```

- **Format boundaries**: `.gltf` (UTF-8 JSON, asset.version 2.x, counts scenes/nodes/meshes/accessors/buffers, rejects non-`data:` external URIs; `.glb` unsupported); `.obj` (ASCII, counts v/vt/vn/f, no material/topology validation); `.png` (signature + chunk CRC32 + IHDR dimensions/color type, no decompression or pixel decoding, byte-exact export).
- **Four export gates**: `bundle export` requires loadable snapshot / intact event chain / empty `pending_commands` / all blobs present and consistent; any failure produces no file and never modifies the world.
- **Read-only & deterministic**: `asset list/export/manifest` and `bundle verify/replay` never write `world.bin` / `events.log`, consume no budget, append no events; two runs with the same inputs are byte-identical.
- **Path guard & atomic writes**: `--out` refuses paths inside `<world>/.vibeloom/`; temp file + `fsync` + `rename`, leaving no `.tmp` or orphan blobs on failure.
- Specs: [`docs/73-F5架构与资产账本设计.md`](docs/73-F5架构与资产账本设计.md), [`docs/74-F5数据结构与枚举.md`](docs/74-F5数据结构与枚举.md), [`docs/75-F5接口契约与CLI.md`](docs/75-F5接口契约与CLI.md), [`docs/80-F5发布说明-v0.5.0.md`](docs/80-F5发布说明-v0.5.0.md).

---

## Read-Only Preview Shell

`vloom preview` purely projects a World snapshot into a **scene description JSON** (fixed key order, integer scalars, no floating point, `source_hash` binding the projected state), and can optionally emit a deterministic SVG wireframe fallback. The Web shell loads the same description; the two are element-by-element identical, and schema v5 worlds are supported (Asset and F6 descriptor nodes are not projected as F4 render items).

```bash
# 1) Export the scene description + SVG wireframe from an existing world (never modifies the World)
$VLOOM preview --world "$WORLD" \
  --scene-out ./sample.scene.json --svg-out ./sample.svg

# 2) Serve the Web read-only preview shell (static GET/HEAD only, no write endpoints)
cd web && python3 -m http.server 8080
# Open http://localhost:8080/ and choose sample.scene.json or a same-origin URL
```

- **Zero state writes**: neither the observer nor the preview shell modifies `world.bin` / `events.log` or submits commands; view zoom/pan/selection highlight are shell-private and never enter the logical hash.
- **Three-tier deterministic fallback**: WebGPU probe → WebGL2 fallback → SVG DOM fallback (element-identical to the CLI SVG); never a blank screen.
- **Read-only constraints**: no canvas editing, no node CRUD, no undo/redo, no AI proposal confirmation (reserved for F7).
- **Same-origin & security**: same-origin GET only (`credentials: 'omit'`), no `innerHTML` / `eval`, SVG built with `createElementNS` + attribute allowlist.
- Specs: [`docs/65-F4数据结构与场景描述.md`](docs/65-F4数据结构与场景描述.md), [`docs/66-F4接口契约与CLI.md`](docs/66-F4接口契约与CLI.md), [`docs/63-F4预览壳UI与交互规范.md`](docs/63-F4预览壳UI与交互规范.md).

---

## Scene Graph & Material Models

`vloom scene` purely projects a **deterministic scene graph description** from a World snapshot (14 top-level keys, integer/fixed-point, no floating point, independent domain `VIBELOOM_SCENE_GRAPH_V1` 23B), and derives `Box→Mesh` and `Extrude` mesh descriptors as pure functions; `SceneApi` is all `&self` and writes zero state.

```bash
# 1) Reproduce the qa09 frozen geometry sample (real copyable commands, see docs/89 §6.2)
$VLOOM scene describe --world "$WORLD" --out /tmp/f6.scene_graph.json
# → code=SCENE_OK, scene_graph_hash = GH-F6-02
$VLOOM scene mesh --world "$WORLD"                 # all derivable mesh summaries
$VLOOM scene mesh --world "$WORLD" --node n3       # only the specified node

# 2) Load the F6 scene graph in the Web read-only shell (http://localhost:8080/?scene=f6)
cd web && python3 -m http.server 8080
```

- **6 descriptor nodes** (`min_schema_version=5`, all integer/fixed-point): `Shape2D` (rect/circle/polyline/line), `Mesh` (`src=0` referencing an F5 glTF/OBJ asset / `src=1` procedural box), `Transform` (translation mm, rotation millidegree, scale milli-scale), `Material` (rgba 0..255, metallic/roughness 0..1000, optional PNG texture `AssetRef`), `UV` (u/v scale/offset fixed-point, 1000=1.0), `Extrude` (`contour` port bound to `Shape2D`, integer mm extrusion).
- **Integer / float isolation**: logical state, `SceneGraphDescription`, and derivations are all integer/fixed-point; `units.fixed_scale=1000`; float conversion happens only in the render layer `float_view.rs` (never enters any hash); static gates forbid hash paths from referencing the float module.
- **Independent hash domain & F4 zero drift**: `SceneGraphDescription` coexists with F4 `scene_hash` / `VIBELOOM_SCENE_V1` / `GH-F4-00~02` with zero changes; seven mutually exclusive domains; Web recomputes only `scene_graph_hash`, parses i64 `h0..h3` exactly with BigInt, and falls back to SVG DOM wireframe with no write controls and XSS protection.
- Specs: [`docs/81-F6需求与验收.md`](docs/81-F6需求与验收.md), [`docs/82-F6架构与场景几何设计.md`](docs/82-F6架构与场景几何设计.md), [`docs/83-F6数据结构与枚举.md`](docs/83-F6数据结构与枚举.md), [`docs/84-F6接口契约与CLI.md`](docs/84-F6接口契约与CLI.md), [`docs/89-F6发布说明-v0.6.0.md`](docs/89-F6发布说明-v0.6.0.md).

---

## Determinism & Golden Values

```text
logical_hash   = SHA256(DOMAIN_SEP("VIBELOOM_LOGIC_V1", 17B) ‖ schema_version:LeU32 ‖ postcard(logical_state_projection))
scene_hash     = SHA256(DOMAIN_SEP("VIBELOOM_SCENE_V1", 17B) ‖ schema_version:LeU32 ‖ postcard(scene_projection))
manifest_hash  = SHA256(DOMAIN_SEP("VIBELOOM_ASSET_MANIFEST_V1", 26B) ‖ manifest_schema_version:LeU32 ‖ canonical_json(manifest without manifest_hash))
bundle_hash    = SHA256(DOMAIN_SEP("VIBELOOM_BUNDLE_V1", 18B) ‖ bundle_schema_version:LeU32 ‖ canonical_json(bundle without bundle_hash & render_settings))
scene_graph_hash = SHA256(DOMAIN_SEP("VIBELOOM_SCENE_GRAPH_V1", 23B) ‖ scene_graph_schema_version:LeU32 ‖ canonical_json(SceneGraphPreimage 12 fields))
```

- **Hashed (logical layer)**: node identity / type / params / explicit dependencies / edges / eval mode / `rng_state` / `tick` / pending commands; asset bytes live only in the asset store and **never enter** the logical hash / snapshots / event log;
- **Not hashed (layout layer)**: node coordinates, viewport pan/zoom, groups, comments, selection (shell-private; honored by the Web preview shell);
- **Encoding**: fixed-width little-endian scalars + postcard varint container lengths; no floating point in the logical layer; `units.fixed_scale = 1000` is a render-layer conversion constant only;
- **Separate domains**: `frame_hash` uses `VIBELOOM_FRAME_V1` (17B), `seq_hash` uses `VIBELOOM_SEQ_V1` (15B), `scene_hash` uses `VIBELOOM_SCENE_V1` (17B), `manifest_hash` uses `VIBELOOM_ASSET_MANIFEST_V1` (26B), `bundle_hash` uses `VIBELOOM_BUNDLE_V1` (18B), `scene_graph_hash` uses `VIBELOOM_SCENE_GRAPH_V1` (23B); none are interchangeable;
- **Snapshots**: `VLSNAP1` + atomic rename + checksum; restore is atomic and leaves the original state byte-identical on failure.

| Golden value | Scenario | Hash |
|---|---|---|
| GH-01 | Empty World (sv=1) | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| GH-02 | Empty World (sv=2) | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| GH-04 | Const n1=5 + tick=1 (sv=1) | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| GH-P3-00 | Empty World (sv=3) | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| GH-P3-04 | P3 sequence hash | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |
| GH-F4-00 | Scene projection hash (read-only) | `0xd8e09ca93540b3ea043e05d0a1947fad4464770df44a750767fd012180258bb3` |
| GH-F4-01 | Scene frame hash | `0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae` |
| GH-F4-02 | Static SVG wireframe SHA-256 | `0x6b7a72c8ddf324f9ddc982e16fe39b3bf9094ab63ca99ea5269fc017d7513771` |
| GH-F5-00 | Empty World (sv=4) logical hash | `0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad` |
| GH-F5-01 | Three-asset sample world logical hash | `0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a` |
| GH-F5-02 | Deterministic manifest_hash | `0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc` |
| GH-F5-03 | Deterministic bundle_hash | `0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e` |
| GH-F5-04 | Bundle isolated replay logical hash | `0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a` |
| GH-F6-00 | Empty World (sv=5) logical hash | `0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed` |
| GH-F6-01 | Geometry sample world logical hash (sv=5) | `0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c` |
| GH-F6-02 | Deterministic `scene_graph_hash` | `0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b` |
| GH-F6-03 | `Box→Mesh` derivation hash | `0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb` |
| GH-F6-04 | `Extrude` derivation hash | `0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f` |
| GH-F6-05 | Scene graph description JSON SHA-256 | `0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96` |

> Full GH tables (GH-01~06, GH-E1/E2, GH-P2-01~04, GH-P3-00~04, GH-F4-00~02, GH-F5-00~04, GH-F6-00~05) live in [`docs/28-接口Mock与黄金值.md`](docs/28-接口Mock与黄金值.md), [`docs/56-P3黄金值与验收.md`](docs/56-P3黄金值与验收.md), `tests/golden/gh_f4.json`, `tests/golden/gh_f5.json`, and `tests/golden/gh_f6.json`; the independent reference implementations `scripts/gen_gh_f4.py` / `gen_gh_f5.py` / `gen_gh_f6.py --check` compare all three sources character-for-character.

---

## Quality & Security

| Gate | Result | Evidence |
|---|---|---|
| Full test suite | ✅ **179 passed / 0 failed** | `cargo test --workspace --locked` |
| Determinism verification | ✅ 6 `verify` scenarios pass | `save-step-restore` · `p2-cross-domain` · `p3-timeline-video` · `f4-readonly-preview` · `f5-asset-bundle` · `f6-scene-geometry` |
| QA independent regression | ✅ **407 PASS / 0 FAIL** | `tests/qa/01~09` (incl. Web E2E) + Web `node --test` 27/27 |
| Quality gate | 🟢 PASS | [`docs/33`](docs/33-质量门禁结论.md) · [`docs/47`](docs/47-P2质量门禁结论.md) · [`docs/57`](docs/57-P3质量门禁结论.md) · [`docs/68`](docs/68-F4质量门禁结论.md) · [`docs/77`](docs/77-F5质量门禁结论.md) · [`docs/86`](docs/86-F6质量门禁结论.md) |
| Security re-verification | 🟢 PASS (0 blockers; F6 negative injection 116/0) | [`docs/35`](docs/35-上线安全门禁.md) · [`docs/48`](docs/48-P2安全复验.md) · [`docs/58`](docs/58-P3安全复验.md) · [`docs/70`](docs/70-F4上线安全门禁.md) · [`docs/79`](docs/79-F5上线安全门禁.md) · [`docs/88`](docs/88-F6上线安全门禁.md) |
| Release smoke | ✅ GATE_PASS | `bash scripts/release_smoke.sh ./target/release/vloom` |
| Static gates | ✅ GATE_PASS | `check_no_mut_world.sh` · `check_p2_determinism.sh` · `check_projection_whitelist.sh` |

---

## Roadmap

Versions are driven by the **number of core feature ideas**: `0.F.0` marks completing the F-th core feature idea; `0.F.P` is a small fix; **once F1~F12 are all initially complete → 1.0.0**. See [`docs/61-项目开发计划-v1.0.md`](docs/61-项目开发计划-v1.0.md) and [`docs/60-未来开发计划补充建议.md`](docs/60-未来开发计划补充建议.md).

| F# | Version | Core feature idea | Status |
|---|---|---|---|
| F1 | 0.1.0 | Deterministic unified kernel | ✅ |
| F2 | 0.2.0 | Modeling × game minimal cross-domain slice | ✅ |
| F3 | 0.3.0 | Timeline & video abstract evaluation | ✅ |
| F4 | 0.4.0 | Read-only render observer + live preview | ✅ |
| F5 | 0.5.0 | Asset ledger + reproducible creation bundle | ✅ |
| F6 | 0.6.0 | Minimal 2D/3D scene, geometry & material models | ✅ |
| F7 | 0.7.0 | **Web infinite canvas + blueprint dual-entry MVP** | ⏳ Next |
| F8 | 0.8.0 | Minimal image engine pipeline | Planned |
| F9 | 0.9.0 | Minimal video compositing/output pipeline | Planned |
| F10 | 0.10.0 | Desktop shell + embeddable SDK | Planned |
| F11 | 0.11.0 | Plugin contract & security sandbox | Planned |
| F12 | 0.12.0 | 2D/3D game runtime completion (1.0 pre-acceptance) | Planned |

> Explicitly out of 1.0: live streaming, multi-track NLE, B-rep/sculpting/UV, AAA physics, multi-user collaboration, cloud rendering, mobile/plugin market (deferred to 1.x / plugin ecosystem).

---

## Documentation Index

**90 documents** (`docs/00`~`docs/89`), organized by stage:

- **Overview & requirements**: [Delivery Report](docs/00-交付总报告.md) · [PRD](docs/03-PRD.md) · [MVP Scope](docs/04-MVP范围.md) · [Acceptance Criteria](docs/06-验收标准.md) · [Capability Assessment](docs/50-能力评估与测试任务结论.md)
- **Product design (canvas/blueprint design ready)**: [Information Architecture](docs/07-信息架构.md) · [User Flows](docs/08-用户流程.md) · [Wireframes & Interaction](docs/09-线框与交互说明.md) · [UI Style & Tokens](docs/10-UI风格与设计令牌.md) · [Component Inventory](docs/11-组件清单.md) · [Microcopy](docs/12-微文案.md)
- **Architecture & data**: [Tech Stack](docs/14-技术栈选型.md) · [Architecture Blueprint](docs/15-整体架构方案.md) · [State Entity Modeling](docs/21-内核状态实体建模.md) · [Interface Contract](docs/26-接口契约.md) · [Mocks & Golden Values](docs/28-接口Mock与黄金值.md)
- **P1 kernel / P2 modeling-game / P3 video**: [P2 Spec](docs/40-P2需求与验收.md) · [P3 Spec](docs/51-P3需求与验收.md) · [P3 Golden Values](docs/56-P3黄金值与验收.md) · [v0.3.0 Release Notes](docs/59-P3发布说明-v0.3.0.md)
- **F4 read-only preview**: [Spec & Acceptance](docs/62-F4需求与验收.md) · [Preview Shell UI & Interaction](docs/63-F4预览壳UI与交互规范.md) · [Architecture & Render Adapter](docs/64-F4架构与渲染适配.md) · [Data Structures & Scene Description](docs/65-F4数据结构与场景描述.md) · [Interface Contract & CLI](docs/66-F4接口契约与CLI.md) · [Tests & Risks](docs/67-F4测试与风险.md) · [Quality Gate](docs/68-F4质量门禁结论.md) · [Security Re-verification](docs/69-F4安全复验.md) · [Release Security Gate](docs/70-F4上线安全门禁.md) · [v0.4.0 Release Notes](docs/71-F4发布说明-v0.4.0.md)
- **F5 asset ledger & reproducible bundle**: [Spec & Acceptance](docs/72-F5需求与验收.md) · [Architecture & Asset Ledger Design](docs/73-F5架构与资产账本设计.md) · [Data Structures & Enums](docs/74-F5数据结构与枚举.md) · [Interface Contract & CLI](docs/75-F5接口契约与CLI.md) · [Tests & Risks](docs/76-F5测试与风险.md) · [Quality Gate](docs/77-F5质量门禁结论.md) · [Security Re-verification](docs/78-F5安全复验.md) · [Release Security Gate](docs/79-F5上线安全门禁.md) · [v0.5.0 Release Notes](docs/80-F5发布说明-v0.5.0.md)
- **Quality & security (historical baselines)**: [v0.1 Quality Gate](docs/33-质量门禁结论.md) · [v0.2 Quality Gate](docs/47-P2质量门禁结论.md) · [v0.3 Quality Gate](docs/57-P3质量门禁结论.md) · [v0.3 Security Re-verification](docs/58-P3安全复验.md)
- **Release & operations**: [Kernel Startup & Verification](docs/30-内核启动与验证.md) · [Build & Distribution](docs/37-构建与分发.md) · [Rollback Plan](docs/38-回滚预案.md) · [Monitoring & Ops Runbook](docs/39-监控与运维手册.md)
- **F6 scene graph & material models**: [Spec & Acceptance](docs/81-F6需求与验收.md) · [Architecture & Scene Geometry Design](docs/82-F6架构与场景几何设计.md) · [Data Structures & Enums](docs/83-F6数据结构与枚举.md) · [Interface Contract & CLI](docs/84-F6接口契约与CLI.md) · [Tests & Risks](docs/85-F6测试与风险.md) · [Quality Gate](docs/86-F6质量门禁结论.md) · [Security Re-verification](docs/87-F6安全复验.md) · [Release Security Gate](docs/88-F6上线安全门禁.md) · [v0.6.0 Release Notes](docs/89-F6发布说明-v0.6.0.md)
- **Development plan**: [Future Development Plan Supplement](docs/60-未来开发计划补充建议.md) · [Project Development Plan v1.0](docs/61-项目开发计划-v1.0.md)

---

## Project Structure

```text
VibeLoom-Engine/
├── engine/
│   ├── vibeloom-world/      # State sovereignty: graph / hash / snapshot / events / RNG
│   ├── vibeloom-eval/       # Unified evaluator: EDIT / SIM / RENDER (reserved)
│   ├── vibeloom-geom/       # Integer AABB geometry predicates
│   ├── vibeloom-game/       # Actor stepping / rules / reachability / cross-domain checks
│   ├── vibeloom-video/      # Timeline / view frustum / frame evaluation & hashes
│   ├── vibeloom-observe/    # Read-only observer: scene description / scene_hash / SVG wireframe
│   ├── vibeloom-scene/      # Read-only scene graph & geometry: 6 descriptors / Box→Mesh / Extrude / scene_graph_hash
│   ├── vibeloom-asset/      # Asset ledger & bundle: validation / blob store / manifest / bundle
│   ├── vibeloom-contract/   # Agent contract surfaces + budget + frame/export/observe/scene/asset APIs
│   └── vibeloom-abi/        # Narrow C ABI skeleton (reserved)
├── cli/vloom/               # vloom CLI (32 leaf commands / 21 top-level groups)
├── web/                     # F4/F6 read-only preview shell (native ES Modules, zero build; world schema v1~5)
├── desktop/                 # Placeholder for future shell (F10)
├── docs/                    # 90 documents (00~89)
├── scripts/                 # release_smoke.sh / backup_world.sh / golden generators & static gates
├── tests/qa/                # QA independent regression scripts (01~09)
├── .github/workflows/       # CI config (Actions currently disabled in repository settings)
├── Cargo.toml / Cargo.lock
└── LICENSE                  # Apache-2.0
```

---

## Development & Verification

```bash
cd VibeLoom-Engine

# Build (zero warnings) and full test suite
cargo build --release --locked
cargo test --workspace --locked          # 179 passed / 0 failed

# Release smoke / determinism gate
bash scripts/release_smoke.sh ./target/release/vloom

# QA regression scripts (independent)
bash tests/qa/01_core_determinism.sh
bash tests/qa/04_p2_crossdomain.sh
bash tests/qa/05_p3_timeline_video.sh
bash tests/qa/06_f4_readonly_preview.sh
bash tests/qa/08_f5_asset_bundle.sh
bash tests/qa/09_f6_scene_geometry.sh

# Independent golden-value reference check
python3 scripts/gen_gh_f5.py --check tests/data/f5_sample.manifest.json tests/data/f5_sample.bundle.json
python3 scripts/gen_gh_f6.py --check tests/data/f6_sample.scene_graph.json

# Web read-only shell self-test (Node ≥ 18)
node --test web/tests/sampler.test.mjs web/tests/scene_graph.test.mjs
```

**Before you commit**: no wall clock / floating point / unordered collections in deterministic logic; append enum discriminants only and bump `schema_version` for new capabilities; old golden values must keep passing; every capability must be drivable through the contract surface (command / query / validation / snapshot / observer / asset); preview and UI layers never write state.

---

## Contributing

- Open an issue first to describe motivation and scope; discuss before coding changes to core semantics or protocols.
- Follow the contracts and determinism rules in `docs/` (`schema_version`, append-only enums, projection whitelist, budget / read-only constraints).
- A PR must include: tests / golden value update notes, old-golden regression, and corresponding doc updates; if you add a core capability, update the plan status in `docs/61`.

---

## License

Licensed under the **Apache License 2.0**. See [LICENSE](LICENSE).
