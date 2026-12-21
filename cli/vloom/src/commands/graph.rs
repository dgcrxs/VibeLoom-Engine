use crate::commands::open;
use crate::output::{fail_error, fail_with, succeed};
use serde_json::{json, Value};
use std::path::Path;
use vibeloom_contract::{AuditTarget, GraphFormat, QueryApi, SemanticApi};
use vibeloom_world::{EventJson, LeU32, LeU64, LogicalHash, NodeId, VlimoError};

type R = Result<(&'static str, Value), VlimoError>;

pub fn graph(root: &Path, seed: Option<i64>, budget: Option<u32>, format: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let fmt = match format {
            "json" => GraphFormat::Json,
            "dot" => GraphFormat::Dot,
            _ => return Err(VlimoError::SchemaInvalid),
        };
        let g = c.graph(fmt);
        if let Some(dot) = g.dot {
            Ok(("QUERY_RESULT", json!({ "dot": dot.as_str() })))
        } else {
            let nodes: Vec<Value> = g.nodes.iter().map(|n| json!({
                "node_id": n.node_id.as_str(),
                "kind": n.kind.code_name(),
                "params": n.params.iter().map(|(k, v)| (k.as_str(), v.value())).collect::<std::collections::BTreeMap<_, _>>(),
                "inputs": n.inputs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
                "node_state": n.node_state.as_str().to_uppercase(),
            })).collect();
            let links: Vec<Value> = g.links.iter().map(|e| json!({
                "link_id": e.link_id.as_str(),
                "from_node": e.from_node.as_str(),
                "from_port": e.from_port.as_str(),
                "to_node": e.to_node.as_str(),
                "to_port": e.to_port.as_str(),
            })).collect();
            Ok(("QUERY_RESULT", json!({ "nodes": nodes, "links": links })))
        }
    })();
    emit(r, pretty)
}

pub fn eval(root: &Path, seed: Option<i64>, budget: Option<u32>, node: Option<&str>, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let target = node.map(NodeId::new);
        let receipt = c.eval(target.as_ref())?;
        let results: std::collections::BTreeMap<String, i64> = receipt
            .results
            .iter()
            .filter_map(|(k, v)| i64::try_from(v.value()).ok().map(|x| (k.as_str().to_string(), x)))
            .collect();
        Ok(("HASH_OK", json!({
            "results": results,
            "affected_nodes": receipt.affected_nodes.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
            "hash": receipt.hash.to_hex(),
        })))
    })();
    emit(r, pretty)
}

pub fn step(root: &Path, seed: Option<i64>, budget: Option<u32>, ticks: u32, pretty: bool) -> ! {
    let r: R = (|| {
        let mut c = open(root, seed, budget)?;
        let receipt = c.step(LeU32::new(ticks))?;
        Ok(("OK", json!({
            "ticks": ticks,
            "per_tick_hash": receipt.per_tick_hash.iter().map(|h| h.to_hex()).collect::<Vec<_>>(),
            "final_hash": receipt.final_hash.to_hex(),
            "rng_pos": receipt.rng_pos.value(),
        })))
    })();
    emit(r, pretty)
}

pub fn query(root: &Path, seed: Option<i64>, budget: Option<u32>, kind: &str, target: &str, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        match kind {
            // SQ-Q1：只读语义查询（Actor 当前几何/支撑状态）
            "actor_state" => {
                if target.contains(':') {
                    return Err(VlimoError::ParamType);
                }
                let a = c.actor_state(&NodeId::new(target))?;
                Ok(("QUERY_RESULT", json!({
                    "x": a.x,
                    "y": a.y,
                    "z": a.z,
                    "radius": a.radius,
                    "height": a.height,
                    "grounded": a.grounded,
                    "support_box": a.support_box.as_ref().map(|n| n.as_str()),
                })))
            }
            // SQ-Q2：只读语义查询（rollout 可达性报告，target = `<actor>:<goal>`）
            "reach" => {
                let (aid, gid) = target.split_once(':').ok_or(VlimoError::ParamType)?;
                if aid.is_empty() || gid.is_empty() {
                    return Err(VlimoError::ParamType);
                }
                let rep = c.reach(&NodeId::new(aid), &NodeId::new(gid))?;
                Ok(("QUERY_RESULT", json!({
                    "reachable": rep.reachable,
                    "reached_tick": rep.reached_tick,
                    "horizon": rep.horizon,
                    "ticks_simulated": rep.ticks_simulated,
                    "final_x": rep.final_x,
                    "final_y": rep.final_y,
                    "final_z": rep.final_z,
                    "reason": rep.reason.as_str(),
                })))
            }
            _ => {
                let id = NodeId::new(target);
                match kind {
                    "state" => {
                        let s = c.state(&id)?;
                        Ok(("QUERY_RESULT", json!({
                            "node_id": s.node_id.as_str(),
                            "kind": s.kind.code_name(),
                            "params": s.params.iter().map(|(k, v)| (k.as_str(), v.value())).collect::<std::collections::BTreeMap<_, _>>(),
                            "inputs": s.inputs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
                            "node_state": s.node_state.as_str().to_uppercase(),
                        })))
                    }
                    "result" => {
                        let v = c.result(&id)?;
                        Ok(("QUERY_RESULT", json!({
                            "node_id": v.node_id.as_str(),
                            "value": i64::try_from(v.value.value()).map_err(|_| VlimoError::EvalError)?,
                            "fingerprint": v.fingerprint.to_hex(),
                        })))
                    }
                    "slice" => {
                        let s = c.state(&id)?;
                        Ok(("QUERY_RESULT", json!({
                            "node_id": s.node_id.as_str(),
                            "node_state": s.node_state.as_str().to_uppercase(),
                            "ports": s.inputs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
                        })))
                    }
                    _ => Err(VlimoError::SchemaInvalid),
                }
            }
        }
    })();
    emit(r, pretty)
}

pub fn hash(root: &Path, seed: Option<i64>, budget: Option<u32>, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        Ok(("HASH_OK", json!({
            "hash": c.hash().to_hex(),
            "tick": c.world.tick.value(),
            "rng_pos": c.world.rng.state.value(),
            "schema_version": c.world.schema_version.value(),
        })))
    })();
    emit(r, pretty)
}

pub fn events(root: &Path, seed: Option<i64>, budget: Option<u32>, since: u64, limit: usize, pretty: bool) -> ! {
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let list: Vec<EventJson> = c.events(LeU64::new(since), limit).iter().map(EventJson::from).collect();
        let count = list.len();
        Ok(("QUERY_RESULT", json!({ "events": list, "count": count })))
    })();
    emit(r, pretty)
}

pub fn audit(root: &Path, seed: Option<i64>, budget: Option<u32>, node: Option<&str>, hash_hex: Option<&str>, pretty: bool) -> ! {
    if node.is_some() == hash_hex.is_some() {
        fail_with("ERR_SCHEMA_INVALID", "audit 需要且仅需要 --node 或 --hash 之一", 2, pretty);
    }
    let r: R = (|| {
        let c = open(root, seed, budget)?;
        let target = match (node, hash_hex) {
            (Some(n), None) => AuditTarget::ByNode(NodeId::new(n)),
            (None, Some(h)) => AuditTarget::ByHash(LogicalHash::from_hex(h)?),
            _ => return Err(VlimoError::SchemaInvalid),
        };
        let report = c.audit(target)?;
        let target_json = match &report.target {
            AuditTarget::ByNode(n) => json!({ "node": n.as_str(), "hash": c.hash().to_hex() }),
            AuditTarget::ByHash(h) => json!({ "hash": h.to_hex() }),
        };
        let chain: Vec<EventJson> = report.causal_chain.iter().map(EventJson::from).collect();
        Ok(("AUDIT_OK", json!({
            "target": target_json,
            "causal_chain": chain,
            "diff_sources": report.diff_sources.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        })))
    })();
    emit(r, pretty)
}

fn emit(r: R, pretty: bool) -> ! {
    match r {
        Ok((code, data)) => succeed(code, data, pretty),
        Err(e) => fail_error(e, pretty),
    }
}
