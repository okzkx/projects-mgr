//! 里程碑 M1 端到端集成测试：串联两层扫描、旧插件导入、原子持久化、并发摘要探测、侧栏筛选排序与窗口边界兜底。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use projects_mgr::cli::CliOptions;
use projects_mgr::model::{
    ActiveTopic, ProjectEntry, SidebarFilter, SidebarSort, compute_parent_hints,
    filter_and_sort_projects, path_compare_key,
};
use projects_mgr::monitor::MonitorEngine;
use projects_mgr::storage::{
    DisplayRect, ProjectStore, UiLayoutState, UiStateStore, import_from_legacy_files,
    sanitize_window_bounds, scan_parent_directory,
};

fn init_temp_git_repo(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    for args in [
        &["init", "-b", "main"][..],
        &["config", "user.email", "m1@example.com"],
        &["config", "user.name", "M1Tester"],
    ] {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        assert!(cmd.status().unwrap().success());
    }
    fs::write(dir.join("README.md"), "# demo\n").unwrap();
    for args in [&["add", "README.md"][..], &["commit", "-m", "init"]] {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        assert!(cmd.status().unwrap().success());
    }
    // 留下一个未提交改动
    fs::write(dir.join("README.md"), "# demo changed\n").unwrap();
}

#[test]
fn m1_end_to_end_workspace_lifecycle_and_self_probe() {
    let tmp = TempDir::new().unwrap();
    let state_dir = tmp.path().join("isolated_state");
    let workspace_parent = tmp.path().join("workspace");

    // 1. 构造父目录下混合工程：Git 仓库、重名目录、历史非规范步骤目录
    let repo_a = workspace_parent.join("group-a").join("shared-name");
    let repo_b = workspace_parent.join("group-b").join("shared-name");
    init_temp_git_repo(&repo_a);
    fs::create_dir_all(repo_b.join(".agents").join("steps")).unwrap();
    fs::write(
        repo_b.join(".agents").join("steps").join("学习目标实现步骤.md"),
        "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线\ncurrent_step: 1\nnext_segment: \"1.1\"\n---\n",
    )
    .unwrap();
    let legacy_only = workspace_parent.join("legacy-proj");
    fs::create_dir_all(legacy_only.join(".agents").join("docs").join("开发步骤")).unwrap();

    // 2. 父目录两层扫描
    let scanned = scan_parent_directory(&workspace_parent, &HashSet::new()).unwrap();
    assert_eq!(scanned.len(), 3);
    let legacy_cand = scanned.iter().find(|c| c.name == "legacy-proj").unwrap();
    assert!(!legacy_cand.has_steps_dir);

    // 3. 写入模拟旧插件清单并只读导入（包含本工程自身 + repo_a）
    let self_repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let legacy_file = tmp.path().join("agy-projects-state.json");
    let legacy_payload = serde_json::json!({
        "lastRepo": self_repo.to_string_lossy(),
        "pinnedRepos": [self_repo.to_string_lossy()],
        "recentRepos": [
            { "path": self_repo.to_string_lossy(), "name": "projects-mgr", "lastOpened": 9000 },
            { "path": repo_a.to_string_lossy(), "name": "shared-name", "lastOpened": 5000 }
        ]
    });
    fs::write(&legacy_file, serde_json::to_vec_pretty(&legacy_payload).unwrap()).unwrap();

    let mut store = ProjectStore::open_in_dir(state_dir.clone()).unwrap();
    let report = import_from_legacy_files(&mut store, Some(&legacy_file), None, true).unwrap();
    assert_eq!(report.imported_count, 2);

    // 再加入 repo_b 形成重名提示，验证重名父目录计算
    store
        .upsert_entries(vec![ProjectEntry {
            path: repo_b.to_string_lossy().to_string(),
            name: "shared-name".to_string(),
            pinned: false,
            added_at: 100,
            last_opened: 100,
            note: None,
        }])
        .unwrap();
    let hints = compute_parent_hints(store.projects());
    assert_eq!(
        hints.get(&path_compare_key(&repo_a.to_string_lossy())).map(String::as_str),
        Some("group-a")
    );
    assert_eq!(
        hints.get(&path_compare_key(&repo_b.to_string_lossy())).map(String::as_str),
        Some("group-b")
    );

    // 4. 持久化重启读回 + 并发探测摘要
    let reloaded = ProjectStore::open_in_dir(state_dir.clone()).unwrap();
    assert_eq!(reloaded.projects().len(), 3);

    let engine = MonitorEngine::new();
    let paths: Vec<String> = reloaded.projects().iter().map(|p| p.path.clone()).collect();
    let summaries_vec = engine.probe_batch(&paths, true);
    let mut summary_map = HashMap::new();
    for s in summaries_vec {
        summary_map.insert(path_compare_key(&s.path), s);
    }

    let self_sum = summary_map
        .get(&path_compare_key(&self_repo.to_string_lossy()))
        .unwrap();
    assert!(self_sum.exists);
    assert!(self_sum.git.is_repo);
    assert!(self_sum.steps.has_steps_dir);
    assert_eq!(self_sum.steps.total_steps, 8);
    assert_eq!(self_sum.steps.total_segments, 26);

    // 5. 侧栏筛选排序：置顶的 projects-mgr 始终第一位，有变更筛选命中 repo_a
    let ordered = filter_and_sort_projects(
        reloaded.projects(),
        &summary_map,
        "",
        SidebarFilter::All,
        SidebarSort::StatusPriority,
    );
    assert_eq!(reloaded.projects()[ordered[0]].name, "projects-mgr");

    let dirty_only = filter_and_sort_projects(
        reloaded.projects(),
        &summary_map,
        "shared",
        SidebarFilter::DirtyGit,
        SidebarSort::Default,
    );
    assert_eq!(dirty_only.len(), 1);
    assert_eq!(
        path_compare_key(&reloaded.projects()[dirty_only[0]].path),
        path_compare_key(&repo_a.to_string_lossy())
    );

    // 6. 移除后撤销恢复
    let mut store_for_undo = reloaded;
    let snap = store_for_undo
        .remove_project(&repo_b.to_string_lossy())
        .unwrap()
        .unwrap();
    assert_eq!(store_for_undo.projects().len(), 2);
    assert!(store_for_undo.undo_remove(snap).unwrap());
    assert_eq!(store_for_undo.projects().len(), 3);

    // 7. 窗口布局持久化、越界坐标兜底与 CLI 参数联动
    let ui_store = UiStateStore::in_data_dir(&state_dir);
    let saved_layout = UiLayoutState {
        window_x: Some(3600.0),
        window_y: Some(200.0),
        window_width: 1360.0,
        window_height: 840.0,
        maximized: false,
        sidebar_collapsed: false,
        sidebar_width: 320.0,
        last_selected_project: Some(self_repo.to_string_lossy().to_string()),
        active_topic: ActiveTopic::Files,
        ..UiLayoutState::default()
    };
    ui_store.save(&saved_layout).unwrap();
    let loaded_layout = ui_store.load();
    assert_eq!(loaded_layout.active_topic, ActiveTopic::Files);

    let safe = sanitize_window_bounds(
        &loaded_layout,
        &[DisplayRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        }],
    );
    assert!(safe.centered_fallback);
    assert!(safe.x >= 0.0 && safe.x + safe.width <= 1920.0);

    let cli = CliOptions::parse_from([
        "projects-mgr",
        &self_repo.to_string_lossy(),
        "--topic",
        "steps",
        "--state-dir",
        &state_dir.to_string_lossy(),
    ]);
    assert_eq!(cli.initial_topic, Some(ActiveTopic::Steps));
    assert_eq!(cli.state_dir, Some(state_dir));
}
