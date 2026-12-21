use crate::commands::{open, parse_params};
use crate::output::{fail_error, succeed};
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
        if p.len() != kind.expected_params().len()
            || !kind.expected_params().iter().all(|k| p.contains_key(&CanonStr::new(k)))
        {
            return Err(VlimoError::ParamType);
        }
        let payload = CommandPayload::NodeAdd { kind, params: p };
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
        "kind": v.kind.as_str().to_lowercase(),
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
        for (k, _) in &parsed {
            if !node.kind.expected_params().contains(&k.as_str()) {
                return Err(VlimoError::ParamType);
            }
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
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let results = match rule {
            Some(name) => vec![Validator::validate_rule(&c.world, &CanonStr::new(name))?],
            None => Validator::validate(&c.world)?,
        };
        let all_passed = results.iter().all(|x| x.result == vibeloom_world::ValidateResult::Pass);
        let js: Vec<Value> = results.iter().map(|x| json!({
            "rule": x.rule.as_str(),
            "result": x.result.as_str().to_uppercase(),
        })).collect();
        let code = if all_passed { "VALIDATE_OK" } else { "VALIDATE_FAIL" };
        Ok((code, json!({ "results": js, "all_passed": all_passed })))
    })();
    emit(r, pretty)
}

fn emit(r: R, pretty: bool) -> ! {
    match r {
        Ok((code, data)) => succeed(code, data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}

