//! Git 管理专题 UI 状态：子标签页、本地变更分组状态、提交表单与后续历史/分支扩展槽位。

use std::collections::HashSet;

use crate::git::{
    BranchInfo, CommitDetail, DiffViewMode, GitChangeGroup, GitWorkingStatus, GraphRowLayout,
    HistoryFilter, MergeChainPreview, MergeMode, ParsedFileDiff, StashEntry, WorktreeInfo,
};

/// Merge Chain 弹窗状态
#[derive(Debug, Clone)]
pub struct MergeChainDialogState {
    pub open: bool,
    pub loading_preview: bool,
    pub executing: bool,
    pub cutoff_commit: Option<String>,
    pub target_base_override: Option<String>,
    pub preview: Option<MergeChainPreview>,
    pub error: Option<String>,
    pub merge_mode: MergeMode,
    pub merge_title: String,
    pub delete_source_branch: bool,
    pub push_target: bool,
    pub auto_stash_dirty: bool,
}

impl Default for MergeChainDialogState {
    fn default() -> Self {
        Self {
            open: false,
            loading_preview: false,
            executing: false,
            cutoff_commit: None,
            target_base_override: None,
            preview: None,
            error: None,
            merge_mode: MergeMode::NoFfLantern,
            merge_title: String::new(),
            delete_source_branch: true,
            push_target: false,
            auto_stash_dirty: true,
        }
    }
}
use crate::model::{normalize_project_path, path_compare_key};

/// Git 工作台二级子视图
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitSubTab {
    #[default]
    Changes,
    History,
    BranchesStash,
}

impl GitSubTab {
    pub fn from_cli_arg(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "changes" | "local" | "diff" => Some(Self::Changes),
            "history" | "graph" | "log" => Some(Self::History),
            "branches" | "stash" | "sync" => Some(Self::BranchesStash),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Changes => "本地变更",
            Self::History => "提交历史",
            Self::BranchesStash => "分支与 Stash",
        }
    }
}

/// 当前选中的本地变更条目定位键
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedGitChange {
    pub path: String,
    pub group: GitChangeGroup,
}

/// Git 专题完整工作区状态
#[derive(Debug, Clone)]
pub struct GitWorkspaceState {
    pub project_root: Option<String>,
    pub sub_tab: GitSubTab,
    pub status: GitWorkingStatus,
    pub loading_status: bool,
    pub busy_op: bool,
    pub last_error: Option<String>,
    pub collapsed_groups: HashSet<GitChangeGroup>,
    pub selected_change: Option<SelectedGitChange>,
    pub working_diff: Option<ParsedFileDiff>,
    pub loading_diff: bool,
    pub diff_mode: DiffViewMode,
    pub diff_ignore_whitespace: bool,
    pub diff_generation: u64,
    pub commit_subject: String,
    pub commit_body: String,
    pub amend_mode: bool,

    // 3.2 提交历史多车道分支图与详情检视
    pub history_filter: HistoryFilter,
    pub history_only_step_commits: bool,
    pub history_rows: Vec<GraphRowLayout>,
    pub history_max_lanes: usize,
    pub history_has_more: bool,
    pub history_loading: bool,
    pub history_generation: u64,
    pub selected_commit_hash: Option<String>,
    pub selected_commit_detail: Option<CommitDetail>,
    pub loading_commit_detail: bool,
    pub selected_commit_file: Option<String>,
    pub commit_file_diff: Option<ParsedFileDiff>,
    pub loading_commit_diff: bool,
    pub commit_detail_generation: u64,

    // 3.3 分支、Worktree、Stash 与远端同步
    pub branches: Vec<BranchInfo>,
    pub worktrees: Vec<WorktreeInfo>,
    pub stashes: Vec<StashEntry>,
    pub branch_filter_query: String,
    pub new_branch_draft: String,
    pub stash_message_draft: String,
    pub fetching_repo: bool,
    pub pushing_repo: bool,
    pub merge_chain: MergeChainDialogState,
}

impl Default for GitWorkspaceState {
    fn default() -> Self {
        Self {
            project_root: None,
            sub_tab: GitSubTab::Changes,
            status: GitWorkingStatus::default(),
            loading_status: false,
            busy_op: false,
            last_error: None,
            collapsed_groups: HashSet::new(),
            selected_change: None,
            working_diff: None,
            loading_diff: false,
            diff_mode: DiffViewMode::Unified,
            diff_ignore_whitespace: false,
            diff_generation: 0,
            commit_subject: String::new(),
            commit_body: String::new(),
            amend_mode: false,
            history_filter: HistoryFilter::default(),
            history_only_step_commits: false,
            history_rows: Vec::new(),
            history_max_lanes: 2,
            history_has_more: false,
            history_loading: false,
            history_generation: 0,
            selected_commit_hash: None,
            selected_commit_detail: None,
            loading_commit_detail: false,
            selected_commit_file: None,
            commit_file_diff: None,
            loading_commit_diff: false,
            commit_detail_generation: 0,
            branches: Vec::new(),
            worktrees: Vec::new(),
            stashes: Vec::new(),
            branch_filter_query: String::new(),
            new_branch_draft: String::new(),
            stash_message_draft: String::new(),
            fetching_repo: false,
            pushing_repo: false,
            merge_chain: MergeChainDialogState::default(),
        }
    }
}

impl GitWorkspaceState {
    /// 切换当前监控项目时重置仓库状态；同一项目不丢失选中与表单草稿
    pub fn sync_project(&mut self, project_path: Option<&str>) -> bool {
        let next_norm = project_path
            .map(normalize_project_path)
            .filter(|p| !p.is_empty());
        let same = match (self.project_root.as_deref(), next_norm.as_deref()) {
            (Some(a), Some(b)) => path_compare_key(a) == path_compare_key(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }
        self.project_root = next_norm;
        self.status = GitWorkingStatus::default();
        self.loading_status = false;
        self.busy_op = false;
        self.last_error = None;
        self.selected_change = None;
        self.working_diff = None;
        self.loading_diff = false;
        self.diff_generation = self.diff_generation.wrapping_add(1);
        self.commit_subject.clear();
        self.commit_body.clear();
        self.amend_mode = false;
        self.history_filter = HistoryFilter::default();
        self.history_only_step_commits = false;
        self.history_rows.clear();
        self.history_max_lanes = 2;
        self.history_has_more = false;
        self.history_loading = false;
        self.history_generation = self.history_generation.wrapping_add(1);
        self.selected_commit_hash = None;
        self.selected_commit_detail = None;
        self.loading_commit_detail = false;
        self.selected_commit_file = None;
        self.commit_file_diff = None;
        self.loading_commit_diff = false;
        self.commit_detail_generation = self.commit_detail_generation.wrapping_add(1);
        self.branches.clear();
        self.worktrees.clear();
        self.stashes.clear();
        self.branch_filter_query.clear();
        self.new_branch_draft.clear();
        self.stash_message_draft.clear();
        self.fetching_repo = false;
        self.pushing_repo = false;
        self.merge_chain = MergeChainDialogState::default();
        true
    }

    pub fn toggle_group_collapsed(&mut self, group: GitChangeGroup) {
        if self.collapsed_groups.contains(&group) {
            self.collapsed_groups.remove(&group);
        } else {
            self.collapsed_groups.insert(group);
        }
    }

    /// 刷新状态后自动确保选中文件仍存在，若原选中消失则默认指向首个变更项
    pub fn reconcile_selected_change(&mut self) {
        let still_exists = self.selected_change.as_ref().is_some_and(|sel| {
            let list = match sel.group {
                GitChangeGroup::Conflicted => &self.status.conflicted,
                GitChangeGroup::Staged => &self.status.staged,
                GitChangeGroup::Unstaged => &self.status.unstaged,
                GitChangeGroup::Untracked => &self.status.untracked,
            };
            list.iter().any(|e| e.path == sel.path)
        });
        if still_exists {
            return;
        }
        self.selected_change = self
            .status
            .conflicted
            .first()
            .or_else(|| self.status.staged.first())
            .or_else(|| self.status.unstaged.first())
            .or_else(|| self.status.untracked.first())
            .map(|e| SelectedGitChange {
                path: e.path.clone(),
                group: e.group,
            });
    }
}
