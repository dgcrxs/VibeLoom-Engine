//! `vibeloom-observe`：F4 只读渲染观察者领域 crate（docs/64 §4/§5）。
//!
//! 三铁律：零状态（无全局/可变共享态）、纯函数（全 `&World`）、确定性（整数/定点、无壁钟/随机/浮点）。
//! 依赖白名单：world + geom + video + serde/postcard/sha2；禁 eval/contract/game/abi/cli、
//! 禁 JSON 序列化库、禁文件 IO 与错误库（均由契约面/CLI 承担）。
pub mod guards;
pub mod hash;
pub mod scene;
pub mod svg;
pub mod units;

pub use guards::{
    check_bound_camera_count, check_guards, check_json_size, MAX_CAMERAS, MAX_FRAMES,
    MAX_KEYFRAMES, MAX_RENDER_ITEMS, MAX_SCENE_JSON_BYTES, MAX_SVG_LINES,
};
pub use hash::{scene_hash_of, SceneProjection, SCENE_DOMAIN_SEP};
pub use scene::{
    project_scene, CameraDesc, FrameSummary, KeyframeDesc, RenderItem, RenderSettings,
    SceneDescription,
};
pub use svg::scene_svg;
pub use units::{Units, FIXED_SCALE, UNITS_LENGTH_CODE, UNITS_TIME_CODE};

pub const FORMAT_VERSION: u32 = 1;
pub const SCENE_SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vibeloom_world::{CanonStr, Edge, LeI64, LinkId, Node, NodeId, NodeType, World};

    fn p(pairs: &[(&str, i64)]) -> BTreeMap<CanonStr, LeI64> {
        pairs.iter().map(|(k, v)| (CanonStr::new(k), LeI64::new(*v))).collect()
    }

    fn p3_world() -> World {
        let mut w = World::new(3, 0);
        let specs: [(NodeType, &[(&str, i64)]); 7] = [
            (NodeType::Box, &[("x", 0), ("y", 0), ("z", 0), ("sx", 1000), ("sy", 1000), ("sz", 200)]),
            (NodeType::Actor, &[("radius", 200), ("height", 800), ("x", 500), ("y", 500), ("z", 200)]),
            (NodeType::Goal, &[("x", 300), ("y", 300), ("z", 200), ("sx", 400), ("sy", 400), ("sz", 100), ("horizon", 3)]),
            (NodeType::Camera, &[("x", 2000), ("y", 500), ("z", 1200), ("tx", 500), ("ty", 500), ("tz", 200), ("far", 4000), ("half_span", 3000)]),
            (NodeType::Keyframe, &[("t", 0), ("x", 2000), ("y", 500), ("z", 1200), ("tx", 500), ("ty", 500), ("tz", 200)]),
            (NodeType::Keyframe, &[("t", 200), ("x", 2000), ("y", 2400), ("z", 1200), ("tx", 500), ("ty", 2400), ("tz", 200)]),
            (NodeType::Compositor, &[("w", 640), ("h", 360), ("frames", 3), ("t0", 0), ("dt", 100)]),
        ];
        for (i, (kind, params)) in specs.iter().enumerate() {
            let id = NodeId::new(&format!("n{}", i + 1));
            w.nodes.insert(id.clone(), Node::new(id, *kind, p(params)));
        }
        for (lid, to) in [("l1", "n5"), ("l2", "n6"), ("l3", "n7")] {
            let id = LinkId::new(lid);
            w.nodes.get_mut(&NodeId::new(to)).unwrap().inputs.insert(
                CanonStr::new("camera"),
                id.clone(),
            );
            w.edges.insert(id.clone(), Edge {
                link_id: id,
                from_node: NodeId::new("n4"),
                from_port: CanonStr::new("out"),
                to_node: NodeId::new(to),
                to_port: CanonStr::new("camera"),
            });
        }
        w.tick = vibeloom_world::LeU64::new(2);
        w.recompute_hash();
        w
    }

    #[test]
    fn fv_f4_01_domain_sep_lock() {
        assert_eq!(SCENE_DOMAIN_SEP.len(), 17);
        // 17B 字面量 b"VIBELOOM_SCENE_V1" 的真实 hex（docs/64/65 所附 hex 漏 'E'=45，系笔误）
        assert_eq!(
            SCENE_DOMAIN_SEP.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "564942454c4f4f4d5f5343454e455f5631"
        );
        assert_ne!(SCENE_DOMAIN_SEP, vibeloom_world::DOMAIN_SEP);
    }

    #[test]
    fn fv_f4_scene_projection_and_determinism() {
        let w = p3_world();
        let h_before = w.hash();
        let s1 = project_scene(&w, Some(&NodeId::new("n7")), Some(0)).unwrap();
        let s2 = project_scene(&w, Some(&NodeId::new("n7")), Some(0)).unwrap();
        assert_eq!(s1, s2);
        assert_eq!(w.hash(), h_before); // 只读零写
        assert_eq!(s1.source_hash, h_before.to_hex());
        assert_eq!(s1.scene_hash, scene_hash_of(&s1).unwrap().to_hex());
        assert_eq!(s1.render_items.len(), 1);
        assert_eq!(s1.render_items[0].aabb, [0, 0, 0, 1000, 1000, 200]);
        assert_eq!(s1.camera.as_ref().unwrap().node_id, "n4");
        assert_eq!(s1.keyframes.len(), 2);
        assert_eq!(s1.frame_summary.as_ref().unwrap().visible, vec!["n1".to_string()]);
        // 四域互斥
        let fs = s1.frame_summary.as_ref().unwrap();
        assert_ne!(s1.scene_hash, s1.source_hash);
        assert_ne!(s1.scene_hash, fs.frame_hash);
        assert_ne!(s1.scene_hash, fs.seq_hash);
        // FV-F4-09：render_settings 不进 scene_hash
        let mut s3 = s1.clone();
        s3.render_settings = Some(RenderSettings { backend_hint: "custom".into(), background: [1, 2, 3] });
        assert_eq!(scene_hash_of(&s3).unwrap(), scene_hash_of(&s1).unwrap());
        let mut s4 = s1.clone();
        s4.render_settings = None;
        assert_eq!(scene_hash_of(&s4).unwrap(), scene_hash_of(&s1).unwrap());
        // SVG 确定性
        let svg1 = scene_svg(&s1).unwrap();
        let svg2 = scene_svg(&s2).unwrap();
        assert_eq!(svg1, svg2);
        assert!(svg1.ends_with('\n') && !svg1.ends_with("\n\n"));
        assert_eq!(svg1.matches("<line ").count(), 12);
    }

    #[test]
    fn fv_f4_frame_summary_cross_check() {
        let w = p3_world();
        let expected = [
            (0, "0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c"),
            (100, "0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae"),
            (200, "0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5"),
        ];
        for (t, gh) in expected {
            let s = project_scene(&w, Some(&NodeId::new("n7")), Some(t)).unwrap();
            let fs = s.frame_summary.unwrap();
            assert_eq!(fs.frame_hash, gh, "t={t}");
            assert_eq!(fs.seq_hash, "0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee");
        }
        let s250 = project_scene(&w, Some(&NodeId::new("n7")), Some(250)).unwrap();
        assert!(s250.frame_summary.unwrap().visible.is_empty());
    }

    #[test]
    fn fv_f4_empty_truth_and_errors() {
        let w = p3_world();
        let s = project_scene(&w, None, None).unwrap();
        assert!(s.frame_summary.is_none());
        assert_eq!(s.camera.as_ref().unwrap().node_id, "n4");
        assert_eq!(s.keyframes.len(), 2);
        assert_eq!(project_scene(&w, None, Some(0)).unwrap_err(), vibeloom_world::VlimoError::ParamType);
        assert_eq!(project_scene(&w, Some(&NodeId::new("n7")), Some(-1)).unwrap_err(), vibeloom_world::VlimoError::ParamType);
        assert_eq!(project_scene(&w, Some(&NodeId::new("nX")), None).unwrap_err(), vibeloom_world::VlimoError::NodeNotFound);
        assert_eq!(project_scene(&w, Some(&NodeId::new("n1")), None).unwrap_err(), vibeloom_world::VlimoError::ParamType);

        let empty = World::new(1, 0);
        let se = project_scene(&empty, None, None).unwrap();
        assert!(se.render_items.is_empty() && se.camera.is_none() && se.keyframes.is_empty() && se.frame_summary.is_none());
        assert!(scene_svg(&se).unwrap().contains("viewBox=\"0 0 1000 1000\""));
    }
}
