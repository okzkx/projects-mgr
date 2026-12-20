//! 分段 2.1 工程目录树边界、重名冲突、非法文件名、Git 角标冒泡与大目录单层懒加载测速测试。

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use tempfile::TempDir;

use projects_mgr::files::{
    GitFileStatus, assert_inside_root, collect_git_badge_map, create_workspace_entry,
    list_directory, rename_workspace_entry,
};
use projects_mgr::ui::files_pane::FilesWorkspaceState;

fn run_git(dir: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(dir);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    assert!(cmd.status().unwrap().success(), "git {:?} 失败", args);
}

#[test]
fn file_tree_boundary_and_real_git_badge_bubbling() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir_all(repo.join("src").join("nested")).unwrap();

    run_git(&repo, &["init", "-b", "main"]);
    run_git(&repo, &["config", "user.email", "t@example.com"]);
    run_git(&repo, &["config", "user.name", "Tester"]);
    fs::write(repo.join("src").join("nested").join("app.rs"), "fn main() {}\n").unwrap();
    run_git(&repo, &["add", "."]);
    run_git(&repo, &["commit", "-m", "init"]);

    // 修改已跟踪文件并新增未跟踪中文文件
    fs::write(
        repo.join("src").join("nested").join("app.rs"),
        "fn main() { println!(\"hi\"); }\n",
    )
    .unwrap();
    create_workspace_entry(&repo, "src/nested", "说明文档.md", false).unwrap();

    // 非法名称、重名与路径越界全部拦截
    assert!(create_workspace_entry(&repo, "src/nested", "说明文档.md", false).is_err());
    assert!(create_workspace_entry(&repo, "src/nested", "bad*name.txt", false).is_err());
    assert!(create_workspace_entry(&repo, "../outside", "x.txt", false).is_err());
    assert!(assert_inside_root(&repo, "src/../../outside.txt").is_err());

    // 真实 Git 仓库状态角标冒泡
    let badges = collect_git_badge_map(&repo);
    assert!(badges.is_repo);
    assert_eq!(
        badges.status_for("src/nested/app.rs", false),
        Some(GitFileStatus::Modified)
    );
    assert_eq!(
        badges.status_for("src/nested/说明文档.md", false),
        Some(GitFileStatus::Untracked)
    );
    assert_eq!(badges.status_for("src/nested", true), Some(GitFileStatus::Modified));
    assert_eq!(badges.status_for("src", true), Some(GitFileStatus::Modified));

    // 重命名后不允许重名覆盖
    rename_workspace_entry(&repo, "src/nested/说明文档.md", "设计笔记.md").unwrap();
    assert!(repo.join("src").join("nested").join("设计笔记.md").is_file());
    assert!(rename_workspace_entry(&repo, "src/nested/设计笔记.md", "app.rs").is_err());
}

#[test]
fn large_directory_lazy_single_layer_stays_fast() {
    let tmp = TempDir::new().unwrap();
    let big = tmp.path().join("big_dir");
    fs::create_dir_all(&big).unwrap();
    for i in 0..300 {
        fs::write(big.join(format!("file_{i:03}.rs")), "").unwrap();
    }
    // 建一个深层子目录，未展开时不应扫描
    let deep = big.join("deep_branch").join("l2").join("l3");
    fs::create_dir_all(&deep).unwrap();
    for i in 0..100 {
        fs::write(deep.join(format!("inner_{i}.txt")), "").unwrap();
    }

    let start = Instant::now();
    let entries = list_directory(&big, "", false).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(entries.len(), 301);
    assert_eq!(entries[0].name, "deep_branch");
    assert!(entries[0].is_dir);
    assert!(
        elapsed.as_millis() < 500,
        "单层 300 项懒加载耗时过长: {:?}",
        elapsed
    );

    let mut state = FilesWorkspaceState::default();
    state.sync_project(Some(&big.to_string_lossy()));
    assert_eq!(state.flat_rows.len(), 301);
    assert!(!state.dir_cache.contains_key("deep_branch"));
}
