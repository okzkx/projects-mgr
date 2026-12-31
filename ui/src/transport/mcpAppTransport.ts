import type { App as McpApp } from '@modelcontextprotocol/ext-apps';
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
  NavMoveResultDto,
  NavStateDto,
  PaletteEntryDto,
  PaletteQueryReq,
  ShortcutEntryDto,
} from '../types/navigation';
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
  StepsDocReadDto,
  StepsDocReadReq,
  StepsLocalAssetReq,
  StepsSignatureDto,
  StepsWorkspaceDto,
  StepsWorkspaceReq,
} from '../types/steps';
import {
  pathCompareKey,
  type AddProjectResultDto,
  type BatchAddResultDto,
  type BootstrapDto,
  type GitCloneJobDto,
  type GitCloneStartReq,
  type ImportLegacyResultDto,
  type LegacyImportPreview,
  type ProjectSummary,
  type ProjectUpdatedEvent,
  type RemoveProjectResultDto,
  type ScannedProjectCandidate,
  type SharedCacheStatsDto,
  type StateSignatureDto,
  type UiLayoutState,
  type WorkspaceSnapshotDto,
} from '../types/workspace';
import type { ProjectsMgrTransport } from './types';

interface McpToolCallResultLike {
  isError?: boolean;
  structuredContent?: { data?: unknown; error?: string } & Record<string, unknown>;
  content?: Array<{ type: string; text?: string }>;
}

const POLL_INTERVAL_MS = 2500;

/**
 * Antigravity MCP Apps 通信传输适配实现：
 * 所有业务读写统一经 `app.callServerTool` 转发至纯 Rust 无头 stdio MCP Server（零业务逻辑重复）。
 */
export class McpAppTransport implements ProjectsMgrTransport {
  private readonly app: McpApp;

  constructor(app: McpApp) {
    this.app = app;
  }

  private async callTool<T>(
    name: string,
    args: Record<string, unknown> = {},
  ): Promise<T> {
    const raw = (await this.app.callServerTool({
      name,
      arguments: args,
    })) as McpToolCallResultLike;

    if (raw?.isError) {
      const msg =
        (typeof raw.structuredContent?.error === 'string' && raw.structuredContent.error) ||
        raw.content?.find((c) => c.type === 'text')?.text ||
        `调用工具 ${name} 失败`;
      throw new Error(msg);
    }

    if (raw?.structuredContent && 'data' in raw.structuredContent) {
      return raw.structuredContent.data as T;
    }

    const text = raw?.content?.find((c) => c.type === 'text')?.text;
    if (text !== undefined) {
      return JSON.parse(text) as T;
    }
    return undefined as T;
  }

  // 多项目工作台
  getBootstrap(): Promise<BootstrapDto> {
    return this.callTool<BootstrapDto>('pm_workspace_bootstrap');
  }

  listProjects(): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_list_projects');
  }

  getStateSignature(): Promise<StateSignatureDto> {
    return this.callTool<StateSignatureDto>('pm_workspace_state_signature');
  }

  probeAllProjects(force: boolean): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_probe_all', { force });
  }

  probeOneProject(path: string, force: boolean): Promise<ProjectSummary> {
    return this.callTool<ProjectSummary>('pm_workspace_probe_one', { path, force });
  }

  addProject(path: string): Promise<AddProjectResultDto> {
    return this.callTool<AddProjectResultDto>('pm_workspace_add_project', { path });
  }

  addProjectsBatch(paths: string[]): Promise<BatchAddResultDto> {
    return this.callTool<BatchAddResultDto>('pm_workspace_add_projects_batch', { paths });
  }

  removeProject(path: string): Promise<RemoveProjectResultDto> {
    return this.callTool<RemoveProjectResultDto>('pm_workspace_remove_project', { path });
  }

  undoRemoveProject(): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_undo_remove_project');
  }

  togglePinProject(path: string): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_toggle_pin', { path });
  }

  selectProject(path: string | null): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_select_project', { path });
  }

  updateProjectNote(path: string, note: string | null): Promise<WorkspaceSnapshotDto> {
    return this.callTool<WorkspaceSnapshotDto>('pm_workspace_update_note', { path, note });
  }

  scanParentDirectory(parentDir: string): Promise<ScannedProjectCandidate[]> {
    return this.callTool<ScannedProjectCandidate[]>('pm_workspace_scan_parent_dir', {
      parentDir,
    });
  }

  previewLegacyImport(): Promise<LegacyImportPreview> {
    return this.callTool<LegacyImportPreview>('pm_workspace_preview_legacy_import');
  }

  importLegacyPlugins(): Promise<ImportLegacyResultDto> {
    return this.callTool<ImportLegacyResultDto>('pm_workspace_import_legacy_plugins');
  }

  getUiState(): Promise<UiLayoutState> {
    return this.callTool<UiLayoutState>('pm_workspace_get_ui_state');
  }

  saveUiState(uiState: UiLayoutState): Promise<UiLayoutState> {
    return this.callTool<UiLayoutState>('pm_workspace_save_ui_state', { uiState });
  }

  getCacheStats(): Promise<SharedCacheStatsDto> {
    return this.callTool<SharedCacheStatsDto>('pm_cache_stats');
  }

  clearCache(repoPath?: string | null): Promise<SharedCacheStatsDto> {
    return this.callTool<SharedCacheStatsDto>('pm_cache_clear', {
      repoPath: repoPath ?? null,
    });
  }

  cloneRepoStart(req: GitCloneStartReq): Promise<GitCloneJobDto> {
    return this.callTool<GitCloneJobDto>('pm_workspace_clone_start', { req });
  }

  cloneRepoStatus(jobId: string): Promise<GitCloneJobDto> {
    return this.callTool<GitCloneJobDto>('pm_workspace_clone_status', { jobId });
  }

  cloneRepoCancel(jobId: string): Promise<GitCloneJobDto> {
    return this.callTool<GitCloneJobDto>('pm_workspace_clone_cancel', { jobId });
  }

  /**
   * 轻量状态指纹轮询：仅当 revision 发生变化时拉取最新项目摘要并推送更新，页面隐藏时暂停防空转。
   */
  subscribeProjectUpdates(handler: (event: ProjectUpdatedEvent) => void): () => void {
    let disposed = false;
    let lastRevision: number | null = null;
    let inFlight = false;

    const tick = async () => {
      if (disposed || inFlight) return;
      if (typeof document !== 'undefined' && document.hidden) return;
      inFlight = true;
      try {
        const sig = await this.getStateSignature();
        if (disposed) return;
        if (lastRevision === null) {
          lastRevision = sig.revision;
          return;
        }
        if (sig.revision !== lastRevision) {
          lastRevision = sig.revision;
          const snap = await this.listProjects();
          if (disposed) return;
          const targets =
            sig.dirty_projects.length > 0
              ? sig.dirty_projects
              : snap.projects.map((p) => p.path);
          for (const projPath of targets) {
            const summary = snap.summaries[pathCompareKey(projPath)];
            if (summary) {
              handler({
                kind: 'project_updated',
                path: summary.path,
                summary,
                state_signature: snap.state_signature,
              });
            }
          }
        }
      } catch {
        // 视图关闭或宿主重建时静默忽略单次轮询异常
      } finally {
        inFlight = false;
      }
    };

    const timer = window.setInterval(() => {
      void tick();
    }, POLL_INTERVAL_MS);

    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }

  // Git 专题
  gitLoadBundle(req: GitLoadBundleReq): Promise<GitLoadBundleDto> {
    return this.callTool<GitLoadBundleDto>('pm_git_load_bundle', { req });
  }

  gitGetRepoState(req: GitRepoStateReq): Promise<GitRepoStateDto> {
    return this.callTool<GitRepoStateDto>('pm_git_get_repo_state', { req });
  }

  gitGetWorkingStatus(repoPath: string): Promise<GitWorkingStatusDto> {
    return this.callTool<GitWorkingStatusDto>('pm_git_get_working_status', { repoPath });
  }

  gitGetWorkingDiff(req: GitWorkingDiffReq): Promise<GitParsedDiffDto> {
    return this.callTool<GitParsedDiffDto>('pm_git_get_working_diff', { req });
  }

  gitStage(req: GitStageReq): Promise<GitWorkingStatusDto> {
    return this.callTool<GitWorkingStatusDto>('pm_git_stage', { req });
  }

  gitUnstage(req: GitStageReq): Promise<GitWorkingStatusDto> {
    return this.callTool<GitWorkingStatusDto>('pm_git_unstage', { req });
  }

  gitDiscard(req: GitDiscardReq): Promise<GitWorkingStatusDto> {
    return this.callTool<GitWorkingStatusDto>('pm_git_discard', { req });
  }

  gitCommit(req: GitCommitReq): Promise<string> {
    return this.callTool<string>('pm_git_commit', { req });
  }

  gitGetHistory(req: GitHistoryReq): Promise<GitCommitHistoryPageDto> {
    return this.callTool<GitCommitHistoryPageDto>('pm_git_get_history', { req });
  }

  gitGetCommitDetail(req: GitCommitDetailReq): Promise<GitCommitDetailDto> {
    return this.callTool<GitCommitDetailDto>('pm_git_get_commit_detail', { req });
  }

  gitGetCommitFileDiff(req: GitCommitFileDiffReq): Promise<GitParsedDiffDto> {
    return this.callTool<GitParsedDiffDto>('pm_git_get_commit_file_diff', { req });
  }

  gitCheckoutBranch(req: GitBranchCheckoutReq): Promise<void> {
    return this.callTool<void>('pm_git_checkout_branch', { req });
  }

  gitCreateBranch(req: GitBranchCreateReq): Promise<void> {
    return this.callTool<void>('pm_git_create_branch', { req });
  }

  gitDeleteBranch(req: GitBranchDeleteReq): Promise<void> {
    return this.callTool<void>('pm_git_delete_branch', { req });
  }

  gitStashAction(req: GitStashReq): Promise<GitStashEntryDto[]> {
    return this.callTool<GitStashEntryDto[]>('pm_git_stash_action', { req });
  }

  gitFetchRepo(repoPath: string): Promise<GitFetchItemDto> {
    return this.callTool<GitFetchItemDto>('pm_git_fetch_repo', { repoPath });
  }

  gitFetchAllRepos(): Promise<GitFetchAllResultDto> {
    return this.callTool<GitFetchAllResultDto>('pm_git_fetch_all_repos');
  }

  gitPullBranch(repoPath: string): Promise<string> {
    return this.callTool<string>('pm_git_pull_branch', { repoPath });
  }

  gitPullAllRepos(): Promise<GitBatchSyncAllResultDto> {
    return this.callTool<GitBatchSyncAllResultDto>('pm_git_pull_all_repos');
  }

  gitPushBranch(repoPath: string): Promise<string> {
    return this.callTool<string>('pm_git_push_branch', { repoPath });
  }

  gitPushAllRepos(): Promise<GitBatchSyncAllResultDto> {
    return this.callTool<GitBatchSyncAllResultDto>('pm_git_push_all_repos');
  }

  gitPreviewMergeChain(req: GitMergeChainPreviewReq): Promise<GitMergeChainPreviewDto> {
    return this.callTool<GitMergeChainPreviewDto>('pm_git_preview_merge_chain', { req });
  }

  gitExecuteMergeChain(req: GitMergeChainExecuteReq): Promise<GitMergeChainOutcomeDto> {
    return this.callTool<GitMergeChainOutcomeDto>('pm_git_execute_merge_chain', { req });
  }

  gitAutoCommitStatus(repoPath: string): Promise<GitAutoCommitStatusDto> {
    return this.callTool<GitAutoCommitStatusDto>('pm_git_auto_commit_status', { repoPath });
  }

  gitAutoCommitStart(req: GitAutoCommitStartReq): Promise<GitAutoCommitJobDto> {
    return this.callTool<GitAutoCommitJobDto>('pm_git_auto_commit_start', { req });
  }

  gitAutoCommitCancel(repoPath: string): Promise<GitAutoCommitCancelDto> {
    return this.callTool<GitAutoCommitCancelDto>('pm_git_auto_commit_cancel', { repoPath });
  }

  gitAutoCommitDismiss(repoPath: string): Promise<boolean> {
    return this.callTool<boolean>('pm_git_auto_commit_dismiss', { repoPath });
  }

  // 开发步骤专题
  stepsLoadWorkspace(req: StepsWorkspaceReq): Promise<StepsWorkspaceDto> {
    return this.callTool<StepsWorkspaceDto>('pm_steps_load_workspace', { req });
  }

  stepsGetSignature(repoPath: string): Promise<StepsSignatureDto> {
    return this.callTool<StepsSignatureDto>('pm_steps_get_signature', { repoPath });
  }

  stepsReadDoc(req: StepsDocReadReq): Promise<StepsDocReadDto> {
    return this.callTool<StepsDocReadDto>('pm_steps_read_doc', { req });
  }

  stepsReadLocalAsset(req: StepsLocalAssetReq): Promise<string | null> {
    return this.callTool<string | null>('pm_steps_read_local_asset', { req });
  }

  // 文件管理与预览专题
  filesListDir(req: FilesListDirReq): Promise<FilesListDirDto> {
    return this.callTool<FilesListDirDto>('pm_files_list_dir', { req });
  }

  filesGetGitBadges(repoPath: string): Promise<FilesGitBadgesDto> {
    return this.callTool<FilesGitBadgesDto>('pm_files_get_git_badges', { repoPath });
  }

  filesReadFile(req: FilesReadReq): Promise<FilesReadDto> {
    return this.callTool<FilesReadDto>('pm_files_read_file', { req });
  }

  filesSaveFile(req: FilesSaveReq): Promise<FilesSaveOutcomeDto> {
    return this.callTool<FilesSaveOutcomeDto>('pm_files_save_file', { req });
  }

  filesCreateEntry(req: FilesCreateReq): Promise<FilesEntryDto> {
    return this.callTool<FilesEntryDto>('pm_files_create_entry', { req });
  }

  filesRenameEntry(req: FilesRenameReq): Promise<FilesEntryDto> {
    return this.callTool<FilesEntryDto>('pm_files_rename_entry', { req });
  }

  filesOpenInExplorer(req: FilesPathReq): Promise<void> {
    return this.callTool<void>('pm_files_open_in_explorer', { req });
  }

  filesRevealInExplorer(req: FilesPathReq): Promise<void> {
    return this.callTool<void>('pm_files_reveal_in_explorer', { req });
  }

  filesOpenInTerminal(req: FilesPathReq): Promise<void> {
    return this.callTool<void>('pm_files_open_in_terminal', { req });
  }

  filesFuzzySearch(req: FilesFuzzySearchReq): Promise<FilesFuzzySearchDto> {
    return this.callTool<FilesFuzzySearchDto>('pm_files_fuzzy_search', { req });
  }

  filesContentSearch(req: FilesContentSearchReq): Promise<FilesContentSearchDto> {
    return this.callTool<FilesContentSearchDto>('pm_files_content_search', { req });
  }

  filesResolveCodeLocation(req: FilesResolveLocationReq): Promise<FilesResolvedLocationDto | null> {
    return this.callTool<FilesResolvedLocationDto | null>('pm_files_resolve_code_location', {
      req,
    });
  }

  // 统一导航栈、命令面板与快捷键
  navPush(target: NavigationTarget): Promise<NavStateDto> {
    return this.callTool<NavStateDto>('pm_nav_push', { target });
  }

  navBack(): Promise<NavMoveResultDto> {
    return this.callTool<NavMoveResultDto>('pm_nav_back');
  }

  navForward(): Promise<NavMoveResultDto> {
    return this.callTool<NavMoveResultDto>('pm_nav_forward');
  }

  navState(): Promise<NavStateDto> {
    return this.callTool<NavStateDto>('pm_nav_state');
  }

  paletteCommands(req: PaletteQueryReq): Promise<PaletteEntryDto[]> {
    return this.callTool<PaletteEntryDto[]>('pm_palette_commands', { req });
  }

  paletteCrossSearch(req: PaletteQueryReq): Promise<PaletteEntryDto[]> {
    return this.callTool<PaletteEntryDto[]>('pm_palette_cross_search', { req });
  }

  shortcutsList(): Promise<ShortcutEntryDto[]> {
    return this.callTool<ShortcutEntryDto[]>('pm_shortcuts_list');
  }

  // .agents 技能中心
  skillsScan(req: SkillsScanReq): Promise<SkillsScanReportDto> {
    return this.callTool<SkillsScanReportDto>('pm_skills_scan', { req });
  }

  skillsPreflight(req: SkillsPreflightReq): Promise<SkillPreflightDto[]> {
    return this.callTool<SkillPreflightDto[]>('pm_skills_preflight', { req });
  }

  skillsInstallOne(req: SkillTargetReq): Promise<SkillsScanReportDto> {
    return this.callTool<SkillsScanReportDto>('pm_skills_install_one', { req });
  }

  skillsInstallAllMissing(req: SkillsScanReq): Promise<SkillsInstallBatchResultDto> {
    return this.callTool<SkillsInstallBatchResultDto>('pm_skills_install_all_missing', { req });
  }

  skillsPreviewUpdate(req: SkillTargetReq): Promise<SkillUpdatePreviewDto> {
    return this.callTool<SkillUpdatePreviewDto>('pm_skills_preview_update', { req });
  }

  skillsApplyUpdate(req: SkillTargetReq): Promise<SkillBackupActionResultDto> {
    return this.callTool<SkillBackupActionResultDto>('pm_skills_apply_update', { req });
  }

  skillsRollback(req: SkillTargetReq): Promise<SkillBackupActionResultDto> {
    return this.callTool<SkillBackupActionResultDto>('pm_skills_rollback', { req });
  }

  skillsCreateCustom(req: SkillCreateCustomReq): Promise<SkillsScanReportDto> {
    return this.callTool<SkillsScanReportDto>('pm_skills_create_custom', { req });
  }

  // AGY 插件模式由宿主会话承担 AI 对话与模型配置，绝不经 MCP 暴露本地 DPAPI 凭据
  private rejectBuiltinAiOnly(): Promise<never> {
    return Promise.reject(
      new Error('AGY 插件模式直接使用 Antigravity 宿主对话，不启用内置 API Key 调度'),
    );
  }

  aiGetOverview(): Promise<AiOverviewDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiSaveProfile(_req: AiSaveProfileReq): Promise<AiOverviewDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiDeleteProfile(_profileId: string): Promise<AiOverviewDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiSetDefaultProfile(_profileId: string): Promise<AiOverviewDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiSetProfileSecret(_req: AiSetSecretReq): Promise<AiOverviewDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiProbeProfile(_profileId: string): Promise<AiProbeResultDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiStartWorkflow(_req: AiStartWorkflowReq): Promise<AiWorkflowStartDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiCancelRun(_runId: string): Promise<boolean> {
    return Promise.resolve(false);
  }

  aiParseCommitMessage(_raw: string): Promise<AiParsedCommitMsgDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiChatLoad(_repoPath: string): Promise<AiChatStoreDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiChatNewSession(_repoPath: string): Promise<AiChatStoreDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiChatSelectSession(_repoPath: string, _sessionId: string): Promise<AiChatStoreDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiChatClearSession(_repoPath: string): Promise<AiChatStoreDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiChatSend(_req: AiChatSendReq): Promise<AiChatSendResultDto> {
    return this.rejectBuiltinAiOnly();
  }

  aiExtractReplyLinks(_repoPath: string, _text: string): Promise<AiReplyLinkDto[]> {
    return Promise.resolve([]);
  }

  subscribeAiStream(_handler: (event: AiStreamEventPayload) => void): () => void {
    return () => {};
  }
}
