//! M4 开发步骤引擎自举集成测试：直接解析 projects-mgr 自身 `.agents/steps` 验证 7 步 21 段 61 小步零误差，并验证严格单路径规则。

use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use projects_mgr::monitor::probe_steps_summary;
use projects_mgr::steps::{
    StepDocKind, StepsWorkspaceState, compute_steps_dir_signature, parse_steps_workspace,
};
use tempfile::tempdir;

#[test]
fn self_host_parses_projects_mgr_own_steps_accurately() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ws = parse_steps_workspace(repo_root);

    assert!(ws.has_steps_dir, "projects-mgr 必须命中 .agents/steps");
    assert_eq!(ws.steps.len(), 16, "应识别出全部 16 个大步骤");
    assert_eq!(ws.total_segments(), 45, "应识别出全部 45 个分段");
    assert_eq!(ws.total_subtasks(), 132, "应识别出全部 132 个小步任务");
    assert!(ws.signature != 0, "目录指纹签名应非零");

    // 校验每大步与每分段均能识别出对应的施工计划文档
    for step in &ws.steps {
        assert!(
            step.plan_doc().is_some(),
            "步骤 {}（{}）缺少总纲施工计划",
            step.id,
            step.title
        );
        for seg in &step.segments {
            assert!(
                seg.plan_doc().is_some(),
                "分段 {}（{}）缺少分段施工计划",
                seg.id,
                seg.title
            );
        }
    }

    // 校验外置拓展需求保留 5 条（#1/#2/#4/#5/#6）且 #3 已转正至步骤 9.1
    assert!(ws.fixes_rel_path.is_some());
    assert!(ws.extensions_rel_path.is_some());
    assert_eq!(ws.extensions.len(), 5, "外置拓展需求应包含 5 条待留项");
    let mut ext_ids: Vec<u32> = ws.extensions.iter().map(|e| e.id).collect();
    ext_ids.sort_unstable();
    assert_eq!(ext_ids, vec![1, 2, 4, 5, 6]);
    assert!(
        ws.promoted_extensions.iter().any(|p| p.id == "#3"),
        "已转正历史应记录 #3"
    );

    // 校验笔记库严禁混入任何施工计划
    assert!(
        ws.notes.iter().all(|n| n.kind != StepDocKind::Plan),
        "分类笔记库严禁包含任何施工计划文档"
    );
}

#[test]
fn strictly_rejects_legacy_steps_directories() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    fs::create_dir_all(root.join(".agents/docs/开发步骤/1-旧步")).unwrap();
    fs::write(
        root.join(".agents/docs/开发步骤/学习目标实现步骤.md"),
        "# 旧步骤\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("docs/steps")).unwrap();
    fs::write(root.join("docs/steps/ROADMAP.md"), "# 另一个旧目录\n").unwrap();
    fs::write(root.join(".agents/steps.json"), "{}").unwrap();

    let ws = parse_steps_workspace(root);
    assert!(
        !ws.has_steps_dir,
        "不含 .agents/steps 目录的项目绝不能回退识别历史路径"
    );
    assert!(ws.steps.is_empty());
}

#[test]
fn signature_changes_when_steps_markdown_is_edited() {
    let dir = tempdir().unwrap();
    let steps_dir = dir.path().join(".agents/steps");
    fs::create_dir_all(&steps_dir).unwrap();
    let file = steps_dir.join("ROADMAP.md");
    fs::write(&file, "# v1\n").unwrap();

    let sig1 = compute_steps_dir_signature(&steps_dir);
    thread::sleep(Duration::from_millis(25));
    fs::write(&file, "# v2 updated content\n").unwrap();
    let sig2 = compute_steps_dir_signature(&steps_dir);

    assert_ne!(sig1, sig2);
}

#[test]
fn state_preserves_expansion_on_same_project_and_probe_matches_strict_single_path() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ws = parse_steps_workspace(repo_root);
    let summary = probe_steps_summary(repo_root);
    assert!(summary.has_steps_dir);
    assert_eq!(summary.total_steps, 16);
    assert_eq!(summary.total_segments, 45);

    let mut state = StepsWorkspaceState::default();
    assert!(state.sync_project(Some(&repo_root.to_string_lossy())));
    state.data = ws;
    state.reconcile_selection();
    let initial_step = state.selected_step_id;
    assert!(initial_step.is_some());
    state.expanded_segments.insert("4.2".to_string());

    // 同一项目刷新不丢失已展开分段与选中步骤
    assert!(!state.sync_project(Some(&repo_root.to_string_lossy())));
    assert_eq!(state.selected_step_id, initial_step);
    assert!(state.expanded_segments.contains("4.2"));

    // 切换到另一仅含旧路径的项目：重置状态且严格不识别历史目录
    let legacy = tempdir().unwrap();
    fs::create_dir_all(legacy.path().join(".agents/docs/开发步骤")).unwrap();
    let legacy_summary = probe_steps_summary(legacy.path());
    assert!(!legacy_summary.has_steps_dir);

    assert!(state.sync_project(Some(&legacy.path().to_string_lossy())));
    assert!(state.expanded_segments.is_empty());
    assert!(state.selected_step_id.is_none());
}
