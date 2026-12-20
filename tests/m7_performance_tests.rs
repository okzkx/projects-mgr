//! M7（7.2.1）高负载性能压测与内存/监听上限治理测试：
//! 1. 25 个并发监控项目探测 + 监听句柄上限 LRU 淘汰保护
//! 2. 5,000+ 文件大目录树索引构建与模糊检索响应速度
//! 3. 10,000 笔提交复杂分支图谱排布速度与车道有界性
//! 4. 有界 LRU 预览缓存严格容量上限与热点保活校验

use std::fs;
use std::time::{Duration, Instant};

use projects_mgr::files::{
    BoundedLruCache, MAX_PREVIEW_CACHE_ENTRIES, ProjectFileIndex, fuzzy_search_files,
};
use projects_mgr::git::{CommitSummary, build_commit_graph};
use projects_mgr::monitor::{MAX_WATCHED_PROJECTS, MonitorEngine, select_lru_watched_paths};
use tempfile::TempDir;

#[test]
fn m7_twenty_five_projects_concurrent_probe_and_watcher_lru_cap() {
    let root = TempDir::new().unwrap();
    let mut paths = Vec::new();
    for idx in 0..25 {
        let dir = root.path().join(format!("proj-{idx:02}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("README.md"), format!("# Project {idx}\n")).unwrap();
        if idx % 3 == 0 {
            let steps_dir = dir.join(".agents/steps");
            fs::create_dir_all(&steps_dir).unwrap();
            fs::write(
                steps_dir.join("学习目标实现步骤.md"),
                "---\nschema: agy-steps/v1\nkind: roadmap\ntitle: 测试路线\ncurrent_step: 1\n---\n",
            )
            .unwrap();
        }
        paths.push(dir.to_string_lossy().to_string());
    }

    let engine = MonitorEngine::new();
    let started = Instant::now();
    let summaries = engine.probe_batch(&paths, true);
    let elapsed = started.elapsed();

    assert_eq!(summaries.len(), 25);
    assert!(summaries.iter().all(|s| s.exists));
    let with_steps = summaries.iter().filter(|s| s.steps.has_steps_dir).count();
    assert_eq!(with_steps, 9);
    assert!(
        elapsed < Duration::from_secs(5),
        "25 projects concurrent probe took too long: {elapsed:?}"
    );

    // 验证活跃监听句柄严格受 MAX_WATCHED_PROJECTS（16）约束，且当前选中项目永远优先置顶保活
    let active_proj = paths[24].as_str();
    let selected = select_lru_watched_paths(&paths, Some(active_proj), MAX_WATCHED_PROJECTS);
    assert_eq!(selected.len(), MAX_WATCHED_PROJECTS);
    assert_eq!(selected[0], active_proj);
}

#[test]
fn m7_large_tree_5000_files_index_and_fuzzy_search_stays_fast() {
    let root = TempDir::new().unwrap();
    for dir_idx in 0..50 {
        let sub = root.path().join(format!("src/module_{dir_idx:02}"));
        fs::create_dir_all(&sub).unwrap();
        for file_idx in 0..100 {
            fs::write(
                sub.join(format!("component_{file_idx:03}.rs")),
                "pub fn tick() {}\n",
            )
            .unwrap();
        }
    }
    fs::write(
        root.path().join("src/module_42/super_target_engine.rs"),
        "pub fn launch() {}\n",
    )
    .unwrap();

    let t0 = Instant::now();
    let index = ProjectFileIndex::build(root.path(), None).unwrap();
    let index_elapsed = t0.elapsed();
    assert!(index.entries().len() >= 5001);
    assert!(
        index_elapsed < Duration::from_secs(5),
        "5000+ files index build too slow: {index_elapsed:?}"
    );

    let t1 = Instant::now();
    let hits = fuzzy_search_files(index.entries(), "super_target_engine", 10);
    let search_elapsed = t1.elapsed();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].file_name, "super_target_engine.rs");
    assert!(
        search_elapsed < Duration::from_millis(500),
        "fuzzy search on 5000+ files too slow: {search_elapsed:?}"
    );
}

#[test]
fn m7_ten_thousand_commits_graph_layout_bounded_time() {
    let mut commits = Vec::with_capacity(10_000);
    for i in 0..10_000usize {
        let hash = format!("{i:040x}");
        let short_hash = hash[..7].to_string();
        let parents = if i + 1 < 10_000 {
            if i % 50 == 0 && i + 3 < 10_000 {
                vec![format!("{:040x}", i + 1), format!("{:040x}", i + 3)]
            } else {
                vec![format!("{:040x}", i + 1)]
            }
        } else {
            Vec::new()
        };
        commits.push(CommitSummary {
            hash,
            short_hash,
            parents,
            author_name: "Bench".to_string(),
            author_email: "bench@local".to_string(),
            author_timestamp: 1_700_000_000 + i as i64,
            rel_date: "1 分钟前".to_string(),
            subject: format!("feat: synthetic commit #{i}"),
            refs: Vec::new(),
        });
    }

    let started = Instant::now();
    let rows = build_commit_graph(commits, None);
    let elapsed = started.elapsed();

    assert_eq!(rows.len(), 10_000);
    assert!(
        elapsed < Duration::from_secs(2),
        "10k commit graph layout too slow: {elapsed:?}"
    );
    let max_lanes = rows.iter().map(|r| r.lanes_count).max().unwrap_or(0);
    assert!(max_lanes <= 32, "unexpected lane explosion: {max_lanes}");
}

#[test]
fn m7_preview_lru_cache_enforces_strict_upper_bound() {
    let mut cache: BoundedLruCache<String, usize> =
        BoundedLruCache::new(MAX_PREVIEW_CACHE_ENTRIES);
    assert_eq!(cache.capacity(), 64);

    // 插入 64 项后命中第 0 项使其变为最新热点
    for i in 0..64 {
        cache.insert(format!("file-{i}.rs"), i);
    }
    assert_eq!(cache.len(), 64);
    assert_eq!(cache.get(&"file-0.rs".to_string()), Some(&0));

    // 再插入 63 项 -> 总量始终锁定 64，file-0.rs 仍保活，最早未访问的 file-1.rs 已被淘汰
    for i in 64..127 {
        cache.insert(format!("file-{i}.rs"), i);
    }
    assert_eq!(cache.len(), 64);
    assert_eq!(cache.get(&"file-0.rs".to_string()), Some(&0));
    assert_eq!(cache.get(&"file-1.rs".to_string()), None);
}
