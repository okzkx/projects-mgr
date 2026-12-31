//! 纯 Rust 业务服务层：统一纯 JSON 契约，零界面框架（无 `tauri::`）耦合，同时支持主动事件推送与轻量状态指纹探针。

pub mod ai;
pub mod auto_commit;
pub mod cache_hub;
pub mod clone;
pub mod files;
pub mod folder_picker;
pub mod git;
pub mod navigation;
pub mod skills;
pub mod steps;
pub mod workspace;

pub use ai::{
    AiChatMessageDto, AiChatSendReq, AiChatSendResultDto, AiChatSessionDto, AiChatStoreDto,
    AiOverviewDto, AiParsedCommitMsgDto, AiProbeResultDto, AiProfileDto, AiReplyLinkDto,
    AiRunLogEntryDto, AiSaveProfileReq, AiSetSecretReq, AiStartWorkflowReq, AiTaskRecordDto,
    AiWorkflowStartDto, ChatContextChipInput, DetectedCliDto, ai_cancel_run, ai_chat_clear_session,
    ai_chat_load, ai_chat_new_session, ai_chat_select_session, ai_chat_send, ai_delete_profile,
    ai_extract_reply_links, ai_get_overview, ai_parse_commit_message, ai_probe_profile,
    ai_save_profile, ai_set_default_profile, ai_set_profile_secret, ai_start_workflow,
};

pub use auto_commit::{
    AutoCommitRunner, GitAutoCommitCancelDto, GitAutoCommitJobDto, GitAutoCommitStartReq,
    GitAutoCommitStatusDto,
};

pub use clone::{GitCloneJobDto, GitCloneRunner, GitCloneStartReq};

pub use folder_picker::{
    DirectoryPickerJobDto, DirectoryPickerPollReq, DirectoryPickerRunner, DirectoryPickerStartReq,
    resolve_initial_directory,
};

pub use files::{
    FilesContentMatchFileDto, FilesContentMatchLineDto, FilesContentSearchDto,
    FilesContentSearchReq, FilesCreateReq, FilesEntryDto, FilesFuzzyMatchDto, FilesFuzzySearchDto,
    FilesFuzzySearchReq, FilesGitBadgesDto, FilesListDirDto, FilesListDirReq, FilesPathReq,
    FilesReadDto, FilesReadReq, FilesRenameReq, FilesResolveLocationReq, FilesResolvedLocationDto,
    FilesSaveOutcomeDto, FilesSaveReq, files_content_search, files_create_entry,
    files_fuzzy_search, files_get_git_badges, files_list_dir, files_open_in_explorer,
    files_open_in_terminal, files_read_file, files_rename_entry, files_resolve_code_location,
    files_reveal_in_explorer, files_save_file,
};

pub use git::{
    GitBatchSyncAllResultDto, GitBatchSyncItemDto, GitBranchCheckoutReq, GitBranchCreateReq,
    GitBranchDeleteReq, GitBranchInfoDto,
    GitCommitDetailDto, GitCommitDetailReq, GitCommitFileDiffReq, GitCommitFileDto,
    GitCommitFullMetaDto, GitCommitHistoryPageDto, GitCommitReq, GitCommitStatsDto,
    GitCommitStepBadgeDto, GitCommitSummaryDto, GitDiffHunkDto, GitDiffLineDto, GitDiscardReq,
    GitFetchAllResultDto, GitFetchItemDto, GitHistoryReq, GitInlineSpanDto, GitLoadBundleDto,
    GitLoadBundleReq, GitMergeChainExecuteReq, GitMergeChainOutcomeDto, GitMergeChainPreviewDto,
    GitMergeChainPreviewReq, GitParsedDiffDto, GitPushTargetDto, GitRefBadgeDto,
    GitRepoOverviewDto, GitRepoStateDto, GitRepoStateReq, GitStageReq, GitStashEntryDto,
    GitStashReq, GitStepContextDto, GitTagInfoDto, GitWorkingCountsDto, GitWorkingDiffReq,
    GitWorkingFileDto,
    GitWorkingStatusDto, GitWorktreeEntryDto, build_inline_spans, git_checkout_branch, git_commit,
    git_create_branch, git_delete_branch, git_discard, git_execute_merge_chain,
    git_fetch_all_repos, git_fetch_repo, git_get_commit_detail, git_get_commit_file_diff,
    git_get_history, git_get_repo_state, git_get_working_diff, git_get_working_status,
    git_load_bundle, git_preview_merge_chain, git_pull_all_repos, git_pull_branch,
    git_push_all_repos, git_push_branch, git_stage, git_stash_action, git_unstage,
};
pub use navigation::{
    NavMoveResultDto, NavStateDto, PaletteActionDto, PaletteEntryDto, PaletteQueryReq,
    ShortcutEntryDto, list_shortcuts, palette_commands, palette_cross_search,
};
pub use skills::{
    CoreSkillEntryDto, CustomSkillEntryDto, SkillBackupActionResultDto, SkillCreateCustomReq,
    SkillDiffHunkDto, SkillDiffLineDto, SkillPreflightDto, SkillTargetReq, SkillUpdateFileDiffDto,
    SkillUpdatePreviewDto, SkillsInstallBatchResultDto, SkillsPreflightReq, SkillsScanReportDto,
    SkillsScanReq, SkillsScanSummaryDto, skills_apply_update, skills_create_custom,
    skills_install_all_missing, skills_install_one, skills_preflight, skills_preview_update,
    skills_rollback, skills_scan,
};
pub use steps::{
    StepsBranchSummaryDto, StepsDocReadDto, StepsDocReadReq, StepsDocRefDto,
    StepsExtensionBulletDto, StepsExtensionDto, StepsFixDto, StepsGitContextDto,
    StepsLocalAssetReq, StepsNextFocusDto, StepsNoteDto, StepsNoteStepRefDto, StepsPromotedExtDto,
    StepsSegmentDto,
    StepsSignatureDto, StepsStatsDto, StepsStepDto, StepsSubTaskDto, StepsTaskCommitDto,
    StepsTocHeadingDto, StepsWorkspaceDto, StepsWorkspaceReq, slugify_heading, steps_get_signature,
    steps_load_workspace, steps_read_doc, steps_read_local_asset,
};
pub use workspace::{
    AddProjectResultDto, BatchAddResultDto, BootstrapDto, ImportLegacyResultDto,
    RemoveProjectResultDto, ServiceEvent, ServiceEventListener, StateSignatureDto,
    WorkspaceService, WorkspaceSnapshotDto,
};
