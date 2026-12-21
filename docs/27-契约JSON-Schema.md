# VibeLoom / 织界 · 契约 JSON Schema（Agent 命令生成校验）

> 文档编号：27 ｜ 阶段：Phase 2 第二段 · 接口设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.endpoint_contract_design` / `api.api_mock_validation`
> 执行模式：**严格模式（strict）** ｜ 范围：本轮 CLI 内核 MVP（v0.1.0）
> 用途：Agent 生成命令前用本文 schema 做静态校验；后端用本文做输出契约测试。所有 schema 为 **Draft 2020-12**。

---

## 〇、类型约定（JSON 层）

| 契约层类型 | JSON 表示 | 校验规则 |
|---|---|---|
| `LeU32` | `integer` | `minimum:0, maximum:4294967295` |
| `LeU64` | `integer` | `minimum:0, maximum:18446744073709551615` |
| `LeI64` | `integer` | `minimum:-9223372036854775808, maximum:9223372036854775807` |
| `LogicalHash` | `string` | pattern `^0x[0-9a-f]{64}$` |
| `CanonStr`/`NodeId`/`LinkId`/`CmdId`/`SnapshotId` | `string` | 按语义 pattern 约束 |
| enum | `string` | `enum:[...]`（小写 kebab 入参 / 大写输出，见各 schema） |

> **重要**：JSON 层用原生 number，定长 LE 由 CLI 解析层转 wrapper 保证（见 26 文档 §1.1）；schema 只校验范围，不校验字节序——字节序由 A-ENC 黄金值回归保证。

---

## 一、统一返回体 schema

### 1.1 成功返回 `CliSuccess`

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/cli-success.json",
  "title": "CliSuccess",
  "type": "object",
  "required": ["ok", "code", "data", "error"],
  "additionalProperties": false,
  "properties": {
    "ok":   { "const": true },
    "code": { "$ref": "#/$defs/SuccessCode" },
    "data": { "type": "object" },
    "error": { "type": "null" }
  },
  "$defs": {
    "SuccessCode": {
      "enum": ["OK","QUEUED","HASH_OK","SNAPSHOT_OK","RESTORE_OK",
               "VALIDATE_OK","AUDIT_OK","QUERY_RESULT","REPLAY_MATCH"]
    }
  }
}
```

### 1.2 失败返回 `CliFailure`

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/cli-failure.json",
  "title": "CliFailure",
  "type": "object",
  "required": ["ok", "code", "data", "error"],
  "additionalProperties": false,
  "properties": {
    "ok":   { "const": false },
    "code": { "$ref": "error-code.json#/$defs/ErrorCode" },
    "data": { "type": "null" },
    "error": { "type": "string", "minLength": 1 }
  }
}
```

### 1.3 统一返回体（二者并集）

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/cli-output.json",
  "title": "CliOutput",
  "oneOf": [
    { "$ref": "cli-success.json" },
    { "$ref": "cli-failure.json" }
  ]
}
```

---

## 二、错误码 schema（error-code.json）

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/error-code.json",
  "title": "ErrorCode",
  "$defs": {
    "ErrorCode": {
      "type": "string",
      "description": "固定枚举，与 VlimoError 判别式 0~15 一一映射，不随文案变化",
      "enum": [
        "ERR_SCHEMA_INVALID",
        "ERR_NODE_TYPE_UNKNOWN",
        "ERR_NODE_NOT_FOUND",
        "ERR_PARAM_TYPE",
        "ERR_CYCLE_DETECTED",
        "ERR_TICKS_INVALID",
        "BUDGET_EXCEEDED",
        "BUDGET_QUEUED",
        "VALIDATE_FAIL",
        "RESTORE_FAIL",
        "HASH_MISMATCH",
        "ABI_VERSION_MISMATCH",
        "PERSIST_FAIL",
        "MODULE_REJECTED",
        "EVAL_ERROR",
        "NON_DETERMINISTIC_CLOCK_READ"
      ]
    },
    "ErrorCodeWithDisc": {
      "type": "object",
      "required": ["disc", "code", "message"],
      "properties": {
        "disc": { "type": "integer", "minimum": 0, "maximum": 15 },
        "code": { "$ref": "#/$defs/ErrorCode" },
        "message": { "type": "string" }
      }
    }
  }
}
```

| disc | code | disc | code |
|---|---|---|---|
| 0 | ERR_SCHEMA_INVALID | 8 | VALIDATE_FAIL |
| 1 | ERR_NODE_TYPE_UNKNOWN | 9 | RESTORE_FAIL |
| 2 | ERR_NODE_NOT_FOUND | 10 | HASH_MISMATCH |
| 3 | ERR_PARAM_TYPE | 11 | ABI_VERSION_MISMATCH |
| 4 | ERR_CYCLE_DETECTED | 12 | PERSIST_FAIL |
| 5 | ERR_TICKS_INVALID | 13 | MODULE_REJECTED |
| 6 | BUDGET_EXCEEDED | 14 | EVAL_ERROR |
| 7 | BUDGET_QUEUED | 15 | NON_DETERMINISTIC_CLOCK_READ |

---

## 三、公共类型 schema（common.json）

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/common.json",
  "$defs": {
    "NodeId":    { "type": "string", "pattern": "^n[0-9]+$" },
    "LinkId":    { "type": "string", "pattern": "^l[0-9]+$" },
    "CmdId":     { "type": "string", "pattern": "^c[0-9]+$" },
    "SnapshotId":{ "type": "string", "pattern": "^s[0-9]+-[a-z0-9-]+$" },
    "ParamName": { "type": "string", "pattern": "^[a-z][a-z0-9_]*$" },
    "PortName":  { "type": "string", "pattern": "^[a-z][a-z0-9_]*$" },
    "LogicalHash": { "type": "string", "pattern": "^0x[0-9a-f]{64}$" },
    "NodeType":  { "enum": ["const","add","sub","mul","neg"] },
    "EvalMode":  { "enum": ["edit","sim","render"] },
    "CommandStatus": { "enum": ["PENDING","APPLIED","REJECTED","BUDGET_QUEUED"] },
    "EventType": { "enum": ["TXN_APPLIED","TICK_HASH","RESTORE","VALIDATE","REJECTED","BUDGET"] },
    "ValidateResult": { "enum": ["PASS","FAIL"] },
    "LeU32": { "type": "integer", "minimum": 0, "maximum": 4294967295 },
    "LeU64": { "type": "integer", "minimum": 0, "maximum": 18446744073709551615 },
    "LeI64": { "type": "integer", "minimum": -9223372036854775808, "maximum": 9223372036854775807 },
    "Params": { "type": "object", "additionalProperties": { "$ref": "#/$defs/LeI64" } },
    "GraphFormat": { "enum": ["json","dot"] },
    "NodeRuntimeState": { "enum": ["ACTIVE","DIRTY","UNRESOLVED","ERROR"] }
  }
}
```

---

## 四、命令输入 schema（Agent 生成命令用）

> 每条命令输入 = 全局选项 + 命令参数。为便于 Agent 校验，给出"命令对象"形式（等价于 CLI 参数），字段 `cmd` 为命令名，`args` 为参数对象。

### 4.1 命令对象联合 schema `CommandInput`

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/command-input.json",
  "title": "CommandInput",
  "oneOf": [
    { "$ref": "#/$defs/Init" },
    { "$ref": "#/$defs/NodeAdd" },
    { "$ref": "#/$defs/NodeList" },
    { "$ref": "#/$defs/NodeRemove" },
    { "$ref": "#/$defs/SetParam" },
    { "$ref": "#/$defs/Link" },
    { "$ref": "#/$defs/Unlink" },
    { "$ref": "#/$defs/Graph" },
    { "$ref": "#/$defs/Eval" },
    { "$ref": "#/$defs/Step" },
    { "$ref": "#/$defs/Query" },
    { "$ref": "#/$defs/Hash" },
    { "$ref": "#/$defs/Validate" },
    { "$ref": "#/$defs/Events" },
    { "$ref": "#/$defs/Audit" },
    { "$ref": "#/$defs/SnapshotSave" },
    { "$ref": "#/$defs/SnapshotList" },
    { "$ref": "#/$defs/SnapshotRestore" },
    { "$ref": "#/$defs/Replay" },
    { "$ref": "#/$defs/Verify" }
  ],
  "$defs": {
    "GlobalOpts": {
      "type": "object",
      "properties": {
        "world": { "type": "string" },
        "seed":  { "$ref": "common.json#/$defs/LeU64" },
        "budget": { "$ref": "common.json#/$defs/LeU32" }
      },
      "additionalProperties": false
    },
    "Init": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "init" }, "world": { "type": "string" }, "seed": { "$ref": "common.json#/$defs/LeU64" } }
    },
    "NodeAdd": {
      "type": "object", "required": ["cmd", "type"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "node add" },
        "type": { "$ref": "common.json#/$defs/NodeType" },
        "params": { "$ref": "common.json#/$defs/Params" }
      }
    },
    "NodeList": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "node list" }, "type": { "$ref": "common.json#/$defs/NodeType" } }
    },
    "NodeRemove": {
      "type": "object", "required": ["cmd", "id"], "additionalProperties": false,
      "properties": { "cmd": { "const": "node remove" }, "id": { "$ref": "common.json#/$defs/NodeId" } }
    },
    "SetParam": {
      "type": "object", "required": ["cmd", "id", "param", "value"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "node set-param" },
        "id": { "$ref": "common.json#/$defs/NodeId" },
        "param": { "$ref": "common.json#/$defs/ParamName" },
        "value": { "$ref": "common.json#/$defs/LeI64" }
      }
    },
    "Link": {
      "type": "object", "required": ["cmd", "from", "to", "input"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "link" },
        "from": { "$ref": "common.json#/$defs/NodeId" },
        "to": { "$ref": "common.json#/$defs/NodeId" },
        "input": { "$ref": "common.json#/$defs/PortName" },
        "from_port": { "$ref": "common.json#/$defs/PortName", "default": "out" }
      }
    },
    "Unlink": {
      "type": "object", "required": ["cmd", "link"], "additionalProperties": false,
      "properties": { "cmd": { "const": "unlink" }, "link": { "$ref": "common.json#/$defs/LinkId" } }
    },
    "Graph": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "graph" }, "format": { "$ref": "common.json#/$defs/GraphFormat" } }
    },
    "Eval": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "eval" }, "node": { "$ref": "common.json#/$defs/NodeId" } }
    },
    "Step": {
      "type": "object", "required": ["cmd", "ticks"], "additionalProperties": false,
      "properties": { "cmd": { "const": "step" }, "ticks": { "type": "integer", "minimum": 1, "maximum": 1000000 } }
    },
    "Query": {
      "type": "object", "required": ["cmd", "kind", "target"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "query" },
        "kind": { "enum": ["state","result","slice"] },
        "target": { "$ref": "common.json#/$defs/NodeId" }
      }
    },
    "Hash": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "hash" } }
    },
    "Validate": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "validate" }, "rule": { "type": "string" } }
    },
    "Events": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "events" },
        "since": { "$ref": "common.json#/$defs/LeU64", "default": 0 },
        "limit": { "type": "integer", "minimum": 0, "maximum": 1000, "default": 50 }
      }
    },
    "Audit": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "audit" },
        "node": { "$ref": "common.json#/$defs/NodeId" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" }
      },
      "oneOf": [
        { "required": ["node"], "not": { "required": ["hash"] } },
        { "required": ["hash"], "not": { "required": ["node"] } }
      ]
    },
    "SnapshotSave": {
      "type": "object", "required": ["cmd", "tag"], "additionalProperties": false,
      "properties": { "cmd": { "const": "snapshot save" }, "tag": { "type": "string", "minLength": 1 } }
    },
    "SnapshotList": {
      "type": "object", "required": ["cmd"], "additionalProperties": false,
      "properties": { "cmd": { "const": "snapshot list" } }
    },
    "SnapshotRestore": {
      "type": "object", "required": ["cmd", "id"], "additionalProperties": false,
      "properties": { "cmd": { "const": "snapshot restore" }, "id": { "$ref": "common.json#/$defs/SnapshotId" } }
    },
    "Replay": {
      "type": "object", "required": ["cmd", "commands"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "replay" },
        "commands": { "type": "string" },
        "to_hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "from_snapshot": { "$ref": "common.json#/$defs/SnapshotId" }
      }
    },
    "Verify": {
      "type": "object", "required": ["cmd", "scenario"], "additionalProperties": false,
      "properties": {
        "cmd": { "const": "verify" },
        "scenario": { "enum": ["save-step-restore","replay"] },
        "script": { "type": "string" }
      }
    }
  }
}
```

> 注：全局选项 `--budget/--json/--pretty/--world/--seed` 由 CLI 全局解析层单独处理，不进入各命令对象；`GlobalOpts` 仅作参考定义，实际校验以 §4.1 各具体命令定义为准。

---

## 五、返回 data schema（后端输出契约测试用）

> 所有 data schema 均嵌在 `CliSuccess.data` 中校验。统一放在 `data-schema.json`。

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://vibeloom.dev/schema/data-schema.json",
  "$defs": {
    "InitData": {
      "type": "object", "required": ["world_id","hash","schema_version"], "additionalProperties": false,
      "properties": {
        "world_id": { "type": "string" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "schema_version": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "QueueData": {
      "type": "object",
      "required": ["cmd_id","status","affected_nodes","hash"], "additionalProperties": false,
      "properties": {
        "node_id": { "$ref": "common.json#/$defs/NodeId" },
        "link_id": { "$ref": "common.json#/$defs/LinkId" },
        "removed": { "type": "boolean" },
        "cmd_id": { "$ref": "common.json#/$defs/CmdId" },
        "status": { "const": "PENDING" },
        "affected_nodes": { "type": "array", "items": { "$ref": "common.json#/$defs/NodeId" } },
        "new_hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "NodeListView": {
      "type": "object",
      "required": ["node_id","kind","params","inputs","node_state"], "additionalProperties": false,
      "properties": {
        "node_id": { "$ref": "common.json#/$defs/NodeId" },
        "kind": { "$ref": "common.json#/$defs/NodeType" },
        "params": { "$ref": "common.json#/$defs/Params" },
        "inputs": { "type": "object", "additionalProperties": { "$ref": "common.json#/$defs/LinkId" } },
        "node_state": { "$ref": "common.json#/$defs/NodeRuntimeState" }
      }
    },
    "NodeListData": {
      "type": "object", "required": ["nodes","count"], "additionalProperties": false,
      "properties": {
        "nodes": { "type": "array", "items": { "$ref": "#/$defs/NodeListView" } },
        "count": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "GraphData": {
      "type": "object", "additionalProperties": false,
      "properties": {
        "nodes": { "type": "array", "items": { "$ref": "#/$defs/NodeListView" } },
        "links": { "type": "array", "items": {
          "type": "object", "required": ["link_id","from_node","from_port","to_node","to_port"],
          "properties": {
            "link_id": { "$ref": "common.json#/$defs/LinkId" },
            "from_node": { "$ref": "common.json#/$defs/NodeId" },
            "from_port": { "$ref": "common.json#/$defs/PortName" },
            "to_node": { "$ref": "common.json#/$defs/NodeId" },
            "to_port": { "$ref": "common.json#/$defs/PortName" }
          }
        }},
        "dot": { "type": "string" }
      }
    },
    "EvalData": {
      "type": "object", "required": ["results","affected_nodes","hash"], "additionalProperties": false,
      "properties": {
        "results": { "type": "object", "additionalProperties": { "$ref": "common.json#/$defs/LeI64" } },
        "affected_nodes": { "type": "array", "items": { "$ref": "common.json#/$defs/NodeId" } },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "StepData": {
      "type": "object", "required": ["ticks","per_tick_hash","final_hash","rng_pos"], "additionalProperties": false,
      "properties": {
        "ticks": { "$ref": "common.json#/$defs/LeU32" },
        "per_tick_hash": { "type": "array", "items": { "$ref": "common.json#/$defs/LogicalHash" } },
        "final_hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "rng_pos": { "$ref": "common.json#/$defs/LeU64" }
      }
    },
    "HashData": {
      "type": "object", "required": ["hash","tick","rng_pos","schema_version"], "additionalProperties": false,
      "properties": {
        "hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "tick": { "$ref": "common.json#/$defs/LeU64" },
        "rng_pos": { "$ref": "common.json#/$defs/LeU64" },
        "schema_version": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "QueryData": {
      "type": "object", "additionalProperties": false,
      "properties": {
        "node_id": { "$ref": "common.json#/$defs/NodeId" },
        "kind": { "$ref": "common.json#/$defs/NodeType" },
        "params": { "$ref": "common.json#/$defs/Params" },
        "inputs": { "type": "object" },
        "node_state": { "$ref": "common.json#/$defs/NodeRuntimeState" },
        "value": { "$ref": "common.json#/$defs/LeI64" },
        "fingerprint": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "ValidationItem": {
      "type": "object", "required": ["rule","result"], "additionalProperties": false,
      "properties": {
        "rule": { "type": "string" },
        "result": { "$ref": "common.json#/$defs/ValidateResult" },
        "detail": { "type": "string" }
      }
    },
    "ValidateData": {
      "type": "object", "required": ["results","all_passed"], "additionalProperties": false,
      "properties": {
        "results": { "type": "array", "items": { "$ref": "#/$defs/ValidationItem" } },
        "all_passed": { "type": "boolean" }
      }
    },
    "Event": {
      "type": "object",
      "required": ["seq","event_type","tick","cmd_ids","input_digest","affected_nodes","validate_result","hash_before","hash_after","restore_source_sid","chain_hash"],
      "additionalProperties": false,
      "properties": {
        "seq": { "$ref": "common.json#/$defs/LeU64" },
        "event_type": { "$ref": "common.json#/$defs/EventType" },
        "tick": { "$ref": "common.json#/$defs/LeU64" },
        "cmd_ids": { "type": "array", "items": { "$ref": "common.json#/$defs/CmdId" } },
        "input_digest": { "$ref": "common.json#/$defs/LogicalHash" },
        "affected_nodes": { "type": "array", "items": { "$ref": "common.json#/$defs/NodeId" } },
        "validate_result": { "$ref": "common.json#/$defs/ValidateResult" },
        "hash_before": { "$ref": "common.json#/$defs/LogicalHash" },
        "hash_after": { "$ref": "common.json#/$defs/LogicalHash" },
        "restore_source_sid": { "oneOf": [ { "$ref": "common.json#/$defs/SnapshotId" }, { "type": "null" } ] },
        "chain_hash": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "EventsData": {
      "type": "object", "required": ["events","count"], "additionalProperties": false,
      "properties": {
        "events": { "type": "array", "items": { "$ref": "#/$defs/Event" } },
        "count": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "AuditData": {
      "type": "object", "required": ["target","causal_chain","diff_sources"], "additionalProperties": false,
      "properties": {
        "target": {
          "type": "object", "additionalProperties": false,
          "properties": {
            "node": { "$ref": "common.json#/$defs/NodeId" },
            "hash": { "$ref": "common.json#/$defs/LogicalHash" }
          }
        },
        "causal_chain": { "type": "array", "items": { "$ref": "#/$defs/Event" } },
        "diff_sources": { "type": "array", "items": { "type": "string" } }
      }
    },
    "SnapshotSaveData": {
      "type": "object", "required": ["snapshot_id","hash","format_version"], "additionalProperties": false,
      "properties": {
        "snapshot_id": { "$ref": "common.json#/$defs/SnapshotId" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "format_version": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "SnapshotMeta": {
      "type": "object", "required": ["snapshot_id","tag","tick","hash"], "additionalProperties": false,
      "properties": {
        "snapshot_id": { "$ref": "common.json#/$defs/SnapshotId" },
        "tag": { "type": "string" },
        "tick": { "$ref": "common.json#/$defs/LeU64" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "SnapshotListData": {
      "type": "object", "required": ["snapshots","count"], "additionalProperties": false,
      "properties": {
        "snapshots": { "type": "array", "items": { "$ref": "#/$defs/SnapshotMeta" } },
        "count": { "$ref": "common.json#/$defs/LeU32" }
      }
    },
    "RestoreData": {
      "type": "object", "required": ["from","hash","atomic"], "additionalProperties": false,
      "properties": {
        "from": { "$ref": "common.json#/$defs/SnapshotId" },
        "hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "atomic": { "const": true }
      }
    },
    "ReplayData": {
      "type": "object", "required": ["final_hash","matched","ticks"], "additionalProperties": false,
      "properties": {
        "final_hash": { "$ref": "common.json#/$defs/LogicalHash" },
        "matched": { "type": "boolean" },
        "ticks": { "$ref": "common.json#/$defs/LeU64" },
        "expected": { "$ref": "common.json#/$defs/LogicalHash" },
        "actual": { "$ref": "common.json#/$defs/LogicalHash" }
      }
    },
    "VerifyData": {
      "type": "object", "required": ["scenario","passed","expected","actual"], "additionalProperties": false,
      "properties": {
        "scenario": { "enum": ["save-step-restore","replay"] },
        "passed": { "type": "boolean" },
        "expected": { "$ref": "common.json#/$defs/LogicalHash" },
        "actual": { "$ref": "common.json#/$defs/LogicalHash" },
        "per_tick_hash": { "type": "array", "items": { "$ref": "common.json#/$defs/LogicalHash" } }
      }
    }
  }
}
```

### 5.1 命令 → data schema 映射

| 命令 | 成功 code | data schema |
|---|---|---|
| init | OK | InitData |
| node add/remove/set-param/link/unlink | QUEUED | QueueData |
| node list | QUERY_RESULT | NodeListData |
| graph | QUERY_RESULT | GraphData |
| eval | HASH_OK | EvalData |
| step | OK | StepData |
| query | QUERY_RESULT | QueryData |
| hash | HASH_OK | HashData |
| validate | VALIDATE_OK | ValidateData |
| events | QUERY_RESULT | EventsData |
| audit | AUDIT_OK | AuditData |
| snapshot save | SNAPSHOT_OK | SnapshotSaveData |
| snapshot list | QUERY_RESULT | SnapshotListData |
| snapshot restore | RESTORE_OK | RestoreData |
| replay | REPLAY_MATCH | ReplayData |
| verify | REPLAY_MATCH | VerifyData |

---

## 六、严格模式补充

### 6.1 契约测试断言

- S-T1：任一命令输出用 `cli-output.json` 校验，`oneOf` 恰好命中一个分支。
- S-T2：所有失败输出 `data:null` 且 `code ∈ ErrorCode` 枚举；成功输出 `error:null`。
- S-T3：`LogicalHash` 全部匹配 `^0x[0-9a-f]{64}$`（小写 hex）。
- S-T4：`Audit` 输入 schema 的 `oneOf` 保证 `--node`/`--hash` 互斥且必居其一。
- S-T5：`QueueData.status` 恒为 `PENDING`（入队态；APPLIED 由 step 后 hash 变化体现，非本 data）。
- S-T6：`Event` 11 字段齐全、`additionalProperties:false`（防壁钟字段混入，DH-04）。

### 6.2 验证命令（未实际验证）

```bash
# 用 ajv 校验命令与输出
ajv validate -s command-input.json -d sample-cmd.json
ajv validate -s cli-output.json -d sample-output.json
ajv validate -s data-schema.json -d sample-data.json
cargo test -p vibeloom-contract schema_conformance   # 后端 Rust 侧 JSON Schema 一致性
```

> 当前内核与 JSON 样例文件未生成，以上命令**未实际运行**。

### 6.3 回滚 / 验收 / 失败处理

- **回滚**：schema 变更向后兼容（新增字段 optional）；破坏性变更升 `$id` 版本并保留旧版。
- **验收**：S-T1~S-T6 全过；Agent 用 command-input.json 生成的命令 100% 通过 schema 校验。
- **失败处理**：schema 校验失败 → Agent 端拒绝生成，不上报 CLI；输出 schema 不符 → 后端契约测试失败，阻断合入。
