# VibeLoom / 织界 · 接口 Mock 与黄金值

> 文档编号：28 ｜ 阶段：Phase 2 第二段 · 接口设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.api_mock_validation`
> 执行模式：**严格模式（strict）** ｜ 范围：本轮 CLI 内核 MVP（v0.1.0）
> 用途：后端实现的字节级黄金基线 + Agent 联调 Mock + 严格模式正常/边界/异常用例 + 确定性命令精确验收断言。
> **重要**：本文黄金值由独立 Python 参考脚本按锁定公式计算（非 Rust 实现产出），正是 CI 独立复核所需——两端各自算出同一值才算通过。

---

## 〇、黄金值计算口径（CI 独立复核基线）

### 0.1 公式与编码约定（复述，确保复核无歧义）

```
logical_hash = SHA256( DOMAIN_SEP ‖ schema_version:u32(LE,4B) ‖ postcard(logical_state_projection) )
DOMAIN_SEP   = b"VIBELOOM_LOGIC_V1"   // 17 字节，裸拼，无长度前缀
schema_version = 1                    // 本轮 MVP
```

**projection 编码序（23 字节空 World，全部为裸字节）**：

| 序 | 字段 | 编码 | 空 World 字节 |
|---|---|---|---|
| 1 | `nodes` | `BTreeMap` 长度(varint) + 逐项 | `00`（0 项） |
| 2 | `edges` | `BTreeMap` 长度(varint) + 逐项 | `00`（0 项） |
| 3 | `eval_mode` | `LeU32` 定长 4B | `00 00 00 00`（Edit=0） |
| 4 | `rng_state` | `LeU64` 定长 8B | `00×8` |
| 5 | `tick` | `LeU64` 定长 8B | `00×8` |
| 6 | `pending` | `BTreeMap` 长度(varint) + 逐项 | `00`（0 项） |

> **关键区分（实现者必读）**：
> - **标量字段**（schema_version / tick / rng_state / eval_mode / 参数值 / 判别式 / CanonStr 长度）→ **定长 LE**（T-ENC wrapper）。
> - **容器长度**（BTreeMap/Vec 的 item count）→ **postcard varint**（这是 postcard 的结构编码，非标量字段，保持不变）。
> - 二者组合仍是确定性的；黄金值即按此混合口径计算。若后端把容器长度也强制定长，黄金值会不符——**以本文黄金值为准**。

### 0.2 定长 LE 单元验证（A-ENC 前置）

| 值 | LeU32 | LeU64 | LeI64 |
|---|---|---|---|
| 0 | `00 00 00 00` | `00×8` | `00×8` |
| 1 | `01 00 00 00` | `01 00 00 00 00 00 00 00` | `01 00 00 00 00 00 00 00` |
| -1 | — | — | `ff×8` |
| i64::MAX | — | — | `ff ff ff ff ff ff ff 7f` |
| u32::MAX | `ff ff ff ff` | — | — |

- 断言：任意值编码长度恒定（LeU32=4B / LeU64=8B / LeI64=8B），与数值大小无关。
- `CanonStr("n1")` = `02 00 00 00 6e 31`（4B 长度 `2` LE + UTF-8 字节 `n1`）。
- `DOMAIN_SEP` hex = `564942454c4f4f4d5f4c4f4749435f5631`（17 字节）。

---

## 一、逻辑哈希黄金值表（核心基线）

| 场景 ID | 场景描述 | schema_version | tick | rng | eval_mode | nodes | logical_hash（黄金值） |
|---|---|---|---|---|---|---|---|
| **GH-01** | 空 World | 1 | 0 | 0 | Edit | 无 | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| **GH-02** | 空 World（版本 2） | 2 | 0 | 0 | Edit | 无 | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| **GH-03** | 单 Const 节点 n1=5 | 1 | 0 | 0 | Edit | n1=Const(5) | `0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2` |
| **GH-04** | GH-03 + tick=1 | 1 | 1 | 0 | Edit | n1=Const(5) | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| **GH-05** | GH-03 + rng=7 | 1 | 0 | 7 | Edit | n1=Const(5) | `0x2332d5af08a00d1525c280bbab1f60974e346a6d9615d22f3d8ce9ca982513bf` |
| **GH-06** | GH-03 + eval_mode=Sim | 1 | 0 | 0 | Sim | n1=Const(5) | `0x7a98ffab3aeb4f00e0b68c832d1bd738ad682633378ffed879bd850a81c1576b` |

### 1.1 GH-01 字节级展开（空 World，供逐字节比对）

- projection 字节（23B，全 0）：
  `0000000000000000000000000000000000000000000000`
- preimage（44B） = DOMAIN_SEP(17B) + schema_version(4B: `01000000`) + projection(23B)：
  `564942454c4f4f4d5f4c4f4749435f5631` + `01000000` + `0000000000000000000000000000000000000000000000`
- SHA256(preimage) = `efa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1`

### 1.2 GH-03 字节级展开（单 Const 节点 n1=5，52B projection）

- `node_key = CanonStr("n1")` = `020000006e31`
- `node_proj`：
  - kind Const=0 → `00000000`
  - params 长度 1 → `01`；key `CanonStr("value")`=`0500000076616c7565`；value `LeI64(5)`=`0500000000000000`
  - inputs 长度 0 → `00`
  - 合计 = `00000000 01 0500000076616c7565 0500000000000000 00`
- projection（52B） =
  `01`（nodes 1 项）+ `020000006e31` + `00000000010500000076616c7565050000000000000000` +
  `00`（edges 0）+ `00000000`（edit）+ `0000000000000000`（rng）+ `0000000000000000`（tick）+ `00`（pending 0）
- SHA256 = `8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2`

> **回归门禁**：后端 `insta` 锁定以上 6 个黄金值；任一不符即阻断（DH-07/R-D01）。新增/变更哈希口径须新 DOMAIN_SEP + 全量重算，**不得静默改值**。

---

## 二、事件链哈希黄金值（chain_hash）

```
GENESIS = 32 字节 0x00
chain_hash[0] = SHA256( GENESIS ‖ canonical(event_without_chain[0]) )
chain_hash[n] = SHA256( chain_hash[n-1] ‖ canonical(event_without_chain[n]) )
event_without_chain = seq(LeU64) ‖ event_type(LeU32) ‖ tick(LeU64) ‖ cmd_ids ‖ input_digest(32B)
                      ‖ affected_nodes ‖ validate_result(LeU32) ‖ hash_before(32B) ‖ hash_after(32B)
                      ‖ restore_source_sid(Option: 0x00=None | 0x01+SnapshotId=Some)
（cmd_ids/affected_nodes 为 varint 长度 + 逐项 CanonStr；字段序与 Event 声明序一致，共 10 个非链字段）
```

| 场景 | 事件 | chain_hash |
|---|---|---|
| **GH-E1** | TXN_APPLIED seq=1 tick=0, cmd_ids=[c1], input_digest=0x00×32, affected=[n1], PASS, before=GH-01, after=GH-03, restore=None | `0x7abfe83a4c3c621ed5ca047770d9935fe6e246732a210d5a2105a43f1f15b830` |
| **GH-E2** | TICK_HASH seq=2 tick=1, 无 cmd/affected, input_digest=0x00×32, PASS, before=GH-03, after=GH-04, restore=None | `0xedef10fd66e9ecff8c2e762acb1aa561ca618a7a65c561bf002f1098c7d32995` |

> **CL-02 / SEC-03 修正说明（2026-12-21，后端 寇豆码）**：
> ① 原表值 `0xca3549a7.../0x8748a38b...` 与 §二明文公式不符，按公式复算为 `0x8a4f4052.../0x0a2a53c6...`（CL-02 已修正）。
> ② SEC-03 安全修复：`input_digest` 与 `restore_source_sid` 原未进入 chain_hash 预映像，篡改后 verify 仍通过；
> 现按 Event 声明序补入两个字段（10 个非链字段全覆盖），黄金值随之更新为上表所列。
> 新值由独立 Python 脚本按 §二公式复算，Rust 实现（`events.rs::compute_chain_hash` / `verify_chain`）实测逐字符一致。

> 防篡改断言：篡改任一历史事件的任一字段 → 其 `chain_hash` 与后续全部断裂 → `audit`/`verify` 检出（B-T3）。

---

## 三、命令 JSON 样例（正常 / 边界 / 异常）

> 每个命令给出：请求（CLI 形态 + Agent 命令对象形态）、正常返回、边界用例、异常用例。黄金值引用 §一。

### 3.1 `init`

**请求**
```bash
vloom init --world /tmp/w1 --seed 0 --json
```
```json
{ "cmd": "init", "world": "/tmp/w1", "seed": 0 }
```
**正常返回**
```json
{ "ok": true, "code": "OK", "data": {
  "world_id": "w-7f3a", "hash": "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1", "schema_version": 1
}, "error": null }
```
- 边界：已存在 World 再 init 无 `--force` → `{ok:false, code:"ERR_SCHEMA_INVALID", data:null, error:"world 已存在，拒绝覆盖"}`
- 异常：只读目录 → `{ok:false, code:"PERSIST_FAIL", data:null, error:"无法写入 /tmp/w1/.vibeloom"}`

### 3.2 `node add`

**请求**
```bash
vloom node add --world /tmp/w1 --type const --params value=5 --json
```
```json
{ "cmd": "node add", "type": "const", "params": { "value": 5 } }
```
**正常返回**（PENDING：**图状态不变**，但 pending 进哈希白名单，逻辑哈希随队列变化）
```json
{ "ok": true, "code": "QUEUED", "data": {
  "node_id": "n1", "cmd_id": "c1", "status": "PENDING",
  "affected_nodes": [], "hash": "0xb81282137a31489b2e9fabad10247553fd64358b34f5ab5272b0d935b7c0ad4e"
}, "error": null }
```
> **CL-01 修正说明（2026-12-21，后端 寇豆码）**：`pending_commands` 在 22/24/26§2.1 中是逻辑哈希白名单字段且为回放必需字段，
> 故入队后逻辑哈希必然变化（实测值见上）。BR-02「下一 tick 生效」的准确含义是**图状态零变更**（节点/边/参数不变），
> 不是「逻辑哈希不变」。黄金值 GH-01~06 均为 pending 为空场景，不受影响。
- 边界：Add 节点带 `value` 参数 → `{ok:false, code:"ERR_PARAM_TYPE", data:null, error:"Add 节点无 value 参数"}`
- 异常：`--type div` → `{ok:false, code:"ERR_NODE_TYPE_UNKNOWN", data:null, error:"未知节点类型 'div'"}`

### 3.3 `node list`

**请求** `vloom node list --world /tmp/w1 --json` ｜ `{ "cmd": "node list" }`
**正常返回**（step 后 n1 已 APPLIED）
```json
{ "ok": true, "code": "QUERY_RESULT", "data": {
  "nodes": [ { "node_id": "n1", "kind": "const", "params": {"value":5}, "inputs": {}, "node_state": "ACTIVE" } ],
  "count": 1
}, "error": null }
```
- 边界：空 World → `{"nodes":[],"count":0}`
- 异常：`--type div` → `ERR_NODE_TYPE_UNKNOWN`

### 3.4 `node remove`

**请求** `vloom node remove --world /tmp/w1 --id n1 --json` ｜ `{ "cmd":"node remove","id":"n1" }`
**正常返回**
```json
{ "ok": true, "code": "QUEUED", "data": {
  "removed": true, "cmd_id": "c2", "status": "PENDING", "affected_nodes": ["n2"]
}, "error": null }
```
- 边界：删除有下游 n2 的节点 → affected_nodes 含 n2（传递闭包）
- 异常：`--id n99` → `ERR_NODE_NOT_FOUND`

### 3.5 `node set-param`

**请求** `vloom node set-param --world /tmp/w1 --id n1 --param value=7 --json` ｜ `{ "cmd":"node set-param","id":"n1","param":"value","value":7 }`
**正常返回**（P0-2/DR-02）
```json
{ "ok": true, "code": "QUEUED", "data": {
  "node_id": "n1", "cmd_id": "c3", "status": "PENDING",
  "affected_nodes": ["n1","n2"], "new_hash": "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782"
}, "error": null }
```
- 边界：设置相同值 → affected_nodes 固定为后端约定（待确认项，回归时固定一种）
- 异常：`--param value=abc` → `ERR_PARAM_TYPE`

### 3.6 `link`

**请求** `vloom link --world /tmp/w1 --from n1 --to n2 --input a --json` ｜ `{ "cmd":"link","from":"n1","to":"n2","input":"a" }`
**正常返回**
```json
{ "ok": true, "code": "QUEUED", "data": {
  "link_id": "l1", "cmd_id": "c4", "status": "PENDING", "affected_nodes": ["n2"]
}, "error": null }
```
- 边界：`from_port` 省略默认 `"out"`
- 异常：n2→n1 已成环 → `{ok:false, code:"ERR_CYCLE_DETECTED", data:null, error:"连线会形成依赖环，已拒绝"}`，原图字节不变

### 3.7 `unlink`

**请求** `vloom unlink --world /tmp/w1 --link l1 --json` ｜ `{ "cmd":"unlink","link":"l1" }`
**正常返回**
```json
{ "ok": true, "code": "QUEUED", "data": {
  "removed": true, "cmd_id": "c5", "status": "PENDING", "affected_nodes": ["n2"]
}, "error": null }
```
- 边界：断链后 n2 变 UNRESOLVED（派生态，query 可见）
- 异常：link 不存在 → `ERR_NODE_NOT_FOUND`

### 3.8 `graph`

**请求** `vloom graph --world /tmp/w1 --format json --json` ｜ `{ "cmd":"graph","format":"json" }`
**正常返回**
```json
{ "ok": true, "code": "QUERY_RESULT", "data": {
  "nodes": [ {"node_id":"n1","kind":"const","params":{"value":5},"inputs":{},"node_state":"ACTIVE"} ],
  "links": [ {"link_id":"l1","from_node":"n1","from_port":"out","to_node":"n2","to_port":"a"} ]
}, "error": null }
```
- 边界：`--format dot` → `data.dot` 为 DOT 字符串
- 异常：非法 format → `ERR_SCHEMA_INVALID`

### 3.9 `eval`

**请求** `vloom eval --world /tmp/w1 --json` ｜ `{ "cmd":"eval" }`
**正常返回**（n1=5，恰配 GH-03）
```json
{ "ok": true, "code": "HASH_OK", "data": {
  "results": { "n1": 5 }, "affected_nodes": ["n1"],
  "hash": "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2"
}, "error": null }
```
- 边界：`--node n1` 只算依赖子图
- 异常：i64::MAX + Add 溢出 → `{ok:false, code:"EVAL_ERROR", data:null, error:"checked_add 溢出"}`

### 3.10 `step`

**请求** `vloom step --world /tmp/w1 --ticks 1 --json` ｜ `{ "cmd":"step","ticks":1 }`
**正常返回**
```json
{ "ok": true, "code": "OK", "data": {
  "ticks": 1,
  "per_tick_hash": [ "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782" ],
  "final_hash": "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782",
  "rng_pos": 0
}, "error": null }
```
- 边界：`--ticks 0` / `5001` / `10000` → `ERR_TICKS_INVALID`（SEC-02：MAX_TICKS=5000）
- 异常：pending 成本 + `ticks×2` 超 10000 → `BUDGET_EXCEEDED`（SEC-02：step 计入成本闸门）

### 3.11 `query`

**请求** `vloom query --world /tmp/w1 --kind state --target n1 --json` ｜ `{ "cmd":"query","kind":"state","target":"n1" }`
**正常返回**
```json
{ "ok": true, "code": "QUERY_RESULT", "data": {
  "node_id": "n1", "kind": "const", "params": {"value":5}, "inputs": {}, "node_state": "ACTIVE"
}, "error": null }
```
- 边界：`--kind result` → `data.value` + `data.fingerprint`
- 异常：target=n99 → `ERR_NODE_NOT_FOUND`

### 3.12 `hash`

**请求** `vloom hash --world /tmp/w1 --json` ｜ `{ "cmd":"hash" }`
**正常返回**（空 World = GH-01）
```json
{ "ok": true, "code": "HASH_OK", "data": {
  "hash": "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1",
  "tick": 0, "rng_pos": 0, "schema_version": 1
}, "error": null }
```
- 边界：单节点 World → GH-03
- 异常：无（编码失败理论不可达 → `ERR_SCHEMA_INVALID`）
- **精确断言**：见 §四 A-HASH

### 3.13 `validate`

**请求** `vloom validate --world /tmp/w1 --json` ｜ `{ "cmd":"validate" }`
**正常返回**
```json
{ "ok": true, "code": "VALIDATE_OK", "data": {
  "results": [
    {"rule":"acyclic","result":"PASS"},
    {"rule":"no_dangling_port","result":"PASS"},
    {"rule":"no_detached_state","result":"PASS"}
  ],
  "all_passed": true
}, "error": null }
```
- 边界：`--rule acyclic` → 仅返回单项
- 异常：断言失败 → `{ok:false, code:"VALIDATE_FAIL", data:null, error:"断言 acyclic 失败：..."}`，前后 hash 不变

### 3.14 `events`

**请求** `vloom events --world /tmp/w1 --since 0 --limit 2 --json` ｜ `{ "cmd":"events","since":0,"limit":2 }`
**正常返回**
```json
{ "ok": true, "code": "QUERY_RESULT", "data": {
  "events": [
    {"seq":1,"event_type":"TXN_APPLIED","tick":0,"cmd_ids":["c1"],"input_digest":"0x...","affected_nodes":["n1"],"validate_result":"PASS","hash_before":"0xefa0a4dc...","hash_after":"0x8cd673c8...","restore_source_sid":null,"chain_hash":"0x7abfe83a..."},
    {"seq":2,"event_type":"TICK_HASH","tick":1,"cmd_ids":[],"input_digest":"0x...","affected_nodes":[],"validate_result":"PASS","hash_before":"0x8cd673c8...","hash_after":"0xfc4f7d7b...","restore_source_sid":null,"chain_hash":"0xedef10fd..."}
  ],
  "count": 2
}, "error": null }
```
- 边界：since 超最大 seq → `events:[]`
- 异常：limit<0 → `ERR_SCHEMA_INVALID`
- **精确断言**：chain_hash 按 GH-E1/GH-E2 校验

### 3.15 `audit`

**请求** `vloom audit --world /tmp/w1 --node n3 --json` ｜ `{ "cmd":"audit","node":"n3" }`
**正常返回**（P0-3/DR-03）
```json
{ "ok": true, "code": "AUDIT_OK", "data": {
  "target": { "node": "n3", "hash": "0xabc..." },
  "causal_chain": [
    { "seq": 41, "tick": 12, "cmd_ids": ["c9"], "input_digest": "0x...",
      "affected_nodes": ["n3","n5"], "hash_before": "0xa..", "hash_after": "0xb..",
      "validate_result": "PASS" }
  ],
  "diff_sources": [ "n3.param.v: 5 → 7" ]
}, "error": null }
```
- 边界：target 无历史事件 → `causal_chain:[]`
- 异常：同时给 `--node` 与 `--hash` → `ERR_SCHEMA_INVALID`；layout 字段绝不出现（DR-01）

### 3.16 `snapshot save`

**请求** `vloom snapshot save --world /tmp/w1 --tag base --json` ｜ `{ "cmd":"snapshot save","tag":"base" }`
**正常返回**
```json
{ "ok": true, "code": "SNAPSHOT_OK", "data": {
  "snapshot_id": "s1-base", "hash": "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2",
  "format_version": 1
}, "error": null }
```
- 边界：第 21 次 save → 轮转删除最旧，保留最近 20（Q-06）
- 异常：只读目录 → `PERSIST_FAIL`，无 `.tmp` 残留

### 3.17 `snapshot list`

**请求** `vloom snapshot list --world /tmp/w1 --json` ｜ `{ "cmd":"snapshot list" }`
**正常返回**
```json
{ "ok": true, "code": "QUERY_RESULT", "data": {
  "snapshots": [ {"snapshot_id":"s1-base","tag":"base","tick":0,"hash":"0x8cd673c8..."} ],
  "count": 1
}, "error": null }
```
- 边界：无快照 → `{"snapshots":[],"count":0}`

### 3.18 `snapshot restore`

**请求** `vloom snapshot restore --world /tmp/w1 --id s1-base --json` ｜ `{ "cmd":"snapshot restore","id":"s1-base" }`
**正常返回**
```json
{ "ok": true, "code": "RESTORE_OK", "data": {
  "from": "s1-base", "hash": "0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2", "atomic": true
}, "error": null }
```
- 边界：损坏 MAGIC/字节/checksum → `RESTORE_FAIL`，原 World **字节不变**（FV-08）
- 异常：重算 hash≠payload.logical_hash → `HASH_MISMATCH`
- **精确断言**：见 §四 A-RESTORE

### 3.19 `replay`

**请求** `vloom replay --world /tmp/w1 --commands cmds.json --to-hash 0xfc4f7d7b... --json`
```json
{ "cmd":"replay","commands":"cmds.json","to_hash":"0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782" }
```
**正常返回**
```json
{ "ok": true, "code": "REPLAY_MATCH", "data": {
  "final_hash": "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782",
  "matched": true, "ticks": 1
}, "error": null }
```
- 边界：无 `--to-hash` → 仅返回 final_hash，`matched:true`
- 异常：目标哈希错误 → `{ok:false, code:"HASH_MISMATCH", data:{"expected":"0xfc4f...","actual":"0xdead...","matched":false,"final_hash":"0xdead...","ticks":1}, error:"expected=... got=..."}`
- **精确断言**：见 §四 A-REPLAY

### 3.20 `verify`

**请求** `vloom verify --world /tmp/w1 --scenario save-step-restore --json` ｜ `{ "cmd":"verify","scenario":"save-step-restore" }`
**正常返回**（DH-01）
```json
{ "ok": true, "code": "REPLAY_MATCH", "data": {
  "scenario": "save-step-restore", "passed": true,
  "expected": "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782",
  "actual":   "0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782",
  "per_tick_hash": ["0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782"]
}, "error": null }
```
- 边界：`--scenario replay --script s.json` → 比对 final_hash
- 异常：注入壁钟读取 → `NON_DETERMINISTIC_CLOCK_READ` 或 `HASH_MISMATCH`，`passed:false`，退出码非 0
- **精确断言**：见 §四 A-VERIFY

---

## 四、确定性命令精确验收断言（严格模式核心）

> 每条断言必须可由 CI 自动执行；「通过」当且仅当全部子条件成立。所有命令输出先过 27 文档 schema 校验。

### A-ENC（编码黄金值回归，前置）
1. `LeU32/LeU64/LeI64` 对任意测试值编码长度恒定 4/8/8 字节（§0.2）。
2. `CanonStr("n1")` == `020000006e31`，无二次 varint 前缀。
3. 同一 projection 连续两次 `postcard::to_allocvec` 字节完全相等（DH-07）。
4. projection 白名单扫描无 `value_cache/cache_fingerprint/layout/position/pan/zoom` 标识符。

### A-HASH（hash 命令）
1. 空 World（sv=1,tick=0,rng=0,Edit）→ `data.hash == GH-01`。
2. 单 Const n1=5 → `data.hash == GH-03`。
3. sv=2 空 World → `data.hash == GH-02`（验证 schema_version 前缀生效）。
4. 布局注入（改 layout.json 坐标/pan/zoom）→ `data.hash` **不变**（DR-01/DR-T1）。
5. 同一状态连续两次 `vloom hash` → `data.hash` 完全相等（DH-03）。
6. 只读命令（query/events/validate/audit/graph/hash）执行前后 `data.hash` 不变（FV-06/IV-03）。

### A-STEP（step 命令）
1. `step --ticks 1`（n1=5, sv=1）→ `per_tick_hash[0] == GH-04`，`final_hash == GH-04`。
2. `step --ticks N` → `per_tick_hash.len() == N`，且逐项 == 独立脚本按 tick=1..N 重算值。
3. `rng_pos` 单调不减；带 `--seed` 时首 tick 的 rng 进哈希（GH-05 口径）。
4. 每次 eval_mode=Sim 的 tick，哈希含 eval_mode=1（GH-06 口径）。

### A-RESTORE（snapshot restore）
1. `save`→`step N` 记 A[1..N]；`restore`→`step N` 记 B[1..N]；**A == B 逐 tick 相等**（DH-01/B-T1）。
2. restore 成功 → `data.hash == 快照 payload.logical_hash`。
3. 损坏快照（改 MAGIC / format_version / 任意字节 / checksum）→ `RESTORE_FAIL`，原 World SHA256 **字节不变**（FV-08/B-T2）。
4. 重算 hash≠payload.logical_hash → `HASH_MISMATCH`，原 World 不变。
5. restore 后派生索引 O(V+E) 重建，`next_node_seq` 由最大 NodeId 后缀+1 恢复（T2）。

### A-REPLAY（replay 命令）
1. 命令序列回放 → `final_hash == 独立脚本按同序列回放值 == GH-04`（对应 step 场景）（DH-02）。
2. `--to-hash` 给定期望 → `matched==true` 当且仅当 `final_hash==to_hash`。
3. 回放全程在副本执行 → 原 World `data.hash` 前后不变。
4. 目标哈希错误 → `code==HASH_MISMATCH`，`data.expected/data.actual` 分别给出期望/实际值。

### A-VERIFY（verify 命令，CI 硬门禁）
1. `save-step-restore` → `passed==true` 当且仅当 `expected==actual` 且 `per_tick_hash` 逐项相等（DH-01）。
2. `replay` 场景 → `passed==true` 当且仅当 final_hash 匹配。
3. 退出码 == 0 当且仅当 `passed==true`（双重判定，防 CI 误判，05 §6）。
4. 注入确定性 bug（壁钟读取/浮点/不可回退随机）→ `passed==false` 且退出码非 0（RF-02）。
5. 事件链：篡改任一历史行 → `verify`/`audit` 检出 chain_hash 断裂（GH-E1/E2 口径，B-T3）。
   SEC-03 起 chain_hash 覆盖 Event 全部 10 个非链字段：篡改 `input_digest` 或 `restore_source_sid`
   同样被检出（`HASH_MISMATCH` / exit 6），实测已通过。

### A-EVAL（eval 命令）
1. 单 Const n1=5 → `results.n1==5`，`hash==GH-03`（DH-07）。
2. i64::MAX + Add → `EVAL_ERROR`，禁 wrap（D-T5）。
3. 改参数→eval→回退→再改 → 结果可复现（DH-06）；未变更节点 fingerprint 复用（FV-04）。
4. `affected_nodes` == 实际重算 dirty_set（同源，DR-T2/A-T5）。

---

## 五、Mock 校验用例汇总（联调用）

| 用例 ID | 命令序列 | 期望 | 覆盖 |
|---|---|---|---|
| M-01 | init → hash | hash=GH-01 | 空世界黄金值 |
| M-02 | init → node add const=5 → hash | hash=入队后哈希 `0xb8128213...`（图状态未变，pending 进哈希；见 CL-01） | BR-02 下一 tick |
| M-03 | M-02 → step 1 → hash | hash=GH-04 | APPLIED 生效 |
| M-04 | M-03 → eval | results.n1=5, hash=GH-04 | 求值一致 |
| M-05 | M-03 → query/events/validate/audit → hash | hash 恒=GH-04 | 只读零副作用 |
| M-06 | M-03 → snapshot save → step 2 → restore → step 2 | 两序列逐 tick 相等 | DH-01 |
| M-07 | 同命令序列执行两次 | final_hash 相等 | DH-03 |
| M-08 | node add type=div | ERR_NODE_TYPE_UNKNOWN | 异常码 |
| M-09 | link 成环 | ERR_CYCLE_DETECTED，原图不变 | 异常+状态零变更 |
| M-10 | step --ticks 0 | ERR_TICKS_INVALID | 边界码 |
| M-11 | 篡改 events.log 一行 → audit | chain_hash 断裂检出 | 防篡改 |
| M-12 | 注入壁钟读取 → verify | NON_DETERMINISTIC_CLOCK_READ / HASH_MISMATCH | DH-04/RF-02 |

---

## 六、严格模式补充

### 6.1 验证命令（设计产出，未实际验证）

```bash
# 黄金值回归（后端实现后）
cargo test -p vibeloom-world golden_hash_baseline -- --nocapture
# 全命令 Mock 序列
bash tests/mock/run_all.sh            # M-01~M-12
# 输出 schema 一致性
ajv validate -s cli-output.json -d tests/mock/*.out.json
# CI 硬门禁
vloom verify --scenario save-step-restore && echo GATE_PASS
```

> 当前内核代码未实现，黄金值由独立 Python 脚本计算（口径见 §0）；以上 cargo/vloom 命令**未实际运行**，须实现后回填实测值并与本文黄金值交叉核对。

### 6.2 回滚 / 验收 / 监控 / 失败处理

- **回滚**：黄金值随 DOMAIN_SEP/编码口径变更须整表重算并版本号递增；旧值保留作历史回归。
- **验收**：§四 A-* 全部断言通过；M-01~M-12 全过；GH-01~GH-06 + GH-E1/E2 后端实测与本文一致。
- **监控**：黄金值 diff（insta）、HASH_MISMATCH 次数、chain_hash 断裂告警、编码 panic 计数。
- **失败处理**：黄金值不符 → 定位字段级 diff + 暂停合入；确定性违约 → 阻断合入与上线（06 §4）。

---

## 七、v0.2.0-P2 追加黄金值 `GH-P2-01~04`（2026-12-21 回填）

> 追加说明（不改上文任何结论/数值）：P2 只追加 4 个节点判别式（`NodeType` 5~8）与 1 个错误码（17），
> 哈希口径（`DOMAIN_SEP` / 投影 6 字段 / `NodeProjection` 3 字段 / 编码序）**零改动**，
> 因此 `schema_version=1` 世界逐字节可比 GH-01~06、GH-E1/E2。

### 7.1 生成与双端一致

- 口径：§0.1 原样（`SHA256(DOMAIN_SEP ‖ schema_version:LeU32 ‖ postcard(projection))`；标量定长 LE、容器长度 postcard varint、`CanonStr` = 4B 长度 + UTF-8 裸字节）。
- **`params` 编码序 = UTF-8 字节序**（BTreeMap 键序，docs/45 C-01）：Box `sx,sy,sz,x,y,z`；Actor `height,radius,x,y,z`；MoveRule `dx,dy,fall_dz,step_max`；Goal `horizon,sx,sy,sz,x,y,z`。
- 独立参考脚本：`scripts/gen_gh_p2.py`（纯公式自算）；Rust 侧：`engine/vibeloom-world/tests/golden_p2.rs`。
- 比对：4 个哈希 + 4 份 projection 字节（487/536/536/536 B）**逐字符/逐字节一致**后回填（详见 docs/46 §二）。

### 7.2 `GH-P2` 表

| 场景 ID | tick | 状态要点（`schema_version=2`, `rng=0`, `eval_mode=Edit`, `pending={}`） | logical_hash |
|---|---|---|---|
| **GH-P2-01** | 1 | n1 Box(0,0,0,1000,1000,200)；n2 Box(1000,0,0,1000,1000,400)；n3 Actor(r200,h800,x500,y500,z200)；n4 MoveRule(500,0,300,100)；n5 Goal(1200,300,400,600,400,100,horizon3)；无边 | `0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06` |
| **GH-P2-02** | 2 | 同上，n3 x=1000,y=500,z=400；边 `l1: n3.out → n4.actor` | `0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56` |
| **GH-P2-03** | 3 | 同上，n3 x=1500,y=500,z=400 | `0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c` |
| **GH-P2-04** | 4 | 同上，n2 z=300（top=700）；n3 x=2000,y=500,z=700 | `0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5` |

### 7.3 M-01 断言口径变更（已登记，docs/44 §七-1）

- `v0.2.0` 起 `vloom init` 默认写入 `schema_version = 2` → 空世界哈希为 **GH-02**（`0x19e525c1…b984`，本值 v0.1 已锁定，非新算）。
- **GH-01**（`0xefa0a4dc…93d1`）继续有效，复现方式：`vloom init --schema-version 1`。
- `M-01` 的断言由「`init` → GH-01」调整为「`init` → GH-02；`init --schema-version 1` → GH-01」；M-02~M-12 未受影响。

> M-01 更新行（追加，不覆盖原行）：| M-01' | `init --schema-version 1` / `init` | hash=GH-01 / GH-02 | v0.2.0 默认 sv=2 |

### 7.4 `validate` 输出形状追加（docs/44 §七-2/3，A-43-01/02）

- FAIL：`ok=false`、`code="VALIDATE_FAIL"`、**退出码 4**、`data.results` 保留；FAIL 项含 `detail` 键，PASS 项省略该键。
- 未知规则名仍为 `ERR_SCHEMA_INVALID`（退出码 2）。
- `validate` 不写 `VALIDATE` 事件（事件条数不变，docs/41 A-41-02 / docs/45 C-04）。

### 7.5 备注（pending 与哈希）

`set-param` 入队后 `logical_hash` 随 `pending` 变化（投影白名单含 `pending`，与 §6.1 及 docs/30 §6.7-1 的 CL-01 一致）；
故「`set-param` → hash 不变」的旧表述不适用于任何版本的世界，实际不变量是**图状态零变更**（详见 docs/46 C-07）。

---

## 八、v0.3.0-P3 追加黄金值 `GH-P3-00~04`（回填，禁止预填已遵守）

> 追加说明（不改上文任何结论/数值）：P3 只追加 `NodeType` 判别式 9~11（`Camera`/`Keyframe`/`Compositor`）、
> `vibeloom-video` 只读 crate、`FrameApi` 与 4 条不变量（SQ-05~08）；**世界哈希口径零改动**
> （`DOMAIN_SEP` 17B、投影 6 字段、`NodeProjection` 3 字段、编码序全部不动），
> 帧/序列哈希走**独立哈希域**（`VIBELOOM_FRAME_V1` 17B / `VIBELOOM_SEQ_V1` 15B，docs/52 A-52-01）。

### 8.1 生成与双端一致

- 逻辑哈希口径：§0.1 原样；`params` 编码序仍为 UTF-8 字节序（Camera `far,half_span,tx,ty,tz,x,y,z`；Keyframe `t,tx,ty,tz,x,y,z`；Compositor `dt,frames,h,t0,w`）。
- 帧哈希口径（docs/51 §3.2 / docs/52 §七）：
  `frame_hash = SHA256( b"VIBELOOM_FRAME_V1" ‖ sv:LeU32 ‖ postcard(FrameProjection) )`；
  `seq_hash = SHA256( b"VIBELOOM_SEQ_V1" ‖ sv:LeU32 ‖ frames:LeU32 ‖ frame_hash[0] ‖ … )`。
  `FrameProjection` 10 字段：`compositor, t, width, height, camera, eye[3], target[3], axis, visible[], source_hash`
  （`[LeI64;3]` 定长无长度前缀；`axis` 为 `LeU32` 4B；**不含** `frame_hash`/index/路径/时间戳）。
- 独立参考脚本：`scripts/gen_gh_p3.py`（纯公式 + 独立实现的姿态插值/视野锥自算，含 `div_euclid` 负数自检）；
  Rust 侧：`engine/vibeloom-world/tests/golden_p3.rs`（GH-P3-00）、`engine/vibeloom-video/tests/p3_video.rs`（H1 + GH-P3-01~04 + 投影字节）、
  `cli/vloom/src/commands/verify.rs`（场景内常量）。
- 比对结果：`H1`、3 个 `frame_hash`、1 个 `seq_hash` 与脚本输出**逐字符一致**；帧 0 投影 127B / 帧 2 投影 121B 逐字节一致（详见 docs/56）。

### 8.2 `GH-P3` 表

| 场景 ID | 定义 | 值 |
|---|---|---|
| **GH-P3-00** | 空 World、`schema_version=3`、`rng=0`、`tick=0`、`eval_mode=Edit`、无节点/边/pending（`init` 默认） | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| **GH-P3-01** | 场景 `H1`（7 节点 + `l1: n4.out→n5.camera`、`l2: n4.out→n6.camera`、`l3: n4.out→n7.camera`、tick=2）下 `frame(compositor=n7, at=0)` | `0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c` |
| **GH-P3-02** | 同上，`at=100` | `0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae` |
| **GH-P3-03** | 同上，`at=200` | `0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5` |
| **GH-P3-04** | 同上，`export(n7)` 的 `seq_hash`（3 帧） | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |

> 场景 `H1` 的世界哈希（内部量，供交叉校验）：`0x6dd462ca0873cc625e6846ebea11579606c8d5bc8510545331b47a9b051990d2`（投影 893B；7 节点 `n1`Box(0,0,0,1000,1000,200)、`n2`Actor(r200,h800,500,500,200)、`n3`Goal(300,300,200,400,400,100,horizon3)、`n4`Camera(2000,500,1200,500,500,200,far4000,half_span3000)、`n5`Keyframe(t=0,2000,500,1200,500,500,200)、`n6`Keyframe(t=200,2000,2400,1200,500,2400,200)、`n7`Compositor(640,360,3,0,100)）。
> 逐帧期望：帧0 `eye=(2000,500,1200) target=(500,500,200) axis=0 visible=["n1"]`；帧1 `(2000,1450,1200)/(500,1450,200)/0/["n1"]`；帧2 `(2000,2400,1200)/(500,2400,200)/0/[]`。

### 8.3 M-01 断言口径变更（已登记，docs/52 §八 / docs/55 §六）

- `v0.3.0` 起 `vloom init` 默认写入 `schema_version = 3` → 空世界哈希为 **GH-P3-00**。
- **GH-01**（sv=1）复现：`vloom init --schema-version 1`；**GH-02**（sv=2）复现：`vloom init --schema-version 2`；`GH-03~06`/`GH-E1,E2`/`GH-P2-01~04` **值不变**。
- `docs/44 §7.3` 的 `M-01'` 行由本行**追加覆盖口径**（不改原行）：

> M-01'' 更新行（追加，不覆盖原行）：| M-01'' | `init --schema-version 1` / `--schema-version 2` / `init` | hash=GH-01 / GH-02 / GH-P3-00 | v0.3.0 默认 sv=3 |

### 8.4 备注（帧哈希与 `LinkId` 顺序）

- 帧哈希含 `source_hash = world.hash()` → 帧哈希隐式锁定世界状态（含边 `LinkId`）。
- 自包含 verify 场景（同进程连续提交）中 3 条 `link` 的 cmd 序号从 `c1` 起 → `l1→n5, l2→n6, l3→n7`（与 §8.2 定义一致）。
- **CLI 分次提交**时 `link` 的 cmd 序号由事件派生（`bump_cmd_seq_from` → `c8/c9/c10`），
  `BTreeMap<CmdId>` 字节序为 `c10 < c8 < c9` → 应用序为 `n7→n5→n6` → 边 id 不同 → 绝对帧哈希不同（docs/56 D-04）。
  这是 v0.1 既有 `CmdId` 口径，本轮**不改**；黄金值以自包含场景为门禁。
