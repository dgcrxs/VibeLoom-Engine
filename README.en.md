<div align="center">

**English** ｜ [简体中文](README.md)

# VibeLoom · 织界

**A deterministic creative foundation designed natively for Vibecoding · Built for 2D / 3D creation**

*VibeLoom — a deterministic creative world loom for vibecoding*

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.75%2B%20%7C%20edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.3.0-22D3EE.svg)](https://github.com/dgcrxs/VibeLoom-Engine/releases/tag/v0.3.0)
[![Docs](https://img.shields.io/badge/docs-60%20%E4%BB%BD-818CF8.svg)](docs/00-交付总报告.md)
[![CI](https://github.com/dgcrxs/VibeLoom-Engine/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/dgcrxs/VibeLoom-Engine/actions/workflows/ci.yml)

</div>

---

## Table of Contents

- [What is VibeLoom](#what-is-vibeloom)
- [Designed for AI Creation](#designed-for-ai-creation)
- [Current Status: v0.3.0-P3 (Timeline & Video Evaluation)](#current-status-v030-p3-timeline--video-evaluation)
- [Current Status: v0.2.0-P2 (Modeling + Game Minimal Cross-domain Slice)](#current-status-v020-p2-modeling--game-minimal-cross-domain-slice)
- [Current Status: v0.1.0 Kernel MVP](#current-status-v010-kernel-mvp)
- [Architecture Overview](#architecture-overview)
- [Quick Start](#quick-start)
- [Experience Determinism in 60 Seconds](#experience-determinism-in-60-seconds)
- [CLI Cheat Sheet](#cli-cheat-sheet)
- [Determinism & Golden Values](#determinism--golden-values)
- [Quality & Security Gates](#quality--security-gates)
- [Project Structure](#project-structure)
- [Documentation Index](#documentation-index)
- [Roadmap](#roadmap)
- [License](#license)

---

## What is VibeLoom

**VibeLoom (织界)** is a deterministic creative foundation designed natively for Vibecoding, built for 2D / 3D creation.

*Loom* means a weaving machine — it weaves modeling, games, video, and Agent operations into **one single executable creative graph**. Warp and weft correspond to transactions, causality, snapshots, and rollback. The *Vibe* prefix marks it as built for Vibecoding.

> Modeling, games, and video are no longer three separate subsystems — they are **different evaluation modes over the same executable creative graph**, sharing one set of transactions, snapshots, queries, validations, and cross-domain invariants.

**Three-layer architecture**:

| Layer | Responsibility | Status in v0.3.0 |
|---|---|---|
| **Kernel Foundation (L1)** | State sovereignty, transactions, unified evaluator, snapshot replay, logical hash, narrow ABI | ✅ Implemented (Rust) |
| **Agent Contract Surface (L2)** | Command / Query / Validation / Snapshot-Replay narrow contracts + command budget + causal audit | ✅ Minimal implementation |
| **Three Shells (L3)** | Web infinite canvas / blueprints, CLI (`vloom`), Desktop | 🔄 CLI shipped; Web canvas & Desktop are designed, not yet implemented |

---

## Designed for AI Creation

- **Determinism is a contract, not "best effort"**: same state + same input ⇒ **same logical hash** (SHA-256); simulation never reads wall-clock time; RNG is exactly rollback-able.
- **Rust owns state sovereignty**: all state lives in `World`. Rust's ownership, type system, and mandatory `Result` handling form a compile-time gate that catches bad AI-generated code before runtime; C only runs behind a narrow ABI for drivers and performance kernels (no state ownership, reserved).
- **Agent-native, domain-agnostic graph**: nodes carry type, params, explicit input dependencies, and outputs. Modeling / game / video / 2D / 3D nodes are simply built-in node types on this one graph.
- **Four-module Agent contract surface**: Command (pure-data commands + schema validation + budget/rate limiting), Query (read-only, zero mutable references), Validation (pure-function invariants), Snapshot/Replay (atomic restore + replay to the same hash).
- **Immutable evidence chain**: append-only event log + `chain_hash` tamper detection + `audit` causal queries — answer "why is the world in this state?".
- **Reversible creation**: roll back to any transaction node; snapshots capture the complete state (graph / RNG / tick / pending command queue).
- **Logical layer / Layout layer separation**: node coordinates and viewport zoom never enter the logical hash (layout is shell-private). Panning and zooming never change the hash.

---

## Current Status: v0.3.0-P3 (Timeline & Video Evaluation)

> P3 slice is in on top of v0.2.0; every v0.1.0 / v0.2.0 rule (`DOMAIN_SEP` / projection / snapshot container / encoding / golden values `GH-01~06`, `GH-P2-01~04`) is unchanged.
> See [docs/59-P3发布说明-v0.3.0](docs/59-P3发布说明-v0.3.0.md) for the full release notes and measurements.

### P3 additions (v0.3.0)

- New domain crate `vibeloom-video` (**8th workspace member**): timeline binding / keyframe interpolation / camera pose / view frustum / frame evaluation / sequence export / read-only rules (zero `std::fs`, zero `unsafe`, zero floats, zero wall clock)
- Three new node types (append-only discriminants): `Camera`(9) / `Keyframe`(10) / `Compositor`(11); **no new error codes**
- `schema_version` support set `{1, 2, 3}`: `init` now defaults to **3** (empty-World hash = `GH-P3-00`); `--schema-version 1|2` reproduces v0.1/v0.2 values; P3 nodes in an sv=1/2 world → `ERR_SCHEMA_VERSION_UNSUPPORTED`
- Read-only `FrameApi` (`frame_at` / `export_sequence`, both `&self`) + two read-only commands: `frame --compositor <id> --at <t_ms>`, `export --compositor <id> --out <file>` (atomic write + read-back check + path guard)
- **Separate hash domains**: `frame_hash` (`VIBELOOM_FRAME_V1`, 17B) and `seq_hash` (`VIBELOOM_SEQ_V1`, 15B) are distinct from the world logical hash — never compare across domains
- `validate` rule set 3 / 7 / **11** (`RULES_V01` ∪ `RULES_P2` ∪ `RULES_P3`): adds `camera_clear`(SQ-05) / `camera_track_clear`(SQ-06) / `keyframe_monotonic`(SQ-07) / `view_target_framed`(SQ-08)
- New gates: `vloom verify --scenario p3-timeline-video` (self-contained 16 steps, isolated temp dir), `GH-P3-00~04` locked from both ends (`scripts/gen_gh_p3.py` ↔ Rust tests), `tests/qa/05_p3_timeline_video.sh` (PASS=63)
- Read-only guarantee: `frame` / `export` / `validate` leave zero footprint (`world.bin`, `events.log`, `hash`, `tick`, `rng`, `pending`, graph structure all unchanged)
- Tests: `cargo test --workspace --locked` → **140 passed** (v0.2 baseline 99 + 41 new)
- **Not in this release**: real pixel rendering or video encoding (only structured frame projections; `RenderFrame` stays a placeholder, `EvalMode::Render` is not enabled)

---

## Current Status: v0.2.0-P2 (Modeling + Game Minimal Cross-domain Slice)

> P2 slice is in on top of v0.1.0; every v0.1.0 rule (`DOMAIN_SEP` / projection / snapshot container / encoding / golden values GH-01~06) is unchanged.
> See [docs/46-P2黄金值与验收](docs/46-P2黄金值与验收.md) for the full backfill and measurements.

### P2 additions (v0.2.0)

- Two new domain crates: `vibeloom-geom` (integer AABB predicates; zero deps, zero floats) and `vibeloom-game` (stepping rule / rollout / 4 invariants)
- Four new node types (append-only discriminants): `box`(5) / `actor`(6) / `move`(7) / `goal`(8); new error code `ERR_SCHEMA_VERSION_UNSUPPORTED`(17)
- `schema_version` support set `{1, 2}`: `init` now defaults to **2** (`--schema-version 1` reproduces v0.1 / GH-01); cross-version load & restore rejected
- Tick is unified into the single `vibeloom_eval::tick_once` (pending → rule stepping in `NodeId` order → tick++ → incremental eval → hash) with all-or-nothing rollback
- Read-only semantic queries: `query --kind actor_state --target <actor>`, `query --kind reach --target <actor>:<goal>` (`&self`, zero side effects)
- `validate` rule set 3 → **7** (`reach_goal` / `actor_supported` / `no_penetration` / `goal_grounded`, appended only when the world holds P2 nodes); FAIL → `ok=false`, exit code **4**, `detail` vocabulary
- New gates: `vloom verify --scenario p2-cross-domain`, `GH-P2-01~04` double-ended lock (`scripts/gen_gh_p2.py` vs Rust measurements), static gate `scripts/check_p2_determinism.sh`
- Tests: `cargo test --workspace --locked` → **99 passed** (45 from v0.1 + 54 new)

---

## Current Status: v0.1.0 Kernel MVP

> **This release = CLI / headless kernel**: anything that can prove hash consistency under headless mode with pure parametric nodes is in; anything needing visuals, domain semantics, or a GUI is out.

### Implemented

- Rust workspace (5 member crates; 7 since v0.2.0; **8** since v0.3.0): `vibeloom-world` / `vibeloom-eval` / `vibeloom-contract` / `vibeloom-abi` (skeleton) / `vloom` CLI
- Executable creative graph World: nodes (`Const` / `Add` / `Sub` / `Mul` / `Neg`), ports, explicit dependency edges, deterministic topological ordering (Kahn + deterministic queue)
- Unified evaluator: **EDIT** incremental recompute (dependency subgraph + `affected_nodes`), **SIM** fixed-tick (rollback-able RNG, per-tick hash, no wall clock), **RENDER** reserved trait
- Logical hash (SHA-256 + domain separation), postcard fixed-width canonical encoding, deterministic serialization
- Snapshot `VLSNAP1` (temp file + fsync + atomic rename), atomic restore, replay to the same hash
- Append-only event log (line-oriented canonical JSON + `chain_hash`), causal audit via `audit`
- Command state machine `PENDING → APPLIED / REJECTED / BUDGET_QUEUED`, idempotent `cmd_id`, command budget (`256` commands / `10000` cost per tick)
- `vloom` CLI with 20 commands, unified response `{ok, code, data, error}`, 16 error codes
- Determinism CI gate `vloom verify --scenario save-step-restore`, release smoke script

### Not Included Yet (Roadmap)

- Web infinite canvas / blueprint editor, Desktop shell (**complete UX design ready**, see docs `07`–`13`)
- 2D / 3D modeling, game, and video domain node libraries (`vibeloom-geom` / `vibeloom-game` / `vibeloom-video`)
- Real-time render backend (read-only observer), WASM sandbox, native plugin C ABI implementation
- Network service / multi-user / auth / database (this release is a local headless CLI)

---

## Architecture Overview

```text
┌────────────────────────────────────────────────────────────────┐
│  L3 Shells       Web canvas / blueprints  ·  CLI (vloom)  ·  Desktop │
├────────────────────────────────────────────────────────────────┤
│  L2 Agent Contract   Command │ Query │ Validation │ Snapshot/Replay   │
│                      + budget/rate limit + causal audit              │
├────────────────────────────────────────────────────────────────┤
│  L1 Kernel       vibeloom-eval  →  vibeloom-world (state sovereign)   │
│                      vibeloom-abi (narrow C ABI, reserved)            │
└────────────────────────────────────────────────────────────────┘
```

| Crate | Responsibility |
|---|---|
| `vibeloom-world` | **State sovereignty**: World / graph / dependencies / RNG (SplitMix64) / tick / pending commands / event log / canonical encoding / logical hash / snapshots |
| `vibeloom-eval` | Unified evaluator: EDIT incremental recompute, SIM fixed tick, RENDER reserved (read-only observer) |
| `vibeloom-contract` | Four Agent contract surfaces + command budget + idempotency + read-only query / validate / snapshot-replay |
| `vibeloom-abi` | Versioned C header + ABI version check (skeleton only; C never owns state) |
| `vloom` | CLI binary: one command = one contract call |

---

## Quick Start

**Requirements**: Rust 1.75+ (edition 2021); headless Linux / macOS; no GUI dependencies.

```bash
git clone https://github.com/dgcrxs/VibeLoom-Engine.git
cd VibeLoom-Engine

# Build (release)
cargo build --release

# Full test suite (expect 140 passed, 0 failed)
cargo test --workspace --locked

# Version
./target/release/vloom --version    # vloom 0.3.0

# Optional: install into PATH
cargo install --path cli/vloom --locked
```

---

## Experience Determinism in 60 Seconds

```bash
export VLOOM=./target/release/vloom
export WORLD="$(mktemp -d)"

# 1) Initialize an empty World — use v0.1 semantics (sv=1) to reproduce GH-01
#    Note: since v0.3.0 `init` defaults to schema_version=3 (empty-World hash = GH-P3-00);
#          `--schema-version 2` reproduces GH-02 = 0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984
$VLOOM --world "$WORLD" init --schema-version 1
# → 0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1

# 2) Submit pure-data commands (enqueued as PENDING, applied next tick)
$VLOOM --world "$WORLD" node add --type const --params value=5
$VLOOM --world "$WORLD" step --ticks 1
# → final_hash = GH-04 = 0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782

# 3) Read-only query / logical hash
$VLOOM --world "$WORLD" hash
$VLOOM --world "$WORLD" query --kind result --target n1

# 4) Snapshot → advance → atomic restore → advance again → identical hash
$VLOOM --world "$WORLD" snapshot save --tag base     # → s1-base
$VLOOM --world "$WORLD" step --ticks 2
$VLOOM --world "$WORLD" snapshot restore --id s1-base
$VLOOM --world "$WORLD" step --ticks 2

# 5) CI determinism gate: save → step N → restore → step N, per-tick hashes identical
$VLOOM --world "$WORLD" verify --scenario save-step-restore
# → {"code":"REPLAY_MATCH","data":{"passed":true,...}}
```

Release smoke / CI gate in one command:

```bash
bash scripts/release_smoke.sh ./target/release/vloom
# → GATE_PASS (GH-01/GH-02/GH-04 + GH-P2-01..04 + GH-P3-00..04 matched, validate OK, verify all scenarios passed, zero side-effect)
```

---

## CLI Cheat Sheet

Global options: `--world <DIR>` (workspace directory), `--json` (default) / `--pretty`, `--seed <U64>`, `--budget <N>` (≤ 256).

| Command | Purpose |
|---|---|
| `init` | Initialize an empty World |
| `node add --type <T> --params k=v` | Add node (`const` / `add` / `sub` / `mul` / `neg`), enqueued |
| `node list [--type <T>]` | List nodes (read-only) |
| `node remove --id <ID>` | Remove node, enqueued |
| `node set-param --id <ID> --param k=v` | Update params, enqueued; returns `affected_nodes` |
| `link --from <N> --to <N> --input <PORT>` | Add explicit dependency edge, enqueued; cycles rejected |
| `unlink` | Remove dependency edge, enqueued |
| `graph` | Inspect graph structure (read-only) |
| `eval` | EDIT incremental evaluation |
| `step --ticks <N>` | SIM advance N ticks (`N∈[1,5000]`, `ticks×2` counted into budget cost) |
| `query --kind <KIND> --target <NODE>` | Read-only node state / result query; `KIND` includes `result` / `actor_state` (`--target <actor>`) / `reach` (`--target <actor>:<goal>`) |
| `hash` | Print current logical hash (read-only) |
| `validate [--rule acyclic]` | Pure-function invariant validation (read-only); rule set 3 / 7 / **11** (3 for a plain v0.1 world; +4 when the world holds P2 nodes → 7; +4 when it holds P3 nodes (`camera_clear` / `camera_track_clear` / `keyframe_monotonic` / `view_target_framed`) → up to 11); FAIL → exit code **4** |
| `events --since <SEQ> --limit <N>` | View causal event log (read-only) |
| `audit --node <NODE>` / `--hash <H>` | Causal audit (read-only) |
| `snapshot save --tag <T>` / `list` / `restore --id <ID>` | Snapshot save / list / atomic restore |
| `replay --commands <FILE> --to-hash <H>` | Replay command sequence (read-only copy) |
| `frame --compositor <id> --at <t_ms>` | P3: read-only frame sampling (`t ≥ 0`); returns frame projection e.g. `eye/target/axis/visible` + separate-domain `frame_hash` |
| `export --compositor <id> --out <file>` | P3: read-only sequence export (atomic write + read-back check + path guard); returns `seq_hash` |
| `verify --scenario save-step-restore` / `p2-cross-domain` / `p3-timeline-video` | CI determinism gate (self-contained temp dir, never touches `--world`) |

**Response body**: `{"ok": bool, "code": string, "data": object|null, "error": string|null}`. Exit codes: `0` success / `1` `EVAL_ERROR` (incl. overflow, whole-tick atomic rollback) / `2` usage & schema (incl. `ERR_SCHEMA_VERSION_UNSUPPORTED`) / `3` budget / `4` `validate` FAIL / `5` restore failure / `6` determinism gate failure, etc.

---

## Determinism & Golden Values

```text
logical_hash = SHA256(
    DOMAIN_SEP("VIBELOOM_LOGIC_V1", 17B)
  ‖ schema_version : LeU32(4B)
  ‖ postcard(logical_state_projection)
)
```

- **Hashed (logical layer)**: node identity / type / params / explicit dependencies / edges / eval mode / `rng_state` / `tick` / pending command queue
- **Not hashed (layout layer)**: node coordinates, viewport pan/zoom, groups, comments, selection (shell-private)
- **Encoding**: fixed-width little-endian scalars + postcard varint container lengths; **no floating point** in the logical layer (params `i64`, intermediates `i128`, overflow → `Err`); RNG = SplitMix64 (single `u64` state, captured in snapshots for exact rollback)

**Golden values** (`schema_version = 1` unless noted in-row; independent CI cross-check baseline):

| ID | Scenario | logical_hash |
|---|---|---|
| GH-01 | Empty World | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| GH-02 | Empty World, `schema_version = 2` | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| GH-03 | Single `Const n1 = 5` | `0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2` |
| GH-04 | GH-03 with `tick = 1` | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| GH-05 | GH-03 with `rng_state = 7` | `0x2332d5af08a00d1525c280bbab1f60974e346a6d9615d22f3d8ce9ca982513bf` |
| GH-06 | GH-03 with `eval_mode = SIM` | `0x7a98ffab3aeb4f00e0b68c832d1bd738ad682633378ffed879bd850a81c1576b` |

**P2 golden values** (`schema_version = 2`; `GH-P2-01~04` locked from both ends: `scripts/gen_gh_p2.py` ↔ `golden_p2.rs`; see [docs/46](docs/46-P2黄金值与验收.md)):

| ID | Scenario | logical_hash |
|---|---|---|
| GH-P2-01 | 2 Box + Actor + MoveRule + Goal (no edges), tick 1 | `0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06` |
| GH-P2-02 | Same, `n3` at (1000,500,400), edge `n3.out → n4.actor`, tick 2 | `0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56` |
| GH-P2-03 | Same, `n3` (1500,500,400), tick 3 | `0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c` |
| GH-P2-04 | Same, `n2.z=300`, `n3` (2000,500,700), tick 4 | `0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5` |

**P3 frame / sequence hashes** (`schema_version = 3`; **separate hash domains**, not comparable with the world logical hash):

```text
frame_hash = SHA256( DOMAIN_SEP("VIBELOOM_FRAME_V1", 17B) ‖ postcard(frame_projection) )
seq_hash   = SHA256( DOMAIN_SEP("VIBELOOM_SEQ_V1",   15B) ‖ postcard(sequence_projection) )
```

| ID | Scenario | Value |
|---|---|---|
| GH-P3-00 | Empty World, `sv=3`, `rng=0`, `tick=0` (`init` default) | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| GH-P3-01 | `frame(n7, at=0)` `frame_hash` | `0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c` |
| GH-P3-02 | `at=100` | `0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae` |
| GH-P3-03 | `at=200` | `0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5` |
| GH-P3-04 | `export(n7)` `seq_hash` (3 frames) | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |

> `GH-P3-00~04` are locked from both ends (`scripts/gen_gh_p3.py` ↔ Rust tests); see [docs/56](docs/56-P3黄金值与验收.md). The `CmdId` ordering difference for incremental CLI `link` submissions is registered as deviation D-04 (only the self-contained `verify` anchors absolute golden values).

---

## Quality & Security Gates

| Gate | Result | Evidence |
|---|---|---|
| Full test suite | ✅ 140 passed / 0 failed (v0.1 45 + P2 54 + P3 41) | `cargo test --workspace --locked` |
| Determinism acceptance DH-01~07 | ✅ All satisfied | [docs/32](docs/32-测试用例与执行结果.md), [docs/33](docs/33-质量门禁结论.md) |
| Quality gate | 🟢 PASS | [docs/33-质量门禁结论.md](docs/33-质量门禁结论.md) |
| Release security gate | 🟢 PASS | [docs/35-上线安全门禁.md](docs/35-上线安全门禁.md) |
| Release smoke | ✅ GATE_PASS | `bash scripts/release_smoke.sh` |
| P2 quality gate (docs/47) | 🟢 PASS (0 blockers) | [docs/47-P2质量门禁结论.md](docs/47-P2质量门禁结论.md) |
| P2 security re-verification (docs/48) | 🟢 PASS (0 blockers) | [docs/48-P2安全复验.md](docs/48-P2安全复验.md) |
| P2 determinism gate | ✅ `verify --scenario p2-cross-domain` passed | `GH-P2-01~04` double-ended match; `bash tests/qa/04_p2_crossdomain.sh` → PASS=45 |
| P3 quality gate (docs/57) | 🟢 PASS (0 blockers, 3 non-blocking) | [docs/57-P3质量门禁结论.md](docs/57-P3质量门禁结论.md) |
| P3 security re-verification (docs/58) | 🟢 PASS (0 blockers, 3 observations) | [docs/58-P3安全复验.md](docs/58-P3安全复验.md) |
| P3 determinism gate | ✅ `verify --scenario p3-timeline-video` → `passed=true`, `rules=11`, `seq_hash=GH-P3-04` | `GH-P3-00~04` double-ended match; `bash tests/qa/05_p3_timeline_video.sh` → PASS=63 |

> Defects found and closed under strict mode: multi-edge DAG misclassified as a cycle (BUG-QA-001), `--budget` bypassing the 256 cap (SEC-01), `step` not charging tick cost (SEC-02), `chain_hash` missing fields (SEC-03), snapshot id path traversal (SEC-04) — all fixed with regression coverage.

---

## Project Structure

```text
VibeLoom-Engine/
├── engine/
│   ├── vibeloom-geom/       # P2: integer AABB predicates (zero deps, zero floats)
│   ├── vibeloom-game/       # P2: rule stepping / rollout / 4 invariants
│   ├── vibeloom-video/      # P3: timeline / keyframe interpolation / frustum / frame eval / sequence export / SQ-05~08 (read-only, no file IO)
│   ├── vibeloom-world/      # State sovereignty: graph / hash / snapshot / events / RNG
│   ├── vibeloom-eval/       # Unified evaluator: EDIT / SIM / RENDER (reserved)
│   ├── vibeloom-contract/   # Four Agent contract surfaces + budget + semantic queries + FrameApi (frame/export)
│   └── vibeloom-abi/        # Narrow C ABI skeleton (reserved)
├── cli/vloom/               # vloom CLI (22 commands)
├── docs/                    # 60 delivery documents (00~59)
├── scripts/                 # release_smoke.sh / backup_world.sh / check_p2_determinism.sh / check_no_mut_world.sh / check_projection_whitelist.sh / gen_gh_p2.py / gen_gh_p3.py
├── tests/qa/                # QA independent regression scripts & probes
├── web/ · desktop/          # Future shells (design ready in docs/07~13)
├── .github/workflows/ci.yml # CI gate (cargo test + build + smoke)
├── Cargo.toml / Cargo.lock
└── LICENSE                  # Apache-2.0
```

---

## Documentation Index

- **Overview**: [Delivery Report](docs/00-交付总报告.md) · [Project Context](docs/01-项目上下文.md) · [Requirements Spec](docs/02-需求规格.md) · [PRD](docs/03-PRD.md) · [MVP Scope](docs/04-MVP范围.md) · [Acceptance Criteria](docs/06-验收标准.md)
- **Product Design (canvas / blueprint design ready)**: [Information Architecture](docs/07-信息架构.md) · [User Flows](docs/08-用户流程.md) · [Wireframes & Interaction](docs/09-线框与交互说明.md) · [UI Style & Tokens](docs/10-UI风格与设计令牌.md) · [Component Inventory](docs/11-组件清单.md) · [Microcopy](docs/12-微文案.md) · [Design Review](docs/13-设计评审.md)
- **Architecture & Data**: [Tech Stack](docs/14-技术栈选型.md) · [Architecture Blueprint](docs/15-整体架构方案.md) · [Repo Structure](docs/16-目录结构.md) · [State Entity Modeling](docs/21-内核状态实体建模.md) · [Core Data Structures](docs/22-核心数据结构定义.md) · [Enums & State Machines](docs/23-状态枚举与状态机.md)
- **API Contracts**: [Interface Contract](docs/26-接口契约.md) · [Contract JSON Schema](docs/27-契约JSON-Schema.md) · [Mocks & Golden Values](docs/28-接口Mock与黄金值.md)
- **Implementation & Quality**: [Kernel Startup & Verification](docs/30-内核启动与验证.md) · [Test Plan](docs/31-测试计划.md) · [Test Cases & Results](docs/32-测试用例与执行结果.md) · [Quality Gate](docs/33-质量门禁结论.md) · [Security Audit](docs/34-安全审计报告.md) · [Release Security Gate](docs/35-上线安全门禁.md)
- **Release & Operations**: [Release Notes v0.3.0](docs/59-P3发布说明-v0.3.0.md) · [Release Notes v0.2.0](docs/49-P2发布说明-v0.2.0.md) · [Release Notes v0.1.0](docs/36-发布说明-v0.1.0.md) · [Build & Distribution](docs/37-构建与分发.md) · [Rollback Plan](docs/38-回滚预案.md) · [Monitoring & Ops Runbook](docs/39-监控与运维手册.md)
- **P3 Slice (v0.3.0)**: [Capability Assessment & Test Task Conclusions](docs/50-能力评估与测试任务结论.md) · [P3 Requirements & Acceptance](docs/51-P3需求与验收.md) · [P3 Architecture & Crates](docs/52-P3架构与crate划分.md) · [P3 Data Structures & Enums](docs/53-P3数据结构与枚举.md) · [P3 Contracts & CLI](docs/54-P3接口契约与CLI.md) · [P3 Tests & Risks](docs/55-P3测试与风险.md) · [P3 Golden Values & Acceptance](docs/56-P3黄金值与验收.md) · [P3 Quality Gate](docs/57-P3质量门禁结论.md) · [P3 Security Re-verification](docs/58-P3安全复验.md) · [Release Notes v0.3.0](docs/59-P3发布说明-v0.3.0.md)
- **P2 Slice (v0.2.0)**: [P2 Requirements & Acceptance](docs/40-P2需求与验收.md) · [P2 Architecture & Crates](docs/41-P2架构与crate划分.md) · [P2 Data Structures & Enums](docs/42-P2数据结构与枚举.md) · [P2 Contracts & CLI](docs/43-P2接口契约与CLI.md) · [P2 Tests & Risks](docs/44-P2测试与风险清单.md) · [P2 Data Model Impact](docs/45-P2数据模型影响与一致性.md) · [P2 Golden Values & Acceptance](docs/46-P2黄金值与验收.md) · [P2 Quality Gate](docs/47-P2质量门禁结论.md) · [P2 Security Re-verification](docs/48-P2安全复验.md) · [Release Notes v0.2.0](docs/49-P2发布说明-v0.2.0.md)

---

## Roadmap

| Phase | Content | Exit Criteria | Status |
|---|---|---|---|
| **P1 Headless Unified Kernel** | World + evaluator + snapshot replay + minimal Agent contract, pure parametric nodes | CI `save → step N → restore → step N` hashes identical | ✅ **Shipped in v0.1.0** |
| **P2 Modeling + Game Cross-domain Slice** | Basic geometry construction nodes + collision/motion rule nodes | Cross-domain invariants hold after geometry param changes | ✅ **Shipped in v0.2.0** |
| **P3 Timeline & Video Evaluation** | Timeline sampling, pure-function frame evaluation (`Camera`/`Keyframe`/`Compositor`, `frame`/`export`, `SQ-05~08`) | Video evaluation never pollutes simulation state; per-frame hash stable | ✅ **Shipped in v0.3.0** |
| **P4 Render Backend & Node Library** | Real-time rendering, complex geometry ops, compositing nodes | Renderer stays a read-only observer | Planned |
| **P5 Three Shells** | Web infinite canvas / blueprint editor, Desktop | Canvas composes the kernel while staying deterministic | Design ready |

> Design principle: **first prove in CI that the headless kernel yields the same hash for the same state and same inputs; then run the first cross-domain slice; only then build rendering and node libraries.**

---

## License

Licensed under the **Apache License 2.0**. See [LICENSE](LICENSE).
