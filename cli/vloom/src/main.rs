//! vloom CLI：一命令 = 一契约调用（docs/26 §5）。
mod commands;
mod output;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "vloom", version = "0.6.0", about = "VibeLoom / 织界 deterministic headless kernel CLI")]
struct Cli {
    /// World 工作区目录（缺省当前目录）
    #[arg(long, global = true, default_value = ".")]
    world: PathBuf,
    /// 结构化 JSON 输出（默认）
    #[arg(long, global = true)]
    json: bool,
    /// 人类可读排版
    #[arg(long, global = true)]
    pretty: bool,
    /// RNG 初始种子（init 生效，纳入快照）
    #[arg(long, global = true)]
    seed: Option<i64>,
    /// 覆盖命令预算上限（≤ 256）
    #[arg(long, global = true)]
    budget: Option<u32>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// 初始化空 World（默认 schema_version=5；`--schema-version 1|2|3|4` 复现旧黄金值）
    Init {
        #[arg(long = "schema-version", default_value_t = 5)]
        schema_version: u32,
    },
    /// 节点管理
    Node {
        #[command(subcommand)]
        action: NodeCmd,
    },
    /// 建立依赖连线（入队）
    Link {
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
        #[arg(long)]
        input: String,
        #[arg(long, default_value = "out")]
        from_port: String,
    },
    /// 移除依赖连线（入队）
    Unlink {
        #[arg(long)]
        link: String,
    },
    /// 查看图结构（只读）
    Graph {
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// EDIT 增量求值
    Eval {
        #[arg(long)]
        node: Option<String>,
    },
    /// SIM 推进 N tick（N∈[1,5000]，ticks×2 计入预算成本 10000）
    Step {
        #[arg(long)]
        ticks: u32,
    },
    /// 只读查询节点
    Query {
        #[arg(long)]
        kind: String,
        #[arg(long)]
        target: String,
    },
    /// 输出当前逻辑哈希（只读）
    Hash,
    /// 纯函数不变量验证（只读）
    Validate {
        #[arg(long)]
        rule: Option<String>,
    },
    /// 查看因果事件日志（只读）
    Events {
        #[arg(long, default_value_t = 0)]
        since: u64,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// 因果审计（只读）
    Audit {
        #[arg(long)]
        node: Option<String>,
        #[arg(long)]
        hash: Option<String>,
    },
    /// 快照管理
    Snapshot {
        #[command(subcommand)]
        action: SnapshotCmd,
    },
    /// 命令序列回放
    Replay {
        #[arg(long)]
        commands: PathBuf,
        #[arg(long)]
        to_hash: Option<String>,
        #[arg(long)]
        from_snapshot: Option<String>,
    },
    /// 只读帧采样（P3）：`--compositor <id> --at <t_ms>`（t >= 0）
    Frame {
        #[arg(long)]
        compositor: String,
        #[arg(long)]
        at: i64,
    },
    /// 只读序列导出（P3）：`--compositor <id> --out <file>`（原子写 + 读回校验）
    Export {
        #[arg(long)]
        compositor: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// 只读场景投影预览（F4）：`--scene-out`/`--svg-out` 原子写 + 路径守卫
    Preview {
        #[arg(long)]
        compositor: Option<String>,
        #[arg(long)]
        at: Option<i64>,
        #[arg(long)]
        scene_out: Option<String>,
        #[arg(long)]
        svg_out: Option<String>,
    },
    /// CI 确定性门禁
    Verify {
        #[arg(long)]
        scenario: String,
        #[arg(long)]
        script: Option<PathBuf>,
    },
    /// 资产账本（F5）：import / list / export / manifest
    Asset {
        #[command(subcommand)]
        action: AssetCmd,
    },
    /// 可复现创作包（F5）：export / verify / replay（verify/replay 忽略 --world）
    Bundle {
        #[command(subcommand)]
        action: BundleCmd,
    },
    /// 只读场景图投影（F6）：describe / mesh
    Scene {
        #[command(subcommand)]
        action: SceneCmd,
    },
}

#[derive(Subcommand, Debug)]
enum SceneCmd {
    /// 只读导出确定性场景图描述 JSON
    Describe {
        #[arg(long)]
        out: Option<String>,
    },
    /// 只读导出节点网格描述符摘要（零写盘）
    Mesh {
        #[arg(long)]
        node: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum AssetCmd {
    /// 导入外部资产并登记 Asset 描述符节点
    Import {
        #[arg(long)]
        file: PathBuf,
        /// 严格小写 gltf|obj|png（缺省由扩展名判定）
        #[arg(long)]
        kind: Option<String>,
    },
    /// 只读资产账本视图
    List,
    /// 只读取单资产原始字节并写出
    Export {
        #[arg(long)]
        id: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// 只读生成确定性 manifest 并写出
    Manifest {
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
enum BundleCmd {
    /// 只读导出可复现创作包
    Export {
        #[arg(long)]
        out: PathBuf,
    },
    /// 只读校验外部 bundle（完全忽略 --world，零写盘）
    Verify {
        #[arg(long)]
        bundle: PathBuf,
    },
    /// 只读隔离回放（完全忽略 --world，零写盘）
    Replay {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        expect: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum NodeCmd {
    Add {
        #[arg(long)]
        r#type: String,
        #[arg(long = "params")]
        params: Vec<String>,
    },
    List {
        #[arg(long)]
        r#type: Option<String>,
    },
    Remove {
        #[arg(long)]
        id: String,
    },
    SetParam {
        #[arg(long)]
        id: String,
        #[arg(long = "param")]
        param: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
enum SnapshotCmd {
    Save { #[arg(long)] tag: String },
    List,
    Restore { #[arg(long)] id: String },
}

fn main() {
    let cli = Cli::parse();
    let root = cli.world.as_path();
    let seed = cli.seed;
    let budget = cli.budget;
    let pretty = cli.pretty;

    match cli.command {
        Cmd::Init { schema_version } => {
            commands::init::run(root, seed.unwrap_or(0), schema_version, pretty)
        }
        Cmd::Node { action } => match action {
            NodeCmd::Add { r#type, params } => {
                commands::node::add(root, seed, budget, &r#type, &params, pretty)
            }
            NodeCmd::List { r#type } => {
                commands::node::list(root, seed, budget, r#type.as_deref(), pretty)
            }
            NodeCmd::Remove { id } => commands::node::remove(root, seed, budget, &id, pretty),
            NodeCmd::SetParam { id, param } => {
                commands::node::set_param(root, seed, budget, &id, &param, pretty)
            }
        },
        Cmd::Link { from, to, input, from_port } => {
            commands::node::link(root, seed, budget, &from, &to, &input, &from_port, pretty)
        }
        Cmd::Unlink { link } => commands::node::unlink(root, seed, budget, &link, pretty),
        Cmd::Graph { format } => commands::graph::graph(root, seed, budget, &format, pretty),
        Cmd::Eval { node } => commands::graph::eval(root, seed, budget, node.as_deref(), pretty),
        Cmd::Step { ticks } => commands::graph::step(root, seed, budget, ticks, pretty),
        Cmd::Query { kind, target } => {
            commands::graph::query(root, seed, budget, &kind, &target, pretty)
        }
        Cmd::Hash => commands::graph::hash(root, seed, budget, pretty),
        Cmd::Validate { rule } => {
            commands::node::validate(root, seed, budget, rule.as_deref(), pretty)
        }
        Cmd::Events { since, limit } => {
            commands::graph::events(root, seed, budget, since, limit, pretty)
        }
        Cmd::Audit { node, hash } => {
            commands::graph::audit(root, seed, budget, node.as_deref(), hash.as_deref(), pretty)
        }
        Cmd::Snapshot { action } => match action {
            SnapshotCmd::Save { tag } => commands::snapshot::save(root, seed, budget, &tag, pretty),
            SnapshotCmd::List => commands::snapshot::list(root, seed, budget, pretty),
            SnapshotCmd::Restore { id } => commands::snapshot::restore(root, seed, budget, &id, pretty),
        },
        Cmd::Replay { commands, to_hash, .. } => commands::snapshot::replay(
            root,
            seed,
            budget,
            &commands,
            to_hash.as_deref(),
            pretty,
        ),
        Cmd::Frame { compositor, at } => {
            commands::frame::frame_cmd(root, seed, budget, &compositor, at, pretty)
        }
        Cmd::Export { compositor, out } => {
            commands::frame::export_cmd(root, seed, budget, &compositor, &out, pretty)
        }
        Cmd::Preview { compositor, at, scene_out, svg_out } => {
            let scene_out = scene_out.as_deref().map(PathBuf::from);
            let svg_out = svg_out.as_deref().map(PathBuf::from);
            commands::preview::preview_cmd(
                root,
                seed,
                budget,
                compositor.as_deref(),
                at,
                scene_out.as_deref(),
                svg_out.as_deref(),
                pretty,
            )
        }
        Cmd::Verify { scenario, script } => commands::verify::run(
            root,
            seed,
            budget,
            &scenario,
            script.as_deref(),
            pretty,
        ),
        Cmd::Asset { action } => match action {
            AssetCmd::Import { file, kind } => {
                commands::asset::import_cmd(root, seed, budget, &file, kind.as_deref(), pretty)
            }
            AssetCmd::List => commands::asset::list_cmd(root, seed, budget, pretty),
            AssetCmd::Export { id, out } => {
                commands::asset::export_cmd(root, seed, budget, &id, &out, pretty)
            }
            AssetCmd::Manifest { out } => {
                commands::asset::manifest_cmd(root, seed, budget, &out, pretty)
            }
        },
        Cmd::Bundle { action } => match action {
            BundleCmd::Export { out } => {
                commands::bundle::export_cmd(root, seed, budget, &out, pretty)
            }
            BundleCmd::Verify { bundle } => commands::bundle::verify_cmd(&bundle, pretty),
            BundleCmd::Replay { bundle, expect } => {
                commands::bundle::replay_cmd(&bundle, expect.as_deref(), pretty)
            }
        },
        Cmd::Scene { action } => match action {
            SceneCmd::Describe { out } => {
                commands::scene::describe_cmd(root, seed, budget, out.as_deref(), pretty)
            }
            SceneCmd::Mesh { node } => {
                commands::scene::mesh_cmd(root, seed, budget, node.as_deref(), pretty)
            }
        },
    }
}
