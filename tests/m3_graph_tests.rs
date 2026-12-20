//! M3 提交历史多车道分支拓扑单元测试、万级提交布局性能回归与真实仓库验证。

use std::path::Path;
use std::time::{Duration, Instant};

use projects_mgr::git::{
    CommitSummary, GitRefBadge, HistoryFilter, RefKind, build_commit_graph, get_commit_detail,
    get_commit_history,
};

fn mk_commit(hash: &str, parents: &[&str], refs: Vec<GitRefBadge>) -> CommitSummary {
    CommitSummary {
        hash: hash.to_string(),
        short_hash: hash.chars().take(7).collect(),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        author_name: "Dev".to_string(),
        author_email: "dev@example.com".to_string(),
        author_timestamp: 1_700_000_000,
        rel_date: "1 分钟前".to_string(),
        refs,
        subject: format!("commit {hash}"),
    }
}

#[test]
fn graph_handles_empty_root_linear_lantern_and_octopus_merges() {
    // 1. 空仓库
    assert!(build_commit_graph(Vec::new(), None).is_empty());

    // 2. 单根提交
    let root_only = build_commit_graph(vec![mk_commit("aaaa111", &[], vec![])], Some("aaaa111"));
    assert_eq!(root_only.len(), 1);
    assert!(root_only[0].is_root);
    assert!(root_only[0].is_head);
    assert_eq!(root_only[0].lane, 0);

    // 3. 标准 --no-ff 灯笼合并 + 三亲八爪鱼合并
    // 拓扑（新 -> 旧）：
    //   m_octo (parents: m_lantern, side_b, side_c) [HEAD]
    //   side_c (parent: base)
    //   side_b (parent: base)
    //   m_lantern (parents: main_1, feat_2)
    //   feat_2 (parent: feat_1)
    //   feat_1 (parent: base)
    //   main_1 (parent: base)
    //   base   (root)
    let commits = vec![
        mk_commit(
            "m_octo",
            &["m_lantern", "side_b", "side_c"],
            vec![GitRefBadge {
                name: "main".to_string(),
                kind: RefKind::LocalBranch,
                is_current: true,
            }],
        ),
        mk_commit("side_c", &["base"], vec![]),
        mk_commit("side_b", &["base"], vec![]),
        mk_commit("m_lantern", &["main_1", "feat_2"], vec![]),
        mk_commit("feat_2", &["feat_1"], vec![]),
        mk_commit("feat_1", &["base"], vec![]),
        mk_commit("main_1", &["base"], vec![]),
        mk_commit("base", &[], vec![]),
    ];

    let rows = build_commit_graph(commits, Some("m_octo"));
    assert_eq!(rows.len(), 8);
    assert!(rows[0].is_head);
    assert!(rows[0].is_merge);
    assert_eq!(rows[0].color_idx, 0);
    // 八爪鱼合并向下发出 3 条连线（第一父 + 2 个次父）
    assert_eq!(rows[0].bottom_edges.len(), 3);

    // 灯笼合并同样被准确标记为 merge 且所有祖先均为 HEAD 可达
    assert!(rows[3].is_merge);
    assert!(rows.iter().all(|r| r.is_head_ancestor));
    assert!(rows[7].is_root);
    // 所有边列号均不越界
    for r in &rows {
        assert!(r.lanes_count >= 1 && r.lanes_count <= 9);
        assert!(r.lane < 9);
    }
}

#[test]
fn graph_layout_10k_commits_stays_fast() {
    let total = 10_000usize;
    let mut commits = Vec::with_capacity(total);
    for i in (0..total).rev() {
        let hash = format!("c{i:06}");
        let parents = if i == 0 {
            Vec::new()
        } else if i % 50 == 0 && i >= 3 {
            // 每 50 个提交制造一次双亲灯笼合并
            vec![format!("c{:06}", i - 1), format!("c{:06}", i - 2)]
        } else {
            vec![format!("c{:06}", i - 1)]
        };
        commits.push(CommitSummary {
            hash: hash.clone(),
            short_hash: hash,
            parents,
            author_name: "Bench".to_string(),
            author_email: "bench@example.com".to_string(),
            author_timestamp: 1_700_000_000 + i as i64,
            rel_date: "刚刚".to_string(),
            refs: Vec::new(),
            subject: format!("perf commit #{i}"),
        });
    }

    let start = Instant::now();
    let rows = build_commit_graph(commits, Some("c009999"));
    let elapsed = start.elapsed();

    assert_eq!(rows.len(), total);
    assert!(
        elapsed < Duration::from_millis(400),
        "10k commit graph layout took {elapsed:?}, expected < 400ms"
    );
}

#[test]
fn real_projects_mgr_repo_history_parses_lantern_merges_and_details() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let filter = HistoryFilter {
        limit: 50,
        ..Default::default()
    };
    let (commits, _has_more) = get_commit_history(repo_root, &filter).unwrap();
    assert!(commits.len() >= 10, "expected >= 10 commits in projects-mgr");

    let rows = build_commit_graph(commits.clone(), Some(&commits[0].hash));
    assert_eq!(rows.len(), commits.len());
    // projects-mgr 仓库本身包含来自步骤 1、2、3.1 的多笔 --no-ff 灯笼合并提交
    assert!(
        rows.iter().any(|r| r.is_merge),
        "expected at least one --no-ff merge commit in projects-mgr history"
    );

    let detail = get_commit_detail(repo_root, &commits[0].hash).unwrap();
    assert_eq!(detail.hash, commits[0].hash);
    assert!(!detail.subject.is_empty());
    assert!(!detail.files.is_empty());
}
