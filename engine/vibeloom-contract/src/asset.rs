//! F5 契约面：资产账本（AssetApi）+ 可复现创作包（BundleApi）。
//! 只读铁律：除 `AssetApi::asset_import` 外全部 `&self`；`bundle_verify`/`bundle_replay`
//! 的 impl 体内不得出现 `self.world`（`scripts/check_no_mut_world.sh` 计数断言 == 0）。
//! 本模块只产字节与回执；`--out` 落盘在 CLI 层（A-75-01）。
use crate::{CommandApi, Contract};
use sha2::{Digest, Sha256};
use std::fs;
use vibeloom_asset::{
    asset_params, bundle_file_bytes, decode_asset_ref, encode,
    hash_hex, hex64, manifest_file_bytes, manifest_hash, AssetStore, Bundle,
    BundleAsset, BundleExportBytes, BundlePreimage, BundleRenderSettings, BundleReport,
    BundleSnapshot, FormatDigest, Manifest, ManifestAsset, ManifestPreimage, ManifestReport,
    ReplayReport, ASSET_FORMAT_VERSION, ASSET_SCHEMA_VERSION, BUNDLE_SCHEMA_VERSION,
    MANIFEST_SCHEMA_VERSION,
};
use vibeloom_world::{
    encode_snapshot, decode_snapshot, txn, CmdId, CommandPayload, EventJson, EventLog,
    LogicalHash, NodeId, NodeType, SnapshotId, VlimoError, World,
};

pub use vibeloom_asset::{replay_bundle_bytes, verify_bundle_bytes, BundleFailure};

/// 资产账本面。除 `asset_import`（唯一写入入口）外全部 `&self` 只读。
pub trait AssetApi {
    /// 账本视图（只读）：已应用 Asset 节点，按 (sha256, node_id) 排序；不读 blob 内容（A-F5-13）。
    fn asset_ledger(&self) -> Result<vibeloom_asset::AssetLedger, VlimoError>;

    /// 生成确定性 manifest（只读 + 重算 format_digest；不写盘、不改 World）。
    fn asset_manifest(&self) -> Result<ManifestReport, VlimoError>;

    /// 取单个资产的字节级内容（只读；跨键校验 sha256/len；符号链接/非普通文件/缺失 → RESTORE_FAIL）。
    fn asset_export_bytes(&self, id: &NodeId) -> Result<vibeloom_asset::AssetExportBytes, VlimoError>;

    /// 【唯一 `&mut`】导入：校验 → 预算/数量预检 → 去重 → 写 blob → submit(NodeAdd)。
    fn asset_import(
        &mut self,
        req: &vibeloom_asset::AssetImportRequest,
    ) -> Result<vibeloom_asset::AssetImportReceipt, VlimoError>;
}

/// 可复现创作包面。全 `&self`；`verify`/`replay` **不读 `self.world`**（零 World 依赖）。
pub trait BundleApi {
    /// 导出（只读 World；四关 → manifest → bundle → 体量预检；不写盘，返回字节 + 报告）。
    fn bundle_export(&self) -> Result<BundleExportBytes, VlimoError>;

    /// 只读校验外部 bundle 字节（**实现体内 `self.world` 不出现**；零写、零临时文件）。
    fn bundle_verify(&self, bundle: &[u8]) -> Result<BundleReport, VlimoError>;

    /// 隔离重建比对（= verify + `World::from_payload` 内存副本；零写、零临时目录）。
    fn bundle_replay(
        &self,
        bundle: &[u8],
        expect: Option<&LogicalHash>,
    ) -> Result<ReplayReport, VlimoError>;
}

/// 资产侧 blob 级失败：携带 `blob:<0x sha256>` 定位（CLI 转 `fail_data`）。
#[derive(Clone, Debug)]
pub struct AssetBlobFailure {
    pub error: VlimoError,
    pub failed: Option<String>,
}

impl From<VlimoError> for AssetBlobFailure {
    fn from(error: VlimoError) -> Self {
        Self { error, failed: None }
    }
}

/// 从已应用 Asset 节点收集 `AssetRef`（按 `(sha256, node_id)` 升序）。
pub fn applied_asset_refs(
    world: &World,
) -> Result<Vec<vibeloom_asset::AssetRef>, VlimoError> {
    let mut refs = Vec::new();
    for (id, node) in &world.nodes {
        if node.kind == NodeType::Asset {
            refs.push(decode_asset_ref(id.clone(), &node.params)?);
        }
    }
    refs.sort_by(|a, b| a.sha256.cmp(&b.sha256).then_with(|| a.node_id.as_str().cmp(b.node_id.as_str())));
    Ok(refs)
}

/// `asset_manifest` 的核心实现（供 trait 与 CLI 共用；CLI 借 `failed` 生成 blob 级 data）。
pub fn manifest_for(
    world: &World,
    store: &AssetStore,
) -> Result<ManifestReport, AssetBlobFailure> {
    let refs = applied_asset_refs(world)?;
    let mut items: Vec<ManifestAsset> = Vec::with_capacity(refs.len());
    for r in refs {
        let locator = format!("blob:{}", hash_hex(&r.sha256));
        let bytes = store.read_blob(&r.sha256).map_err(|e| AssetBlobFailure {
            error: e,
            failed: Some(locator.clone()),
        })?;
        if bytes.len() as i64 != r.byte_len {
            return Err(AssetBlobFailure {
                error: VlimoError::HashMismatch,
                failed: Some(locator),
            });
        }
        let digest = FormatDigest::from_bytes(r.kind, &bytes).map_err(|_| AssetBlobFailure {
            error: VlimoError::SchemaInvalid,
            failed: None,
        })?;
        if digest.format() != r.kind.code_name() {
            return Err(AssetBlobFailure {
                error: VlimoError::SchemaInvalid,
                failed: None,
            });
        }
        items.push(ManifestAsset {
            node_id: r.node_id.as_str().to_string(),
            kind: r.kind.code_name().to_string(),
            sha256: hash_hex(&r.sha256),
            byte_len: r.byte_len,
            asset_schema_version: r.asset_schema_version,
            blob: format!("assets/{}", hex64(&r.sha256)),
            format_digest: digest,
        });
    }
    if items.len() > vibeloom_asset::MAX_ASSET_NODES {
        return Err(VlimoError::BudgetExceeded.into());
    }
    let source_hash = world.hash().to_hex();
    let asset_count = items.len() as u32;
    let pre = ManifestPreimage {
        format_version: ASSET_FORMAT_VERSION,
        manifest_schema_version: MANIFEST_SCHEMA_VERSION,
        world_schema_version: world.schema_version.value(),
        source_hash: &source_hash,
        asset_count,
        assets: &items,
    };
    let mh = manifest_hash(&pre)?.to_hex();
    let manifest = Manifest {
        format_version: ASSET_FORMAT_VERSION,
        manifest_schema_version: MANIFEST_SCHEMA_VERSION,
        world_schema_version: world.schema_version.value(),
        source_hash,
        asset_count,
        assets: items,
        manifest_hash: mh,
    };
    let file = manifest_file_bytes(&manifest).map_err(|_| VlimoError::BudgetExceeded)?;
    if file.len() > vibeloom_asset::MAX_MANIFEST_BYTES {
        return Err(VlimoError::BudgetExceeded.into());
    }
    let json = String::from_utf8(file[..file.len() - 1].to_vec())
        .map_err(|_| VlimoError::SchemaInvalid)?;
    Ok(ManifestReport { manifest, json })
}

impl AssetApi for Contract {
    fn asset_ledger(&self) -> Result<vibeloom_asset::AssetLedger, VlimoError> {
        let store = AssetStore::from_store(&self.store);
        let refs = applied_asset_refs(&self.world)?;
        let rows = refs
            .into_iter()
            .map(|r| vibeloom_asset::AssetLedgerRow {
                node_id: r.node_id.as_str().to_string(),
                kind: r.kind.code_name().to_string(),
                sha256: hash_hex(&r.sha256),
                byte_len: r.byte_len,
                asset_schema_version: r.asset_schema_version,
                blob_present: store.blob_present(&r.sha256, r.byte_len),
            })
            .collect::<Vec<_>>();
        Ok(vibeloom_asset::AssetLedger {
            asset_count: rows.len() as u32,
            assets: rows,
        })
    }

    fn asset_manifest(&self) -> Result<ManifestReport, VlimoError> {
        let store = AssetStore::from_store(&self.store);
        manifest_for(&self.world, &store).map_err(|f| f.error)
    }

    fn asset_export_bytes(&self, id: &NodeId) -> Result<vibeloom_asset::AssetExportBytes, VlimoError> {
        let node = self.world.nodes.get(id).ok_or(VlimoError::NodeNotFound)?;
        if node.kind != NodeType::Asset {
            return Err(VlimoError::ParamType);
        }
        let r = decode_asset_ref(id.clone(), &node.params)?;
        let store = AssetStore::from_store(&self.store);
        let bytes = store.read_blob(&r.sha256)?;
        if bytes.len() as i64 != r.byte_len {
            return Err(VlimoError::HashMismatch);
        }
        Ok(vibeloom_asset::AssetExportBytes {
            asset_id: id.as_str().to_string(),
            kind: r.kind.code_name().to_string(),
            sha256: hash_hex(&r.sha256),
            byte_len: r.byte_len,
            bytes,
        })
    }

    fn asset_import(
        &mut self,
        req: &vibeloom_asset::AssetImportRequest,
    ) -> Result<vibeloom_asset::AssetImportReceipt, VlimoError> {
        // ⑤ 读字节（带上限）+ 最小结构校验
        let md = fs::metadata(&req.file).map_err(|_| VlimoError::ParamType)?;
        if !md.is_file() {
            return Err(VlimoError::ParamType);
        }
        if md.len() > vibeloom_asset::ASSET_MAX_BYTES as u64 {
            return Err(VlimoError::BudgetExceeded);
        }
        if md.len() == 0 {
            return Err(VlimoError::SchemaInvalid);
        }
        let kind = vibeloom_asset::resolve_kind(req.kind_hint, &req.file)?;
        let bytes = fs::read(&req.file).map_err(|_| VlimoError::ParamType)?;
        if bytes.is_empty() || bytes.len() as i64 > vibeloom_asset::ASSET_MAX_BYTES {
            return Err(VlimoError::BudgetExceeded);
        }
        let digest = FormatDigest::from_bytes(kind, &bytes)?;
        let sha: [u8; 32] = Sha256::digest(&bytes).into();
        let byte_len = bytes.len() as i64;
        let params = asset_params(kind, sha, byte_len)?;
        let payload = CommandPayload::NodeAdd {
            kind: NodeType::Asset,
            params,
        };
        // ⑥ 预检（写 blob 之前）
        txn::validate_command(&self.world, &payload)?;
        self.budget.check(&self.world, 10)?;
        if applied_asset_refs(&self.world)?.len() >= vibeloom_asset::MAX_ASSET_NODES {
            return Err(VlimoError::BudgetExceeded);
        }
        // ⑦ 去重判定：四元组 (kind, sha256, byte_len, av=1) 只比已应用节点
        let existing = applied_asset_refs(&self.world)?
            .into_iter()
            .find(|r| r.kind == kind && r.sha256 == sha && r.byte_len == byte_len && r.asset_schema_version == 1);
        let store = AssetStore::from_store(&self.store);
        let assets_dir = store.assets_dir().display().to_string();
        if let Some(r) = existing {
            return Ok(vibeloom_asset::AssetImportReceipt {
                asset_id: r.node_id.as_str().to_string(),
                kind: kind.code_name().to_string(),
                sha256: hash_hex(&sha),
                byte_len,
                asset_schema_version: ASSET_SCHEMA_VERSION,
                format_digest: digest,
                deduped: true,
                cmd_id: None,
                status: "APPLIED".to_string(),
                world_hash: self.world.hash().to_hex(),
                assets_dir,
            });
        }
        // ⑧ 写 blob（原子、不覆盖；一致则幂等复用 created=false）
        let created = store.write_blob(&sha, &bytes)?;
        // ⑨ submit(NodeAdd)（唯一状态写）；失败 → 回滚本次新建 blob
        let predicted_id = self.world.peek_node_id().as_str().to_string();
        let cmd = txn::make_command(CmdId::new(""), payload, self.world.tick, 10);
        let receipt = match self.submit(cmd) {
            Ok(r) => r,
            Err(e) => {
                if created {
                    let _ = fs::remove_file(store.blob_path(&sha));
                }
                return Err(e);
            }
        };
        let status = match receipt.status {
            vibeloom_world::CommandStatus::BudgetQueued => "BUDGET_QUEUED",
            _ => "PENDING",
        };
        // ⑩ 组装 receipt
        Ok(vibeloom_asset::AssetImportReceipt {
            asset_id: predicted_id,
            kind: kind.code_name().to_string(),
            sha256: hash_hex(&sha),
            byte_len,
            asset_schema_version: ASSET_SCHEMA_VERSION,
            format_digest: digest,
            deduped: false,
            cmd_id: Some(receipt.cmd_id.as_str().to_string()),
            status: status.to_string(),
            world_hash: self.world.hash().to_hex(),
            assets_dir,
        })
    }
}

impl BundleApi for Contract {
    fn bundle_export(&self) -> Result<BundleExportBytes, VlimoError> {
        let store = AssetStore::from_store(&self.store);
        // G1 快照可加载
        let payload = self.world.to_payload(SnapshotId::new("bundle"));
        let snap_bytes = encode_snapshot(&payload)?;
        let decoded = decode_snapshot(&snap_bytes)?;
        let rebuilt = World::from_payload(&decoded)?;
        if rebuilt.hash() != self.world.hash() {
            return Err(VlimoError::RestoreFail);
        }
        // G2 事件链完整
        if EventLog::verify_chain(&self.events.events).is_some() {
            return Err(VlimoError::HashMismatch);
        }
        // G3 无 pending 命令
        if !self.world.pending_commands.is_empty() {
            return Err(VlimoError::ValidateFail);
        }
        // G4 资产齐备 + 重建 manifest
        let manifest_report = manifest_for(&self.world, &store).map_err(|f| f.error)?;
        let manifest = manifest_report.manifest;
        let mut assets: Vec<BundleAsset> = Vec::new();
        let mut seen: Vec<[u8; 32]> = Vec::new();
        for m in &manifest.assets {
            let sha = vibeloom_asset::parse_hash_hex(&m.sha256)?;
            if seen.contains(&sha) {
                continue;
            }
            seen.push(sha);
            let bytes = store.read_blob(&sha)?;
            if bytes.len() as i64 != m.byte_len {
                return Err(VlimoError::HashMismatch);
            }
            assets.push(BundleAsset {
                sha256: m.sha256.clone(),
                byte_len: m.byte_len,
                encoding: "base64".to_string(),
                data: encode(&bytes),
            });
        }
        assets.sort_by(|a, b| a.sha256.cmp(&b.sha256));
        let events: Vec<EventJson> = self.events.events.iter().map(EventJson::from).collect();
        let event_chain_head = events
            .last()
            .map(|e| e.chain_hash.clone())
            .unwrap_or_else(|| vibeloom_world::genesis_hash().to_hex());
        // 体量预检（先算不分配）
        let skeleton = Bundle {
            format_version: ASSET_FORMAT_VERSION,
            bundle_schema_version: BUNDLE_SCHEMA_VERSION,
            world_schema_version: self.world.schema_version.value(),
            snapshot: BundleSnapshot {
                format_version: vibeloom_world::FORMAT_VERSION,
                encoding: "base64".to_string(),
                data: encode(&snap_bytes),
            },
            events,
            event_chain_head,
            asset_manifest: manifest.clone(),
            assets,
            render_settings: Some(BundleRenderSettings::default_deterministic()),
            bundle_hash: vibeloom_world::genesis_hash().to_hex(),
        };
        let approx = vibeloom_asset::bundle_json(&skeleton)?.len()
            + skeleton
                .assets
                .iter()
                .map(|a| 4 * ((a.byte_len as usize + 2) / 3))
                .sum::<usize>();
        if approx > vibeloom_asset::MAX_BUNDLE_BYTES {
            return Err(VlimoError::BudgetExceeded);
        }
        let bpre = BundlePreimage {
            format_version: skeleton.format_version,
            bundle_schema_version: skeleton.bundle_schema_version,
            world_schema_version: skeleton.world_schema_version,
            snapshot: &skeleton.snapshot,
            events: &skeleton.events,
            event_chain_head: &skeleton.event_chain_head,
            asset_manifest: &skeleton.asset_manifest,
            assets: &skeleton.assets,
        };
        let bh = vibeloom_asset::bundle_hash(&bpre)?.to_hex();
        let mut bundle = skeleton;
        bundle.bundle_hash = bh.clone();
        let file = bundle_file_bytes(&bundle)?;
        if file.len() > vibeloom_asset::MAX_BUNDLE_BYTES {
            return Err(VlimoError::BudgetExceeded);
        }
        let json = String::from_utf8(file).map_err(|_| VlimoError::SchemaInvalid)?;
        Ok(BundleExportBytes {
            bundle_hash: bh,
            manifest_hash: manifest.manifest_hash,
            world_schema_version: bundle.world_schema_version,
            source_hash: manifest.source_hash,
            event_count: bundle.events.len() as u32,
            asset_count: manifest.asset_count,
            bundle_bytes: json.len() as u64,
            out: String::new(),
            format_version: bundle.format_version,
            bundle_schema_version: bundle.bundle_schema_version,
            json,
        })
    }

    fn bundle_verify(&self, bundle: &[u8]) -> Result<BundleReport, VlimoError> {
        verify_bundle_bytes(bundle).map_err(|f| f.error)
    }

    fn bundle_replay(
        &self,
        bundle: &[u8],
        expect: Option<&LogicalHash>,
    ) -> Result<ReplayReport, VlimoError> {
        replay_bundle_bytes(bundle, expect).map_err(|f| f.error)
    }
}
