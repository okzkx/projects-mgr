import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AiChatSendReq,
  AiChatSendResultDto,
  AiChatStoreDto,
  AiOverviewDto,
  AiParsedCommitMsgDto,
  AiProbeResultDto,
  AiReplyLinkDto,
  AiSaveProfileReq,
  AiSetSecretReq,
  AiStartWorkflowReq,
  AiStreamEventPayload,
  AiWorkflowStartDto,
} from '../types/ai';
import type {
  SkillBackupActionResultDto,
  SkillCreateCustomReq,
  SkillPreflightDto,
  SkillsInstallBatchResultDto,
  SkillsPreflightReq,
  SkillsScanReportDto,
  SkillsScanReq,
  SkillTargetReq,
  SkillUpdatePreviewDto,
} from '../types/skills';
import type {
  FilesContentSearchDto,
  FilesContentSearchReq,
  FilesCreateReq,
  FilesEntryDto,
  FilesFuzzySearchDto,
  FilesFuzzySearchReq,
  FilesGitBadgesDto,
  FilesListDirDto,
  FilesListDirReq,
  FilesPathReq,
  FilesReadDto,
  FilesReadReq,
  FilesRenameReq,
  FilesResolvedLocationDto,
  FilesResolveLocationReq,
  FilesSaveOutcomeDto,
  FilesSaveReq,
  NavigationTarget,
} from '../types/files';
import type {
  NavMoveResultDto,
  NavStateDto,
  PaletteEntryDto,
  PaletteQueryReq,
  ShortcutEntryDto,
} from '../types/navigation';
import type {
  GitBatchSyncAllResultDto,
  GitBranchCheckoutReq,
  GitBranchCreateReq,
  GitBranchDeleteReq,
  GitCommitDetailDto,
  GitCommitDetailReq,
  GitCommitFileDiffReq,
  GitCommitHistoryPageDto,
  GitCommitReq,
  GitDiscardReq,
  GitFetchAllResultDto,
  GitFetchItemDto,
  GitHistoryReq,
  GitLoadBundleDto,
  GitLoadBundleReq,
  GitAutoCommitCancelDto,
  GitAutoCommitJobDto,
  GitAutoCommitStartReq,
  GitAutoCommitStatusDto,
  GitMergeChainExecuteReq,
  GitMergeChainOutcomeDto,
  GitMergeChainPreviewDto,
  GitMergeChainPreviewReq,
  GitParsedDiffDto,
  GitRepoStateDto,
  GitRepoStateReq,
  GitStageReq,
  GitStashEntryDto,
  GitStashReq,
  GitWorkingDiffReq,
  GitWorkingStatusDto,
} from '../types/git';
import type {
  StepsDocReadDto,
  StepsDocReadReq,
  StepsLocalAssetReq,
  StepsSignatureDto,
  StepsWorkspaceDto,
  StepsWorkspaceReq,
} from '../types/steps';
import type {
  AddProjectResultDto,
  BatchAddResultDto,
  BootstrapDto,
  GitCloneJobDto,
  GitCloneStartReq,
  ImportLegacyResultDto,
  LegacyImportPreview,
  ProjectSummary,
  ProjectUpdatedEvent,
  RemoveProjectResultDto,
  ScannedProjectCandidate,
  SharedCacheStatsDto,
  StateSignatureDto,
  UiLayoutState,
  WorkspaceSnapshotDto,
} from '../types/workspace';
import type { ProjectsMgrTransport } from './types';

/**
 * Tauri 桌面版通信适配实现（前端唯一允许调用 `@tauri-apps/api` invoke/listen 的传输文件）。
 */
export class TauriTransport implements ProjectsMgrTransport {
  getBootstrap(): Promise<BootstrapDto> {
    return invoke<BootstrapDto>('workspace_bootstrap');
  }

  listProjects(): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_list_projects');
  }

  getStateSignature(): Promise<StateSignatureDto> {
    return invoke<StateSignatureDto>('workspace_state_signature');
  }

  probeAllProjects(force: boolean): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_probe_all', { force });
  }

  probeOneProject(path: string, force: boolean): Promise<ProjectSummary> {
    return invoke<ProjectSummary>('workspace_probe_one', { path, force });
  }

  addProject(path: string): Promise<AddProjectResultDto> {
    return invoke<AddProjectResultDto>('workspace_add_project', { path });
  }

  addProjectsBatch(paths: string[]): Promise<BatchAddResultDto> {
    return invoke<BatchAddResultDto>('workspace_add_projects_batch', { paths });
  }

  removeProject(path: string): Promise<RemoveProjectResultDto> {
    return invoke<RemoveProjectResultDto>('workspace_remove_project', { path });
  }

  undoRemoveProject(): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_undo_remove_project');
  }

  togglePinProject(path: string): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_toggle_pin', { path });
  }

  selectProject(path: string | null): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_select_project', { path });
  }

  updateProjectNote(path: string, note: string | null): Promise<WorkspaceSnapshotDto> {
    return invoke<WorkspaceSnapshotDto>('workspace_update_note', { path, note });
  }

  scanParentDirectory(parentDir: string): Promise<ScannedProjectCandidate[]> {
    return invoke<ScannedProjectCandidate[]>('workspace_scan_parent_dir', {
      parentDir,
    });
  }

  previewLegacyImport(): Promise<LegacyImportPreview> {
    return invoke<LegacyImportPreview>('workspace_preview_legacy_import');
  }

  importLegacyPlugins(): Promise<ImportLegacyResultDto> {
    return invoke<ImportLegacyResultDto>('workspace_import_legacy_plugins');
  }

  getUiState(): Promise<UiLayoutState> {
    return invoke<UiLayoutState>('workspace_get_ui_state');
  }

  saveUiState(uiState: UiLayoutState): Promise<UiLayoutState> {
    return invoke<UiLayoutState>('workspace_save_ui_state', { uiState });
  }

  getCacheStats(): Promise<SharedCacheStatsDto> {
    return invoke<SharedCacheStatsDto>('pm_cache_stats');
  }

  clearCache(repoPath?: string | null): Promise<SharedCacheStatsDto> {
    return invoke<SharedCacheStatsDto>('pm_cache_clear', { repoPath: repoPath ?? null });
  }

  cloneRepoStart(req: GitCloneStartReq): Promise<GitCloneJobDto> {
    return invoke<GitCloneJobDto>('workspace_clone_start', { req });
  }

  cloneRepoStatus(jobId: string): Promise<GitCloneJobDto> {
    return invoke<GitCloneJobDto>('workspace_clone_status', { jobId });
  }

  cloneRepoCancel(jobId: string): Promise<GitCloneJobDto> {
    return invoke<GitCloneJobDto>('workspace_clone_cancel', { jobId });
  }

  subscribeProjectUpdates(handler: (event: ProjectUpdatedEvent) => void): () => void {
    let disposed = false;
    let unlistenFn: (() => void) | null = null;

    void listen<ProjectUpdatedEvent>('pm://project-updated', (ev) => {
      if (!disposed && ev.payload) {
        handler(ev.payload);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenFn = fn;
      }
    });

    return () => {
      disposed = true;
      if (unlistenFn) {
        unlistenFn();
        unlistenFn = null;
      }
    };
  }

  // Git 专题转发
  gitLoadBundle(req: GitLoadBundleReq): Promise<GitLoadBundleDto> {
    return invoke<GitLoadBundleDto>('git_load_bundle', { req });
  }

  gitGetRepoState(req: GitRepoStateReq): Promise<GitRepoStateDto> {
    return invoke<GitRepoStateDto>('git_get_repo_state', { req });
  }

  gitGetWorkingStatus(repoPath: string): Promise<GitWorkingStatusDto> {
    return invoke<GitWorkingStatusDto>('git_get_working_status', { repoPath });
  }

  gitGetWorkingDiff(req: GitWorkingDiffReq): Promise<GitParsedDiffDto> {
    return invoke<GitParsedDiffDto>('git_get_working_diff', { req });
  }

  gitStage(req: GitStageReq): Promise<GitWorkingStatusDto> {
    return invoke<GitWorkingStatusDto>('git_stage', { req });
  }

  gitUnstage(req: GitStageReq): Promise<GitWorkingStatusDto> {
    return invoke<GitWorkingStatusDto>('git_unstage', { req });
  }

  gitDiscard(req: GitDiscardReq): Promise<GitWorkingStatusDto> {
    return invoke<GitWorkingStatusDto>('git_discard', { req });
  }

  gitCommit(req: GitCommitReq): Promise<string> {
    return invoke<string>('git_commit', { req });
  }

  gitGetHistory(req: GitHistoryReq): Promise<GitCommitHistoryPageDto> {
    return invoke<GitCommitHistoryPageDto>('git_get_history', { req });
  }

  gitGetCommitDetail(req: GitCommitDetailReq): Promise<GitCommitDetailDto> {
    return invoke<GitCommitDetailDto>('git_get_commit_detail', { req });
  }

  gitGetCommitFileDiff(req: GitCommitFileDiffReq): Promise<GitParsedDiffDto> {
    return invoke<GitParsedDiffDto>('git_get_commit_file_diff', { req });
  }

  gitCheckoutBranch(req: GitBranchCheckoutReq): Promise<void> {
    return invoke<void>('git_checkout_branch', { req });
  }

  gitCreateBranch(req: GitBranchCreateReq): Promise<void> {
    return invoke<void>('git_create_branch', { req });
  }

  gitDeleteBranch(req: GitBranchDeleteReq): Promise<void> {
    return invoke<void>('git_delete_branch', { req });
  }

  gitStashAction(req: GitStashReq): Promise<GitStashEntryDto[]> {
    return invoke<GitStashEntryDto[]>('git_stash_action', { req });
  }

  gitFetchRepo(repoPath: string): Promise<GitFetchItemDto> {
    return invoke<GitFetchItemDto>('git_fetch_repo', { repoPath });
  }

  gitFetchAllRepos(): Promise<GitFetchAllResultDto> {
    return invoke<GitFetchAllResultDto>('git_fetch_all_repos');
  }

  gitPullBranch(repoPath: string): Promise<string> {
    return invoke<string>('git_pull_branch', { repoPath });
  }

  gitPullAllRepos(): Promise<GitBatchSyncAllResultDto> {
    return invoke<GitBatchSyncAllResultDto>('git_pull_all_repos');
  }

  gitPushBranch(repoPath: string): Promise<string> {
    return invoke<string>('git_push_branch', { repoPath });
  }

  gitPushAllRepos(): Promise<GitBatchSyncAllResultDto> {
    return invoke<GitBatchSyncAllResultDto>('git_push_all_repos');
  }

  gitPreviewMergeChain(req: GitMergeChainPreviewReq): Promise<GitMergeChainPreviewDto> {
    return invoke<GitMergeChainPreviewDto>('git_preview_merge_chain', { req });
  }

  gitExecuteMergeChain(req: GitMergeChainExecuteReq): Promise<GitMergeChainOutcomeDto> {
    return invoke<GitMergeChainOutcomeDto>('git_execute_merge_chain', { req });
  }

  gitAutoCommitStatus(repoPath: string): Promise<GitAutoCommitStatusDto> {
    return invoke<GitAutoCommitStatusDto>('git_auto_commit_status', { repoPath });
  }

  gitAutoCommitStart(req: GitAutoCommitStartReq): Promise<GitAutoCommitJobDto> {
    return invoke<GitAutoCommitJobDto>('git_auto_commit_start', { req });
  }

  gitAutoCommitCancel(repoPath: string): Promise<GitAutoCommitCancelDto> {
    return invoke<GitAutoCommitCancelDto>('git_auto_commit_cancel', { repoPath });
  }

  gitAutoCommitDismiss(repoPath: string): Promise<boolean> {
    return invoke<boolean>('git_auto_commit_dismiss', { repoPath });
  }

  // 开发步骤专题转发
  stepsLoadWorkspace(req: StepsWorkspaceReq): Promise<StepsWorkspaceDto> {
    return invoke<StepsWorkspaceDto>('steps_load_workspace', { req });
  }

  stepsGetSignature(repoPath: string): Promise<StepsSignatureDto> {
    return invoke<StepsSignatureDto>('steps_get_signature', { repoPath });
  }

  stepsReadDoc(req: StepsDocReadReq): Promise<StepsDocReadDto> {
    return invoke<StepsDocReadDto>('steps_read_doc', { req });
  }

  stepsReadLocalAsset(req: StepsLocalAssetReq): Promise<string | null> {
    return invoke<string | null>('steps_read_local_asset', { req });
  }

  // 文件管理与预览专题转发
  filesListDir(req: FilesListDirReq): Promise<FilesListDirDto> {
    return invoke<FilesListDirDto>('files_list_dir', { req });
  }

  filesGetGitBadges(repoPath: string): Promise<FilesGitBadgesDto> {
    return invoke<FilesGitBadgesDto>('files_get_git_badges', { repoPath });
  }

  filesReadFile(req: FilesReadReq): Promise<FilesReadDto> {
    return invoke<FilesReadDto>('files_read_file', { req });
  }

  filesSaveFile(req: FilesSaveReq): Promise<FilesSaveOutcomeDto> {
    return invoke<FilesSaveOutcomeDto>('files_save_file', { req });
  }

  filesCreateEntry(req: FilesCreateReq): Promise<FilesEntryDto> {
    return invoke<FilesEntryDto>('files_create_entry', { req });
  }

  filesRenameEntry(req: FilesRenameReq): Promise<FilesEntryDto> {
    return invoke<FilesEntryDto>('files_rename_entry', { req });
  }

  filesOpenInExplorer(req: FilesPathReq): Promise<void> {
    return invoke<void>('files_open_in_explorer', { req });
  }

  filesRevealInExplorer(req: FilesPathReq): Promise<void> {
    return invoke<void>('files_reveal_in_explorer', { req });
  }

  filesOpenInTerminal(req: FilesPathReq): Promise<void> {
    return invoke<void>('files_open_in_terminal', { req });
  }

  filesFuzzySearch(req: FilesFuzzySearchReq): Promise<FilesFuzzySearchDto> {
    return invoke<FilesFuzzySearchDto>('files_fuzzy_search', { req });
  }

  filesContentSearch(req: FilesContentSearchReq): Promise<FilesContentSearchDto> {
    return invoke<FilesContentSearchDto>('files_content_search', { req });
  }

  filesResolveCodeLocation(req: FilesResolveLocationReq): Promise<FilesResolvedLocationDto | null> {
    return invoke<FilesResolvedLocationDto | null>('files_resolve_code_location', { req });
  }

  // 统一导航栈与命令面板转发
  navPush(target: NavigationTarget): Promise<NavStateDto> {
    return invoke<NavStateDto>('nav_push', { target });
  }

  navBack(): Promise<NavMoveResultDto> {
    return invoke<NavMoveResultDto>('nav_back');
  }

  navForward(): Promise<NavMoveResultDto> {
    return invoke<NavMoveResultDto>('nav_forward');
  }

  navState(): Promise<NavStateDto> {
    return invoke<NavStateDto>('nav_state');
  }

  paletteCommands(req: PaletteQueryReq): Promise<PaletteEntryDto[]> {
    return invoke<PaletteEntryDto[]>('palette_commands', { req });
  }

  paletteCrossSearch(req: PaletteQueryReq): Promise<PaletteEntryDto[]> {
    return invoke<PaletteEntryDto[]>('palette_cross_search', { req });
  }

  shortcutsList(): Promise<ShortcutEntryDto[]> {
    return invoke<ShortcutEntryDto[]>('shortcuts_list');
  }

  // .agents 技能中心转发
  skillsScan(req: SkillsScanReq): Promise<SkillsScanReportDto> {
    return invoke<SkillsScanReportDto>('skills_scan', { req });
  }

  skillsPreflight(req: SkillsPreflightReq): Promise<SkillPreflightDto[]> {
    return invoke<SkillPreflightDto[]>('skills_preflight', { req });
  }

  skillsInstallOne(req: SkillTargetReq): Promise<SkillsScanReportDto> {
    return invoke<SkillsScanReportDto>('skills_install_one', { req });
  }

  skillsInstallAllMissing(req: SkillsScanReq): Promise<SkillsInstallBatchResultDto> {
    return invoke<SkillsInstallBatchResultDto>('skills_install_all_missing', { req });
  }

  skillsPreviewUpdate(req: SkillTargetReq): Promise<SkillUpdatePreviewDto> {
    return invoke<SkillUpdatePreviewDto>('skills_preview_update', { req });
  }

  skillsApplyUpdate(req: SkillTargetReq): Promise<SkillBackupActionResultDto> {
    return invoke<SkillBackupActionResultDto>('skills_apply_update', { req });
  }

  skillsRollback(req: SkillTargetReq): Promise<SkillBackupActionResultDto> {
    return invoke<SkillBackupActionResultDto>('skills_rollback', { req });
  }

  skillsCreateCustom(req: SkillCreateCustomReq): Promise<SkillsScanReportDto> {
    return invoke<SkillsScanReportDto>('skills_create_custom', { req });
  }

  // AI 多通道配置、凭据与流式工作流转发
  aiGetOverview(): Promise<AiOverviewDto> {
    return invoke<AiOverviewDto>('ai_get_overview');
  }

  aiSaveProfile(req: AiSaveProfileReq): Promise<AiOverviewDto> {
    return invoke<AiOverviewDto>('ai_save_profile', { req });
  }

  aiDeleteProfile(profileId: string): Promise<AiOverviewDto> {
    return invoke<AiOverviewDto>('ai_delete_profile', { profileId });
  }

  aiSetDefaultProfile(profileId: string): Promise<AiOverviewDto> {
    return invoke<AiOverviewDto>('ai_set_default_profile', { profileId });
  }

  aiSetProfileSecret(req: AiSetSecretReq): Promise<AiOverviewDto> {
    return invoke<AiOverviewDto>('ai_set_profile_secret', { req });
  }

  aiProbeProfile(profileId: string): Promise<AiProbeResultDto> {
    return invoke<AiProbeResultDto>('ai_probe_profile', { profileId });
  }

  aiStartWorkflow(req: AiStartWorkflowReq): Promise<AiWorkflowStartDto> {
    return invoke<AiWorkflowStartDto>('ai_start_workflow', { req });
  }

  aiCancelRun(runId: string): Promise<boolean> {
    return invoke<boolean>('ai_cancel_run', { runId });
  }

  aiParseCommitMessage(raw: string): Promise<AiParsedCommitMsgDto> {
    return invoke<AiParsedCommitMsgDto>('ai_parse_commit_message', { raw });
  }

  aiChatLoad(repoPath: string): Promise<AiChatStoreDto> {
    return invoke<AiChatStoreDto>('ai_chat_load', { repoPath });
  }

  aiChatNewSession(repoPath: string): Promise<AiChatStoreDto> {
    return invoke<AiChatStoreDto>('ai_chat_new_session', { repoPath });
  }

  aiChatSelectSession(repoPath: string, sessionId: string): Promise<AiChatStoreDto> {
    return invoke<AiChatStoreDto>('ai_chat_select_session', { repoPath, sessionId });
  }

  aiChatClearSession(repoPath: string): Promise<AiChatStoreDto> {
    return invoke<AiChatStoreDto>('ai_chat_clear_session', { repoPath });
  }

  aiChatSend(req: AiChatSendReq): Promise<AiChatSendResultDto> {
    return invoke<AiChatSendResultDto>('ai_chat_send', { req });
  }

  aiExtractReplyLinks(repoPath: string, text: string): Promise<AiReplyLinkDto[]> {
    return invoke<AiReplyLinkDto[]>('ai_extract_reply_links', { repoPath, text });
  }

  subscribeAiStream(handler: (event: AiStreamEventPayload) => void): () => void {
    let disposed = false;
    let unlistenFn: (() => void) | null = null;

    void listen<AiStreamEventPayload>('pm://ai-stream', (ev) => {
      if (!disposed && ev.payload) {
        handler(ev.payload);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenFn = fn;
      }
    });

    return () => {
      disposed = true;
      if (unlistenFn) {
        unlistenFn();
        unlistenFn = null;
      }
    };
  }
}
