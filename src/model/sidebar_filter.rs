//! 左侧多项目监控侧栏的筛选、排序与状态统计纯逻辑模块。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{ProjectEntry, ProjectSummary, path_compare_key};

/// 侧栏状态筛选胶囊
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarFilter {
    #[default]
    All,
    ActiveSteps,
    DirtyGit,
    SyncPending,
    HasFixes,
    HasSteps,
}

impl SidebarFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::ActiveSteps,
        Self::DirtyGit,
        Self::SyncPending,
        Self::HasFixes,
        Self::HasSteps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::ActiveSteps => "进行中",
            Self::DirtyGit => "有变更",
            Self::SyncPending => "待同步",
            Self::HasFixes => "有修复",
            Self::HasSteps => "有步骤",
        }
    }

    pub fn matches(self, summary: Option<&ProjectSummary>) -> bool {
        match self {
            Self::All => true,
            Self::ActiveSteps => summary.is_some_and(|s| s.exists && s.steps.is_in_progress()),
            Self::DirtyGit => summary.is_some_and(|s| s.exists && s.git.is_repo && s.git.is_dirty()),
            Self::SyncPending => {
                summary.is_some_and(|s| s.exists && s.git.is_repo && s.git.needs_remote_sync())
            }
            Self::HasFixes => {
                summary.is_some_and(|s| s.exists && s.steps.has_steps_dir && s.steps.open_fixes > 0)
            }
            Self::HasSteps => summary.is_some_and(|s| s.exists && s.steps.has_steps_dir),
        }
    }
}

/// 侧栏多维排序方式
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarSort {
    #[default]
    Default,
    LatestGitCommit,
    StatusPriority,
    RecentOpened,
    NameAsc,
}

impl SidebarSort {
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::LatestGitCommit,
        Self::StatusPriority,
        Self::RecentOpened,
        Self::NameAsc,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "默认",
            Self::LatestGitCommit => "最新 Git 提交",
            Self::StatusPriority => "状态优先",
            Self::RecentOpened => "最近打开",
            Self::NameAsc => "名称 A-Z",
        }
    }
}

/// 统计每个筛选胶囊命中的项目数量
pub fn count_by_filter(
    projects: &[ProjectEntry],
    summaries: &HashMap<String, ProjectSummary>,
) -> HashMap<SidebarFilter, usize> {
    let mut counts = HashMap::new();
    for filter in SidebarFilter::ALL {
        let n = projects
            .iter()
            .filter(|p| {
                let s = summaries.get(&path_compare_key(&p.path));
                filter.matches(s)
            })
            .count();
        counts.insert(filter, n);
    }
    counts
}

/// 按关键词、状态筛选和排序规则计算侧栏可见项目索引列表（置顶项目永远排在最前）
pub fn filter_and_sort_projects(
    projects: &[ProjectEntry],
    summaries: &HashMap<String, ProjectSummary>,
    query: &str,
    filter: SidebarFilter,
    sort: SidebarSort,
) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();

    let mut indices: Vec<usize> = projects
        .iter()
        .enumerate()
        .filter(|(_, proj)| {
            let summary = summaries.get(&path_compare_key(&proj.path));
            if !filter.matches(summary) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            matches_query(proj, summary, &q)
        })
        .map(|(idx, _)| idx)
        .collect();

    indices.sort_by(|&a_idx, &b_idx| {
        let a = &projects[a_idx];
        let b = &projects[b_idx];

        // 置顶项目始终排在最前
        b.pinned.cmp(&a.pinned).then_with(|| match sort {
            SidebarSort::Default => a_idx.cmp(&b_idx),
            SidebarSort::LatestGitCommit => {
                let ts_a = summaries
                    .get(&path_compare_key(&a.path))
                    .and_then(|s| s.git.last_commit_at);
                let ts_b = summaries
                    .get(&path_compare_key(&b.path))
                    .and_then(|s| s.git.last_commit_at);
                ts_b.cmp(&ts_a)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                    .then_with(|| a_idx.cmp(&b_idx))
            }
            SidebarSort::RecentOpened => b
                .last_opened
                .cmp(&a.last_opened)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())),
            SidebarSort::NameAsc => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then_with(|| a_idx.cmp(&b_idx)),
            SidebarSort::StatusPriority => {
                let sa = summaries.get(&path_compare_key(&a.path));
                let sb = summaries.get(&path_compare_key(&b.path));
                status_rank(sa)
                    .cmp(&status_rank(sb))
                    .then_with(|| {
                        let dirty_a = sa.map(|s| s.git.total_dirty()).unwrap_or(0);
                        let dirty_b = sb.map(|s| s.git.total_dirty()).unwrap_or(0);
                        dirty_b.cmp(&dirty_a)
                    })
                    .then_with(|| {
                        let fix_a = sa.map(|s| s.steps.open_fixes).unwrap_or(0);
                        let fix_b = sb.map(|s| s.steps.open_fixes).unwrap_or(0);
                        fix_b.cmp(&fix_a)
                    })
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            }
        })
    });

    indices
}

fn matches_query(proj: &ProjectEntry, summary: Option<&ProjectSummary>, q_lower: &str) -> bool {
    if proj.name.to_ascii_lowercase().contains(q_lower)
        || proj.path.to_ascii_lowercase().contains(q_lower)
    {
        return true;
    }
    if let Some(note) = proj.note.as_deref()
        && note.to_ascii_lowercase().contains(q_lower)
    {
        return true;
    }
    if let Some(s) = summary
        && let Some(branch) = s.git.branch.as_deref()
        && branch.to_ascii_lowercase().contains(q_lower)
    {
        return true;
    }
    false
}

fn status_rank(summary: Option<&ProjectSummary>) -> u8 {
    let Some(s) = summary else {
        return 7;
    };
    if !s.exists {
        return 1;
    }
    if s.git.conflicts > 0 {
        return 0;
    }
    if s.steps.open_fixes > 0 {
        return 2;
    }
    if s.git.is_dirty() {
        return 3;
    }
    if s.git.needs_remote_sync() {
        return 4;
    }
    if s.steps.is_in_progress() {
        return 5;
    }
    6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GitSummary, StepsSummary};

    fn make_entry(name: &str, path: &str, pinned: bool, last_opened: i64) -> ProjectEntry {
        ProjectEntry {
            path: path.to_string(),
            name: name.to_string(),
            pinned,
            added_at: 100,
            last_opened,
            note: None,
        }
    }

    #[test]
    fn filters_all_six_modes_and_respects_pin_and_sort_orders() {
        let projects = vec![
            make_entry("clean-repo", r"D:\Work\clean-repo", false, 500),
            make_entry("dirty-app", r"D:\Work\dirty-app", false, 200),
            make_entry("steps-proj", r"D:\Work\steps-proj", true, 100),
            make_entry("sync-conflict", r"D:\Work\sync-conflict", false, 900),
        ];

        let mut summaries = HashMap::new();
        summaries.insert(
            path_compare_key(r"D:\Work\clean-repo"),
            ProjectSummary {
                path: r"D:\Work\clean-repo".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("main".to_string()),
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\dirty-app"),
            ProjectSummary {
                path: r"D:\Work\dirty-app".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("feat/ui".to_string()),
                    unstaged: 3,
                    ahead: 2,
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\steps-proj"),
            ProjectSummary {
                path: r"D:\Work\steps-proj".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("step/1.2".to_string()),
                    ..Default::default()
                },
                steps: StepsSummary {
                    has_steps_dir: true,
                    current_step: Some(1),
                    next_segment: Some("1.2".to_string()),
                    total_steps: 7,
                    total_segments: 21,
                    completed_segments: 1,
                    open_fixes: 2,
                    ..Default::default()
                },
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\sync-conflict"),
            ProjectSummary {
                path: r"D:\Work\sync-conflict".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("hotfix".to_string()),
                    conflicts: 1,
                    behind: 4,
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );

        let counts = count_by_filter(&projects, &summaries);
        assert_eq!(counts[&SidebarFilter::All], 4);
        assert_eq!(counts[&SidebarFilter::ActiveSteps], 1);
        assert_eq!(counts[&SidebarFilter::DirtyGit], 2);
        assert_eq!(counts[&SidebarFilter::SyncPending], 2);
        assert_eq!(counts[&SidebarFilter::HasFixes], 1);
        assert_eq!(counts[&SidebarFilter::HasSteps], 1);

        // 状态优先：置顶的 steps-proj 永远第一，之后 冲突(3) > 脏改动(1) > 干净(0)
        let by_status = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::All,
            SidebarSort::StatusPriority,
        );
        assert_eq!(by_status, vec![2, 3, 1, 0]);

        // 最近打开：置顶(2)第一，其余按 last_opened 降序 900(3) > 500(0) > 200(1)
        let by_recent = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::All,
            SidebarSort::RecentOpened,
        );
        assert_eq!(by_recent, vec![2, 3, 0, 1]);

        // 名称 A-Z：置顶(2)第一，其余 clean(0) < dirty(1) < sync(3)
        let by_name = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::All,
            SidebarSort::NameAsc,
        );
        assert_eq!(by_name, vec![2, 0, 1, 3]);

        // 关键词支持匹配分支名
        let by_branch = filter_and_sort_projects(
            &projects,
            &summaries,
            "feat/ui",
            SidebarFilter::All,
            SidebarSort::Default,
        );
        assert_eq!(by_branch, vec![1]);

        // 空列表安全返回空
        let empty = filter_and_sort_projects(
            &[],
            &summaries,
            "abc",
            SidebarFilter::DirtyGit,
            SidebarSort::StatusPriority,
        );
        assert!(empty.is_empty());
    }

    #[test]
    fn sync_pending_includes_unpublished_branch_with_remote_only() {
        let projects = vec![
            make_entry("unpub-remote", r"D:\Work\unpub-remote", false, 300),
            make_entry("pure-local", r"D:\Work\pure-local", false, 200),
            make_entry("synced-remote", r"D:\Work\synced-remote", false, 100),
        ];

        let mut summaries = HashMap::new();
        summaries.insert(
            path_compare_key(r"D:\Work\unpub-remote"),
            ProjectSummary {
                path: r"D:\Work\unpub-remote".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("step/12.1".to_string()),
                    has_remote: true,
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\pure-local"),
            ProjectSummary {
                path: r"D:\Work\pure-local".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("main".to_string()),
                    has_remote: false,
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\synced-remote"),
            ProjectSummary {
                path: r"D:\Work\synced-remote".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    branch: Some("main".to_string()),
                    upstream: Some("origin/main".to_string()),
                    has_remote: true,
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );

        let sync_only = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::SyncPending,
            SidebarSort::Default,
        );
        assert_eq!(sync_only, vec![0]);

        let by_status = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::All,
            SidebarSort::StatusPriority,
        );
        assert_eq!(by_status[0], 0, "未发布分支应优先排在干净仓库前");
    }

    #[test]
    fn sorts_by_latest_git_commit_with_pinned_first_and_missing_last() {
        let projects = vec![
            make_entry("older-repo", r"D:\Work\older-repo", false, 500),
            make_entry("newest-repo", r"D:\Work\newest-repo", false, 100),
            make_entry("plain-dir", r"D:\Work\plain-dir", false, 900),
            make_entry("pinned-old", r"D:\Work\pinned-old", true, 50),
        ];

        let mut summaries = HashMap::new();
        summaries.insert(
            path_compare_key(r"D:\Work\older-repo"),
            ProjectSummary {
                path: r"D:\Work\older-repo".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    last_commit_at: Some(1_700_000_100),
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\newest-repo"),
            ProjectSummary {
                path: r"D:\Work\newest-repo".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    last_commit_at: Some(1_700_009_999),
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\plain-dir"),
            ProjectSummary {
                path: r"D:\Work\plain-dir".to_string(),
                exists: true,
                git: GitSummary::default(),
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );
        summaries.insert(
            path_compare_key(r"D:\Work\pinned-old"),
            ProjectSummary {
                path: r"D:\Work\pinned-old".to_string(),
                exists: true,
                git: GitSummary {
                    is_repo: true,
                    last_commit_at: Some(1_600_000_000),
                    ..Default::default()
                },
                steps: StepsSummary::default(),
                collected_at_ms: 0,
            },
        );

        let ordered = filter_and_sort_projects(
            &projects,
            &summaries,
            "",
            SidebarFilter::All,
            SidebarSort::LatestGitCommit,
        );
        assert_eq!(ordered, vec![3, 1, 0, 2]);
    }
}
