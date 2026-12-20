//! M5 三大专题有机联动与全局指挥台全链路集成测试：
//! 覆盖统一导航历史栈、步骤↔Git 真实仓库双向追踪、步骤↔文件行号解析与反跳看板、命令面板与跨专题聚合检索。

use std::path::Path;

use projects_mgr::files::{ProjectFileIndex, parse_code_location_ref};
use projects_mgr::git::{build_commit_graph, build_step_git_tracker, get_commit_history, HistoryFilter};
use projects_mgr::model::{ActiveTopic, ProjectEntry};
use projects_mgr::navigation::{
    NavigationHistory, NavigationTarget, resolve_steps_target_from_rel_path,
};
use projects_mgr::steps::parse_steps_workspace;
use projects_mgr::ui::command_palette::{
    PaletteAction, build_command_palette_entries, build_cross_topic_entries,
};
use projects_mgr::ui::steps_pane::StepsSubTab;

#[test]
fn m5_six_bidirectional_links_and_navigation_history_end_to_end() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_str = repo_root.to_string_lossy().to_string();

    // 1. 解析本仓库自身 `.agents/steps` 与步骤↔Git 双向追踪
    let steps = parse_steps_workspace(repo_root);
    assert!(steps.has_steps_dir);
    let tracker = build_step_git_tracker(repo_root, &steps);
    assert!(tracker.is_git_repo);
    // 历史上已合并大量 N.M.K 小步提交（如 4.1.1、5.1.1 等），必须准确建立双向索引
    assert!(
        !tracker.task_commits.is_empty(),
        "projects-mgr 真实仓库应识别出多笔 N.M.K 小步提交"
    );
    assert!(
        !tracker.commit_badges.is_empty(),
        "projects-mgr 真实仓库提交图谱应附带反向步骤徽章"
    );

    // 2. 步骤↔文件：源码落点解析与越界防卫 + `.agents/steps` 文件反推步骤看板定位
    assert_eq!(
        parse_code_location_ref("src/navigation.rs:12", repo_root),
        Some(("src/navigation.rs".to_string(), Some(12)))
    );
    assert_eq!(
        parse_code_location_ref("src/lib.rs#L1-L10", repo_root),
        Some(("src/lib.rs".to_string(), Some(1)))
    );
    assert_eq!(parse_code_location_ref("../../Windows/win.ini:1", repo_root), None);

    let step5_seg1_readme =
        ".agents/steps/5-三大专题有机联动与全局指挥台/5.1-统一导航栈与步骤Git双向关联/README.md";
    assert_eq!(
        resolve_steps_target_from_rel_path(&repo_str, step5_seg1_readme, &steps),
        Some(NavigationTarget::StepSegment {
            project_path: repo_str.clone(),
            step_id: 5,
            segment_id: Some("5.1".to_string()),
            highlight_task: None,
        })
    );
    assert_eq!(
        resolve_steps_target_from_rel_path(
            &repo_str,
            ".agents/steps/待修复清单/待修复清单.md",
            &steps
        ),
        Some(NavigationTarget::StepRegistry {
            project_path: repo_str.clone(),
            sub_tab: StepsSubTab::Fixes,
        })
    );
    assert_eq!(
        resolve_steps_target_from_rel_path(
            &repo_str,
            ".agents/steps/外置拓展需求/外置拓展需求.md",
            &steps
        ),
        Some(NavigationTarget::StepRegistry {
            project_path: repo_str.clone(),
            sub_tab: StepsSubTab::Extensions,
        })
    );

    // 3. 串联全部 6 条双向跳转进入统一导航栈并验证 Alt+← / Alt+→ 全程状态一致
    let mut nav = NavigationHistory::default();
    let seq = vec![
        NavigationTarget::Overview,
        NavigationTarget::StepSegment {
            project_path: repo_str.clone(),
            step_id: 5,
            segment_id: Some("5.1".to_string()),
            highlight_task: Some("5.1.1".to_string()),
        },
        NavigationTarget::GitCommit {
            project_path: repo_str.clone(),
            oid: tracker
                .task_commits
                .values()
                .next()
                .and_then(|v| v.first())
                .map(|c| c.oid.clone()),
            branch_filter: None,
            file_filter: None,
        },
        NavigationTarget::FileLocation {
            project_path: repo_str.clone(),
            rel_path: "src/navigation.rs".to_string(),
            line: Some(12),
            open_in_split: true,
        },
        NavigationTarget::GitChangeFile {
            project_path: repo_str.clone(),
            rel_path: "src/navigation.rs".to_string(),
        },
        NavigationTarget::ProjectTopic {
            project_path: repo_str.clone(),
            topic: ActiveTopic::Steps,
        },
    ];
    for t in &seq {
        nav.push(t.clone());
    }
    assert_eq!(nav.len(), 6);
    for expected in seq.iter().rev().skip(1) {
        assert_eq!(nav.back().as_ref(), Some(expected));
    }
    assert!(!nav.can_go_back());
    assert_eq!(nav.forward().as_ref(), Some(&seq[1]));

    // 4. 命令面板与跨专题聚合检索（整合真实文件索引 + 真实 Git 提交 + 真实步骤）
    let projects = vec![ProjectEntry {
        path: repo_str.clone(),
        name: "projects-mgr".to_string(),
        pinned: true,
        added_at: 0,
        last_opened: 0,
        note: None,
    }];
    let cmd_hits = build_command_palette_entries("分屏", &projects, Some(&repo_str));
    assert!(
        cmd_hits
            .iter()
            .any(|e| e.action == PaletteAction::ToggleSplitFiles),
        "命令面板应命中分屏对照动作"
    );

    let file_index = ProjectFileIndex::build(repo_root, None).unwrap();
    let (commits, _has_more) = get_commit_history(repo_root, &HistoryFilter::default()).unwrap();
    let rows = build_commit_graph(commits, None);

    let cross_hits = build_cross_topic_entries(
        "navigation",
        &projects,
        Some(&repo_str),
        &steps,
        Some(&file_index),
        &rows,
    );
    assert!(
        cross_hits.iter().any(|h| h.category == "工程文件"),
        "跨专题检索应命中 src/navigation.rs 文件"
    );
}
