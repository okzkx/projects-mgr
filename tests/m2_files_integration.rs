//! M2 文件管理与多格式预览专题端到端集成测试与真实仓库亚秒级检索性能回归。

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use projects_mgr::files::{
    ContentSearchError, ContentSearchOptions, EditableLinesBuffer, FilePreviewKind,
    MAX_FULL_TEXT_BYTES, ProjectFileIndex, SaveOutcome, assert_inside_root, collect_git_badge_map,
    create_workspace_entry, load_file_for_preview, rename_workspace_entry,
    save_file_with_mtime_check, search_workspace_content,
};
use tempfile::tempdir;

#[test]
fn m2_end_to_end_files_preview_edit_and_search() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // 初始化真实临时 Git 仓库
    let run_git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .expect("git command should run");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run_git(&["init"]);
    run_git(&["config", "user.email", "tester@example.com"]);
    run_git(&["config", "user.name", "Tester"]);

    fs::write(root.join(".gitignore"), "ignored_cache/\n*.tmp\n").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join(".agents/steps")).unwrap();
    fs::create_dir_all(root.join("node_modules/fake")).unwrap();
    fs::create_dir_all(root.join("ignored_cache")).unwrap();

    fs::write(
        root.join("src/main.rs"),
        "fn main() {\n    // 温润米黄色工作台\n    let target = 42;\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/guide.md"),
        "---\ntitle: 使用手册\n---\n\n# 指南\n\n- [x] 文件预览\n",
    )
    .unwrap();
    fs::write(root.join("docs/data.csv"), "name,score\nalpha,98\nbeta,87\n").unwrap();
    fs::write(root.join(".agents/steps/roadmap.md"), "# 步骤路线图\n").unwrap();
    fs::write(root.join("node_modules/fake/index.js"), "const target = 1;\n").unwrap();
    fs::write(root.join("ignored_cache/temp.txt"), "target ignored\n").unwrap();
    fs::write(root.join("binary.dat"), b"target\0\x01\x02\x03").unwrap();

    // 超过 2 MiB 的大文本用于截断保护测试
    let large_text = "a".repeat((MAX_FULL_TEXT_BYTES as usize) + 4096);
    fs::write(root.join("huge.log"), large_text).unwrap();

    run_git(&["add", "src/main.rs", "docs/guide.md", ".gitignore"]);
    run_git(&["commit", "-m", "init"]);

    // 1. 安全新建、重命名与越界防御
    let created = create_workspace_entry(root, "src", "draft.rs", false).unwrap();
    assert!(created.ends_with("draft.rs"));
    let renamed = rename_workspace_entry(root, "src/draft.rs", "helper.rs").unwrap();
    assert!(renamed.ends_with("helper.rs"));
    assert!(assert_inside_root(root, "../outside.txt").is_err());

    // 2. Git 角标冒泡到父目录
    let badges = collect_git_badge_map(root);
    assert!(badges.status_for("src/helper.rs", false).is_some());
    assert!(badges.status_for("src", true).is_some());

    // 3. 多格式预览分类与安全分流
    let code_loaded = load_file_for_preview(root, "src/main.rs").unwrap();
    assert_eq!(code_loaded.kind, FilePreviewKind::CodeOrText);
    assert!(!code_loaded.truncated);

    let md_loaded = load_file_for_preview(root, "docs/guide.md").unwrap();
    assert_eq!(md_loaded.kind, FilePreviewKind::Markdown);

    let csv_loaded = load_file_for_preview(root, "docs/data.csv").unwrap();
    assert_eq!(csv_loaded.kind, FilePreviewKind::CsvTable);

    let bin_loaded = load_file_for_preview(root, "binary.dat").unwrap();
    assert_eq!(bin_loaded.kind, FilePreviewKind::Binary);
    assert!(bin_loaded.text_content.is_none());

    let huge_loaded = load_file_for_preview(root, "huge.log").unwrap();
    assert_eq!(huge_loaded.kind, FilePreviewKind::TooLargeText);
    assert!(huge_loaded.truncated);

    // 4. 在线编辑 + 外部 mtime 冲突防护 + 正常保存
    let mut buf = EditableLinesBuffer::from_text(code_loaded.text_content.as_deref().unwrap());
    assert!(buf.update_line(2, "    let target = 99;".to_string()));
    let next_content = buf.to_text();

    // 模拟外部修改（至少等待 20ms 保证文件系统时间戳变化）
    std::thread::sleep(Duration::from_millis(25));
    fs::write(root.join("src/main.rs"), "fn main() { /* external */ }\n").unwrap();
    let conflict = save_file_with_mtime_check(
        root,
        "src/main.rs",
        &next_content,
        code_loaded.mtime_ms,
        false,
    )
    .unwrap();
    assert!(matches!(conflict, SaveOutcome::Conflict { .. }));

    // 强制覆盖保存后磁盘内容一致
    let saved = save_file_with_mtime_check(
        root,
        "src/main.rs",
        &next_content,
        code_loaded.mtime_ms,
        true,
    )
    .unwrap();
    assert!(matches!(saved, SaveOutcome::Saved { .. }));
    assert!(
        fs::read_to_string(root.join("src/main.rs"))
            .unwrap()
            .contains("target = 99")
    );

    // 5. 文件索引跳过噪声与 .gitignore，保留 .agents/steps
    let index = ProjectFileIndex::build(root, None).unwrap();
    let indexed_paths: Vec<&str> = index.entries().iter().map(|e| e.rel_path.as_str()).collect();
    assert!(indexed_paths.contains(&"src/main.rs"));
    assert!(indexed_paths.contains(&".agents/steps/roadmap.md"));
    assert!(!indexed_paths.iter().any(|p| p.contains("node_modules")));
    assert!(!indexed_paths.iter().any(|p| p.contains("ignored_cache")));

    // 6. 模糊搜索与并发全文检索（中文、区分大小写、正则、非法正则与取消）
    let fuzzy = index.fuzzy_search("guide", 10);
    assert_eq!(fuzzy[0].rel_path, "docs/guide.md");

    let zh = search_workspace_content(
        root,
        Some(index.entries()),
        &ContentSearchOptions::new("米黄色工作台"),
        None,
    )
    .unwrap();
    assert_eq!(zh.total_matches, 1);
    assert_eq!(zh.files[0].rel_path, "src/main.rs");
    assert_eq!(zh.files[0].matches[0].line_number, 2);

    let mut bad_re = ContentSearchOptions::new("(unclosed");
    bad_re.use_regex = true;
    assert!(matches!(
        search_workspace_content(root, Some(index.entries()), &bad_re, None),
        Err(ContentSearchError::InvalidRegex(_))
    ));

    let cancel = Arc::new(AtomicBool::new(true));
    let cancelled = search_workspace_content(
        root,
        Some(index.entries()),
        &ContentSearchOptions::new("target"),
        Some(&cancel),
    )
    .unwrap();
    assert!(cancelled.cancelled);
}

#[test]
fn m2_real_repo_search_subsecond_benchmark() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let start = Instant::now();

    let index = ProjectFileIndex::build(repo_root, None).unwrap();
    assert!(index.len() >= 25, "real repo should index >= 25 files");
    assert!(
        index
            .entries()
            .iter()
            .any(|e| e.rel_path == ".agents/steps/学习目标实现步骤.md"),
        "real repo index must retain .agents/steps docs"
    );
    assert!(
        !index.entries().iter().any(|e| e.rel_path.starts_with("target/")),
        "real repo index must skip target/"
    );

    let fuzzy = index.fuzzy_search("theme", 20);
    assert!(!fuzzy.is_empty());
    assert_eq!(fuzzy[0].rel_path, "src/model/theme.rs");

    let content = search_workspace_content(
        repo_root,
        Some(index.entries()),
        &ContentSearchOptions::new("ThemePalette"),
        None,
    )
    .unwrap();
    assert!(content.total_matches >= 5);
    assert!(content.files.iter().any(|f| f.rel_path == "src/model/theme.rs"));

    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(1000),
        "real repo index + fuzzy + full-text search took {elapsed:?}, expected < 1s"
    );
}
