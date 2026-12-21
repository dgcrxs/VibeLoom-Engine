//! TDD 红灯测试：黄金值基线（GH-01~GH-06）与 A-ENC 编码基线。
//! 依据 docs/28-接口Mock与黄金值.md，由独立 Python 脚本复核过口径。
use std::collections::BTreeMap;
use vibeloom_world::{
    compute_logical_hash, CanonStr, EvalMode, LeI64, LeU32, LeU64, LogicalHash, NodeId, NodeType,
    SplitMix64, DOMAIN_SEP,
};

fn h(s: &str) -> LogicalHash {
    LogicalHash::from_hex(s).expect("valid hex")
}

fn gh03_world() -> vibeloom_world::World {
    let mut w = vibeloom_world::World::new(1, 0);
    let mut params = BTreeMap::new();
    params.insert(CanonStr::new("value"), LeI64::new(5));
    w.nodes.insert(
        NodeId::new("n1"),
        vibeloom_world::Node::new(NodeId::new("n1"), NodeType::Const, params),
    );
    w.recompute_hash();
    w
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn a_enc_domain_sep_and_empty_projection() {
    assert_eq!(hex(DOMAIN_SEP), "564942454c4f4f4d5f4c4f4749435f5631");
    assert_eq!(DOMAIN_SEP.len(), 17);
    let w = vibeloom_world::World::new(1, 0);
    let bytes = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
    assert_eq!(bytes.len(), 23, "空 World projection 必须 23 字节");
    assert!(bytes.iter().all(|&b| b == 0), "空 World projection 全 0");
    assert_eq!(postcard::to_allocvec(&CanonStr::new("n1")).unwrap(), vec![2, 0, 0, 0, 0x6e, 0x31]);
    assert_eq!(postcard::to_allocvec(&LeI64::new(5)).unwrap(), vec![5, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_enc_fixed_width_scalars() {
    for v in [0u32, 1, u32::MAX] {
        assert_eq!(postcard::to_allocvec(&LeU32::new(v)).unwrap().len(), 4);
    }
    for v in [0u64, 1, u64::MAX] {
        assert_eq!(postcard::to_allocvec(&LeU64::new(v)).unwrap().len(), 8);
    }
    for v in [0i64, 1, -1, i64::MAX, i64::MIN] {
        assert_eq!(postcard::to_allocvec(&LeI64::new(v)).unwrap().len(), 8);
    }
}

/// 实测值打印（--nocapture 可见），用于黄金值比对回传。
#[test]
fn golden_measured_values_dump() {
    let empty = vibeloom_world::World::new(1, 0);
    let empty2 = vibeloom_world::World::new(2, 0);
    let gh03 = gh03_world();
    let mut t = gh03_world(); t.tick = LeU64::new(1);
    let mut r = gh03_world(); r.rng.state = LeU64::new(7);
    let mut e = gh03_world(); e.eval_mode = EvalMode::Sim;
    println!("GH-01 measured = 0x{}", compute_logical_hash(&empty).unwrap().to_hex().trim_start_matches("0x"));
    println!("GH-02 measured = 0x{}", compute_logical_hash(&empty2).unwrap().to_hex().trim_start_matches("0x"));
    println!("GH-03 measured = 0x{}", compute_logical_hash(&gh03).unwrap().to_hex().trim_start_matches("0x"));
    println!("GH-04 measured = 0x{}", compute_logical_hash(&t).unwrap().to_hex().trim_start_matches("0x"));
    println!("GH-05 measured = 0x{}", compute_logical_hash(&r).unwrap().to_hex().trim_start_matches("0x"));
    println!("GH-06 measured = 0x{}", compute_logical_hash(&e).unwrap().to_hex().trim_start_matches("0x"));
}

#[test]
fn gh_01_empty_world() {
    let w = vibeloom_world::World::new(1, 0);
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1")
    );
}

#[test]
fn gh_02_empty_world_sv2() {
    let w = vibeloom_world::World::new(2, 0);
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984")
    );
}

#[test]
fn gh_03_single_const() {
    assert_eq!(
        compute_logical_hash(&gh03_world()).unwrap(),
        h("0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2")
    );
}

#[test]
fn gh_04_tick_1() {
    let mut w = gh03_world();
    w.tick = LeU64::new(1);
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782")
    );
}

#[test]
fn gh_05_rng_7() {
    let mut w = gh03_world();
    w.rng.state = LeU64::new(7);
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0x2332d5af08a00d1525c280bbab1f60974e346a6d9615d22f3d8ce9ca982513bf")
    );
}

#[test]
fn gh_06_eval_sim() {
    let mut w = gh03_world();
    w.eval_mode = EvalMode::Sim;
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0x7a98ffab3aeb4f00e0b68c832d1bd738ad682633378ffed879bd850a81c1576b")
    );
}

#[test]
fn dh_05_splitmix64_save_restore() {
    let mut r = SplitMix64::new(0);
    let first: Vec<u64> = (0..8).map(|_| r.next_u64()).collect();
    let pos = r.state;
    let mut r2 = SplitMix64::from_state(pos.value());
    let second: Vec<u64> = (0..8).map(|_| r2.next_u64()).collect();
    let mut r3 = SplitMix64::new(0);
    let full: Vec<u64> = (0..16).map(|_| r3.next_u64()).collect();
    assert_eq!(first, full[0..8]);
    assert_eq!(second, full[8..16]);
}

#[test]
fn dh_07_projection_twice_equal() {
    let w = gh03_world();
    let a = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
    let b = postcard::to_allocvec(&w.logical_state_projection()).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.len(), 52, "GH-03 projection 必须 52 字节");
}
