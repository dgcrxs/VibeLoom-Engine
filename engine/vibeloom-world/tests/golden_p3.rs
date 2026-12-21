//! P3 黄金值 `GH-P3-00`（空 World、`schema_version = 3`、`rng=0`、`tick=0`、`eval_mode=Edit`）
//! 双端锁定：由独立 Python 参考脚本 `scripts/gen_gh_p3.py` 按 docs/28 §0.1 口径自算，
//! 与本文件实测**逐字符一致**后回填（docs/55 §六：禁止预填、禁止改公式凑值）。
//!
//! 世界哈希公式**零改动**：`SHA256( DOMAIN_SEP(17B) ‖ schema_version:LeU32 ‖ postcard(projection) )`
//! —— `schema_version` 已在哈希前缀（版本即域），故 sv=3 与 sv=2 的空世界哈希必然不同。
use vibeloom_world::{compute_logical_hash, LogicalHash, World};

fn h(s: &str) -> LogicalHash {
    LogicalHash::from_hex(s).expect("valid hex")
}

#[test]
fn gh_p3_00_empty_world_sv3() {
    let w = World::new(3, 0);
    assert_eq!(
        compute_logical_hash(&w).unwrap(),
        h("0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274")
    );
}

/// 旧黄金值（sv=1 / sv=2）保持：由显式 `--schema-version 1|2` 复现，不因默认值升 3 而漂移。
#[test]
fn gh_01_gh_02_kept_with_explicit_schema_version() {
    assert_eq!(
        compute_logical_hash(&World::new(1, 0)).unwrap(),
        h("0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1")
    );
    assert_eq!(
        compute_logical_hash(&World::new(2, 0)).unwrap(),
        h("0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984")
    );
    // 空 World projection 长度与 sv 无关（23B，全 0）
    let p = postcard::to_allocvec(&World::new(3, 0).logical_state_projection()).unwrap();
    assert_eq!(p.len(), 23);
    assert!(p.iter().all(|&b| b == 0));
}
