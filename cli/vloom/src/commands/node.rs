use crate::commands::{open, parse_params};
use crate::output::{fail_data, fail_error, succeed};
use serde_json::{json, Value};
use std::path::Path;
use vibeloom_contract::{parse_node_type, CommandApi, NodeView, QueryApi, ValidationApi, Validator};
use vibeloom_world::{txn, CanonStr, CmdId, Command, CommandKind, CommandPayload, VlimoError};

type R = Result<(&'static str, Value), VlimoError>;

pub fn add(root: &Path, seed: Option<i64>, budget: Option<u32>, ty: &str, params: &[String], pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let kind = parse_node_type(ty)?;
        let p = parse_params(params)?;
        // 参数键集合闭合 + 单键约束、以及 P2 节点的 schema_version 准入，
        // 统一由 txn::validate_command 判定（单一判定源，防口径分裂）
        let payload = CommandPayload::NodeAdd { kind, params: p };
        txn::validate_command(&c.world, &payload)?;
        let cost = Command::base_cost(CommandKind::NodeAdd, &payload);
        let cmd = txn::make_command(CmdId::new(""), payload, c.world.tick, cost);
        let receipt = c.submit(cmd)?;
        Ok(("QUEUED", json!({
            "node_id": c.world.peek_node_id().as_str(),
            "cmd_id": receipt.cmd_id.as_str(),
            "status": "PENDING",
            "affected_nodes": [],
            "hash": c.world.hash().to_hex(),
        })))
    })();
    emit(r, pretty)
}

fn node_view_json(v: &NodeView) -> Value {
    json!({
        "node_id": v.node_id.as_str(),
        "kind": v.kind.code_name(),
        "params": v.params.iter().map(|(k, x)| (k.as_str(), x.value())).collect::<std::collections::BTreeMap<_, _>>(),
        "inputs": v.inputs.iter().map(|(k, x)| (k.as_str(), x.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
        "node_state": v.node_state.as_str().to_uppercase(),
    })
}

pub fn list(root: &Path, seed: Option<i64>, budget: Option<u32>, filter: Option<&str>, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let f = match filter {
            Some(s) => Some(parse_node_type(s)?),
            None => None,
        };
        let nodes: Vec<Value> = c.node_list(f).iter().map(node_view_json).collect();
        let count = nodes.len();
        Ok(("QUERY_RESULT", json!({ "nodes": nodes, "count": count })))
    })();
    emit(r, pretty)
}

pub fn remove(root: &Path, seed: Option<i64>, budget: Option<u32>, id: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        if !c.world.nodes.contains_key(&vibeloom_world::NodeId::new(id)) {
            return Err(VlimoError::NodeNotFound);
        }
        let payload = CommandPayload::NodeRemove { node_id: vibeloom_world::NodeId::new(id) };
        let cost = Command::base_cost(CommandKind::NodeRemove, &payload);
        let receipt = c.submit(txn::make_command(CmdId::new(""), payload, c.world.tick, cost))?;
        Ok(("QUEUED", json!({
            "removed": true,
            "cmd_id": receipt.cmd_id.as_str(),
            "status": "PENDING",
            "affected_nodes": receipt.affected_nodes.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            "hash": c.world.hash().to_hex(),
        })))
    })();
    emit(r, pretty)
}

pub fn set_param(root: &Path, seed: Option<i64>, budget: Option<u32>, id: &str, params: &[String], pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let nid = vibeloom_world::NodeId::new(id);
        let node = c.world.nodes.get(&nid).ok_or(VlimoError::NodeNotFound)?;
        let parsed = parse_params(params)?;
        for (k, v) in &parsed {
            // 单键校验：键必须属于该类型参数集合，且新值满足该键约束（docs/42 §3.1）
            vibeloom_world::NodeType::validate_param_value(node.kind, k.as_str(), *v)?;
        }
        let mut last_id = String::new();
        let mut affected: Vec<String> = Vec::new();
        for (k, v) in parsed {
            let payload = CommandPayload::SetParam { node_id: nid.clone(), key: k.clone(), value: v };
            let cost = Command::base_cost(CommandKind::SetParam, &payload);
            let rec = c.submit(txn::make_command(CmdId::new(""), payload, c.world.tick, cost))?;
            last_id = rec.cmd_id.as_str().to_string();
            for n in &rec.affected_nodes {
                if !affected.contains(&n.as_str().to_string()) {
                    affected.push(n.as_str().to_string());
                }
            }
        }
        if last_id.is_empty() {
            return Err(VlimoError::ParamType);
        }
        Ok(("QUEUED", json!({
            "node_id": id,
            "cmd_id": last_id,
            "status": "PENDING",
            "affected_nodes": affected,
            "new_hash": c.world.hash().to_hex(),
        })))
    })();
    emit(r, pretty)
}

pub fn link(root: &Path, seed: Option<i64>, budget: Option<u32>, from: &str, to: &str, input: &str, from_port: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let payload = CommandPayload::Link {
            from_node: vibeloom_world::NodeId::new(from),
            from_port: CanonStr::new(from_port),
            to_node: vibeloom_world::NodeId::new(to),
            to_port: CanonStr::new(input),
        };
        let cost = Command::base_cost(CommandKind::Link, &payload);
        let pending_links = c.world.pending_commands.values()
            .filter(|cmd| cmd.kind == CommandKind::Link).count() as u64;
        let rec = c.submit(txn::make_command(CmdId::new(""), payload, c.world.tick, cost))?;
        Ok(("QUEUED", json!({
            "link_id": c.world.peek_link_id_offset(pending_links).as_str(),
            "cmd_id": rec.cmd_id.as_str(),
            "status": "PENDING",
            "affected_nodes": rec.affected_nodes.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            "hash": c.world.hash().to_hex(),
        })))
    })();
    emit(r, pretty)
}

pub fn unlink(root: &Path, seed: Option<i64>, budget: Option<u32>, link_id: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let payload = CommandPayload::Unlink { link_id: vibeloom_world::LinkId::new(link_id) };
        let cost = Command::base_cost(CommandKind::Unlink, &payload);
        let rec = c.submit(txn::make_command(CmdId::new(""), payload, c.world.tick, cost))?;
        Ok(("QUEUED", json!({
            "removed": true,
            "cmd_id": rec.cmd_id.as_str(),
            "status": "PENDING",
            "affected_nodes": rec.affected_nodes.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            "hash": c.world.hash().to_hex(),
        })))
    })();
    emit(r, pretty)
}

pub fn validate(root: &Path, seed: Option<i64>, budget: Option<u32>, rule: Option<&str>, pretty: bool) -> ! {
    let r: Result<(bool, Value), VlimoError> = (|| {
        let c = open(root, seed, budget)?;
        let results = match rule {
            Some(name) => vec![Validator::validate_rule(&c.world, &CanonStr::new(name))?],
            None => Validator::validate(&c.world)?,
        };
        let all_passed = results.iter().all(|x| x.result == vibeloom_world::ValidateResult::Pass);
        let js: Vec<Value> = results.iter().map(|x| {
            let mut obj = serde_json::Map::new();
            obj.insert("rule".to_string(), json!(x.rule.as_str()));
            obj.insert("result".to_string(), json!(x.result.as_str().to_uppercase()));
            // A-43-02：detail 仅 FAIL 出现（PASS 省略该键，保持 v0.1 PASS 形状）
            if x.result == vibeloom_world::ValidateResult::Fail {
                if let Some(d) = &x.detail {
                    obj.insert("detail".to_string(), json!(d.as_str()));
                }
            }
            Value::Object(obj)
        }).collect();
        Ok((all_passed, json!({ "results": js, "all_passed": all_passed })))
    })();
    match r {
        Ok((true, data)) => succeed("VALIDATE_OK", data, pretty),
        // A-43-01：失败 → ok=false、exit 4、data.results 保留（含 detail）
        Ok((false, data)) => fail_data("VALIDATE_FAIL", "VALIDATE_FAIL", data, 4, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

fn emit(r: R, pretty: bool) -> ! {
    match r {
        Ok((code, data)) => succeed(code, data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

