//! M3 Git 管理专题全流程端到端集成测试（基于本地临时裸远端 + 克隆仓库，覆盖变更、Diff、分支、Stash、Fetch/Push 与全量/部分 Merge Chain）。

use std::fs;

use projects_mgr::git::{
    FetchRepoResult, HistoryFilter, MergeChainExecuteRequest, MergeMode, checkout_branch,
    create_branch, create_commit, delete_branch_safe, discard_tracked_files,
    discard_untracked_files, execute_merge_chain, fetch_repo, get_commit_history,
    get_working_file_diff, get_working_status, list_branches, list_stashes, preview_merge_chain,
    push_branch_safe, run_git_text, stage_all, stage_files, stash_apply, stash_drop, stash_pop,
    stash_save, unstage_files,
};
use tempfile::tempdir;

#[test]
fn m3_end_to_end_git_workbench_branches_stash_sync_and_merge_chain() {
    let base_dir = tempdir().unwrap();
    let remote_dir = base_dir.path().join("remote.git");
    let work_dir = base_dir.path().join("work");
    fs::create_dir_all(&remote_dir).unwrap();
    fs::create_dir_all(&work_dir).unwrap();

    // 1. 初始化本地裸远端与工作仓库
    run_git_text(&remote_dir, &["init", "--bare"], false).unwrap();
    run_git_text(&work_dir, &["init", "-b", "main"], false).unwrap();
    run_git_text(&work_dir, &["config", "user.email", "tester@example.com"], false).unwrap();
    run_git_text(&work_dir, &["config", "user.name", "Tester"], false).unwrap();
    let remote_str = remote_dir.to_string_lossy().to_string();
    run_git_text(&work_dir, &["remote", "add", "origin", &remote_str], false).unwrap();

    fs::write(work_dir.join("README.md"), "# 项目主干\n第一行说明\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "chore: 初始化主干仓库", false).unwrap();

    // 首次安全 Push 自动设置上游，随后 Fetch 应成功
    let push_msg = push_branch_safe(&work_dir).unwrap();
    assert!(push_msg.contains("main"));
    assert_eq!(fetch_repo(&work_dir), FetchRepoResult::Fetched);

    // 2. 变更、词级 Diff、暂存/取消暂存、放弃与 Amend
    fs::write(work_dir.join("README.md"), "# 项目主干\n升级后的第二行说明\n").unwrap();
    fs::write(work_dir.join("temp_untracked.txt"), "discard me\n").unwrap();

    let diff = get_working_file_diff(&work_dir, "README.md", false, false, false).unwrap();
    assert_eq!(diff.additions, 1);
    assert_eq!(diff.deletions, 1);
    assert!(!diff.hunks[0].split_rows.is_empty());

    stage_files(&work_dir, &["README.md".to_string()]).unwrap();
    unstage_files(&work_dir, &["README.md".to_string()]).unwrap();
    discard_tracked_files(&work_dir, &["README.md".to_string()]).unwrap();
    discard_untracked_files(&work_dir, &["temp_untracked.txt".to_string()]).unwrap();
    assert!(!work_dir.join("temp_untracked.txt").exists());
    assert_eq!(get_working_status(&work_dir).unwrap().total_changes(), 0);

    // 3. Stash 存/应用/弹出/删除
    fs::write(work_dir.join("stash_demo.txt"), "临时改动\n").unwrap();
    stash_save(&work_dir, "保存中文临时改动", true).unwrap();
    assert_eq!(list_stashes(&work_dir).unwrap().len(), 1);
    assert!(!work_dir.join("stash_demo.txt").exists());

    stash_apply(&work_dir, 0).unwrap();
    assert!(work_dir.join("stash_demo.txt").exists());
    discard_untracked_files(&work_dir, &["stash_demo.txt".to_string()]).unwrap();
    stash_pop(&work_dir, 0).unwrap();
    assert!(work_dir.join("stash_demo.txt").exists());
    assert!(list_stashes(&work_dir).unwrap().is_empty());

    // 再存一条验证 Drop
    stash_save(&work_dir, "待删暂存", true).unwrap();
    stash_drop(&work_dir, 0).unwrap();
    assert!(list_stashes(&work_dir).unwrap().is_empty());

    // 4. 分支新建、安全删除保护（未合入必须拒绝 -d）与全分支 --no-ff 灯笼 Merge Chain
    create_branch(&work_dir, "feat/full-lantern", true).unwrap();
    fs::write(work_dir.join("feature_a.txt"), "功能 A\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "feat: 实现功能 A", false).unwrap();

    fs::write(work_dir.join("feature_b.txt"), "功能 B\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "feat: 实现功能 B", false).unwrap();

    // 切回 main 尝试安全删除未合入分支，必须失败保护代码
    checkout_branch(&work_dir, "main", false).unwrap();
    assert!(delete_branch_safe(&work_dir, "feat/full-lantern").is_err());

    // 切回 feat/full-lantern 并执行全分支 --no-ff 灯笼合并回 main（并安全删源分支 + 推送）
    checkout_branch(&work_dir, "feat/full-lantern", false).unwrap();
    let preview_full = preview_merge_chain(&work_dir, None, None, None).unwrap();
    assert_eq!(preview_full.source_branch, "feat/full-lantern");
    assert_eq!(preview_full.detected_base, "main");
    assert_eq!(preview_full.commits_to_merge.len(), 2);
    assert!(preview_full.potential_conflict_files.is_empty());

    let out_full = execute_merge_chain(
        &work_dir,
        &MergeChainExecuteRequest {
            source_branch: "feat/full-lantern".to_string(),
            target_base: "main".to_string(),
            cutoff_commit: None,
            merge_mode: MergeMode::NoFfLantern,
            merge_message: "feat(lantern): 灯笼合入功能 A 与 B".to_string(),
            delete_source_branch: true,
            push_target: true,
            auto_stash_dirty: true,
        },
    )
    .unwrap();
    assert!(out_full.deleted_source);
    assert!(out_full.pushed_target);
    assert!(!list_branches(&work_dir).unwrap().iter().any(|b| b.name == "feat/full-lantern"));

    // 核实 main 顶部是一笔双亲 --no-ff 灯笼合并提交
    let (hist_after_full, _) = get_commit_history(
        &work_dir,
        &HistoryFilter {
            branch: Some("main".to_string()),
            limit: 10,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(hist_after_full[0].parents.len(), 2);
    assert!(hist_after_full[0].subject.contains("灯笼合入功能 A 与 B"));

    // 5. 截止提交部分合入（Partial Cutoff Merge Chain）：3 笔提交只合入前 2 笔，第 3 笔保留在源分支变基到新端点
    create_branch(&work_dir, "feat/partial-cut", true).unwrap();
    fs::write(work_dir.join("p1.txt"), "part 1\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "feat: 部分提交 1", false).unwrap();

    fs::write(work_dir.join("p2.txt"), "part 2\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "feat: 部分提交 2（截止点）", false).unwrap();
    let cutoff_hash = run_git_text(&work_dir, &["rev-parse", "HEAD"], true)
        .unwrap()
        .trim()
        .to_string();

    fs::write(work_dir.join("p3.txt"), "part 3 remains on feature\n").unwrap();
    stage_all(&work_dir).unwrap();
    create_commit(&work_dir, "feat: 尚未合入的提交 3", false).unwrap();

    let preview_cut = preview_merge_chain(&work_dir, None, Some("main"), Some(&cutoff_hash)).unwrap();
    assert_eq!(preview_cut.commits_to_merge.len(), 2);
    assert_eq!(preview_cut.remaining_commits.len(), 1);

    let out_cut = execute_merge_chain(
        &work_dir,
        &MergeChainExecuteRequest {
            source_branch: "feat/partial-cut".to_string(),
            target_base: "main".to_string(),
            cutoff_commit: Some(cutoff_hash),
            merge_mode: MergeMode::NoFfLantern,
            merge_message: "feat(partial): 仅合入部分提交 1~2".to_string(),
            delete_source_branch: false,
            push_target: false,
            auto_stash_dirty: true,
        },
    )
    .unwrap();
    assert_eq!(out_cut.remaining_rebased, 1);

    // 验证 main 已有 p1/p2 但没有 p3
    checkout_branch(&work_dir, "main", false).unwrap();
    assert!(work_dir.join("p1.txt").exists());
    assert!(work_dir.join("p2.txt").exists());
    assert!(!work_dir.join("p3.txt").exists());

    // 验证 feat/partial-cut 完整保留 p3 且领先 main 恰好 1 笔提交
    checkout_branch(&work_dir, "feat/partial-cut", false).unwrap();
    assert!(work_dir.join("p3.txt").exists());
    let ahead_cnt = run_git_text(&work_dir, &["rev-list", "--count", "main..feat/partial-cut"], true)
        .unwrap()
        .trim()
        .parse::<usize>()
        .unwrap();
    assert_eq!(ahead_cnt, 1);
}
