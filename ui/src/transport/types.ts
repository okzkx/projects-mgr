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
  GitAutoCommitCancelDto,
  GitAutoCommitJobDto,
  GitAutoCommitStartReq,
  GitAutoCommitStatusDto,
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

/**
 * 统一通信传输层抽象：
 * 所有前端业务组件必须且只能通过本接口读写后台数据与订阅更新，
 * 未来切换 AGY MCP App（callServerTool）或 DSH HTTP/RPC 仅需替换实现类。
 */
export interface ProjectsMgrTransport {
  // 多项目工作台
  getBootstrap(): Promise<BootstrapDto>;
  listProjects(): Promise<WorkspaceSnapshotDto>;
  getStateSignature(): Promise<StateSignatureDto>;
  probeAllProjects(force: boolean): Promise<WorkspaceSnapshotDto>;
  probeOneProject(path: string, force: boolean): Promise<ProjectSummary>;
  addProject(path: string): Promise<AddProjectResultDto>;
  addProjectsBatch(paths: string[]): Promise<BatchAddResultDto>;
  removeProject(path: string): Promise<RemoveProjectResultDto>;
  undoRemoveProject(): Promise<WorkspaceSnapshotDto>;
  togglePinProject(path: string): Promise<WorkspaceSnapshotDto>;
  selectProject(path: string | null): Promise<WorkspaceSnapshotDto>;
  updateProjectNote(path: string, note: string | null): Promise<WorkspaceSnapshotDto>;
  scanParentDirectory(parentDir: string): Promise<ScannedProjectCandidate[]>;
  previewLegacyImport(): Promise<LegacyImportPreview>;
  importLegacyPlugins(): Promise<ImportLegacyResultDto>;
  getUiState(): Promise<UiLayoutState>;
  saveUiState(uiState: UiLayoutState): Promise<UiLayoutState>;
  getCacheStats(): Promise<SharedCacheStatsDto>;
  clearCache(repoPath?: string | null): Promise<SharedCacheStatsDto>;
  cloneRepoStart(req: GitCloneStartReq): Promise<GitCloneJobDto>;
  cloneRepoStatus(jobId: string): Promise<GitCloneJobDto>;
  cloneRepoCancel(jobId: string): Promise<GitCloneJobDto>;
  subscribeProjectUpdates(handler: (event: ProjectUpdatedEvent) => void): () => void;

  // Git 专题
  gitLoadBundle(req: GitLoadBundleReq): Promise<GitLoadBundleDto>;
  gitGetRepoState(req: GitRepoStateReq): Promise<GitRepoStateDto>;
  gitGetWorkingStatus(repoPath: string): Promise<GitWorkingStatusDto>;
  gitGetWorkingDiff(req: GitWorkingDiffReq): Promise<GitParsedDiffDto>;
  gitStage(req: GitStageReq): Promise<GitWorkingStatusDto>;
  gitUnstage(req: GitStageReq): Promise<GitWorkingStatusDto>;
  gitDiscard(req: GitDiscardReq): Promise<GitWorkingStatusDto>;
  gitCommit(req: GitCommitReq): Promise<string>;
  gitGetHistory(req: GitHistoryReq): Promise<GitCommitHistoryPageDto>;
  gitGetCommitDetail(req: GitCommitDetailReq): Promise<GitCommitDetailDto>;
  gitGetCommitFileDiff(req: GitCommitFileDiffReq): Promise<GitParsedDiffDto>;
  gitCheckoutBranch(req: GitBranchCheckoutReq): Promise<void>;
  gitCreateBranch(req: GitBranchCreateReq): Promise<void>;
  gitDeleteBranch(req: GitBranchDeleteReq): Promise<void>;
  gitStashAction(req: GitStashReq): Promise<GitStashEntryDto[]>;
  gitFetchRepo(repoPath: string): Promise<GitFetchItemDto>;
  gitFetchAllRepos(): Promise<GitFetchAllResultDto>;
  gitPullBranch(repoPath: string): Promise<string>;
  gitPullAllRepos(): Promise<GitBatchSyncAllResultDto>;
  gitPushBranch(repoPath: string): Promise<string>;
  gitPushAllRepos(): Promise<GitBatchSyncAllResultDto>;
  gitPreviewMergeChain(req: GitMergeChainPreviewReq): Promise<GitMergeChainPreviewDto>;
  gitExecuteMergeChain(req: GitMergeChainExecuteReq): Promise<GitMergeChainOutcomeDto>;
  gitAutoCommitStatus(repoPath: string): Promise<GitAutoCommitStatusDto>;
  gitAutoCommitStart(req: GitAutoCommitStartReq): Promise<GitAutoCommitJobDto>;
  gitAutoCommitCancel(repoPath: string): Promise<GitAutoCommitCancelDto>;
  gitAutoCommitDismiss(repoPath: string): Promise<boolean>;

  // 开发步骤专题
  stepsLoadWorkspace(req: StepsWorkspaceReq): Promise<StepsWorkspaceDto>;
  stepsGetSignature(repoPath: string): Promise<StepsSignatureDto>;
  stepsReadDoc(req: StepsDocReadReq): Promise<StepsDocReadDto>;
  stepsReadLocalAsset(req: StepsLocalAssetReq): Promise<string | null>;

  // 文件管理与预览专题
  filesListDir(req: FilesListDirReq): Promise<FilesListDirDto>;
  filesGetGitBadges(repoPath: string): Promise<FilesGitBadgesDto>;
  filesReadFile(req: FilesReadReq): Promise<FilesReadDto>;
  filesSaveFile(req: FilesSaveReq): Promise<FilesSaveOutcomeDto>;
  filesCreateEntry(req: FilesCreateReq): Promise<FilesEntryDto>;
  filesRenameEntry(req: FilesRenameReq): Promise<FilesEntryDto>;
  filesOpenInExplorer(req: FilesPathReq): Promise<void>;
  filesRevealInExplorer(req: FilesPathReq): Promise<void>;
  filesOpenInTerminal(req: FilesPathReq): Promise<void>;
  filesFuzzySearch(req: FilesFuzzySearchReq): Promise<FilesFuzzySearchDto>;
  filesContentSearch(req: FilesContentSearchReq): Promise<FilesContentSearchDto>;
  filesResolveCodeLocation(req: FilesResolveLocationReq): Promise<FilesResolvedLocationDto | null>;

  // 统一导航栈与命令面板 / 跨专题搜索
  navPush(target: NavigationTarget): Promise<NavStateDto>;
  navBack(): Promise<NavMoveResultDto>;
  navForward(): Promise<NavMoveResultDto>;
  navState(): Promise<NavStateDto>;
  paletteCommands(req: PaletteQueryReq): Promise<PaletteEntryDto[]>;
  paletteCrossSearch(req: PaletteQueryReq): Promise<PaletteEntryDto[]>;
  shortcutsList(): Promise<ShortcutEntryDto[]>;

  // .agents 技能中心
  skillsScan(req: SkillsScanReq): Promise<SkillsScanReportDto>;
  skillsPreflight(req: SkillsPreflightReq): Promise<SkillPreflightDto[]>;
  skillsInstallOne(req: SkillTargetReq): Promise<SkillsScanReportDto>;
  skillsInstallAllMissing(req: SkillsScanReq): Promise<SkillsInstallBatchResultDto>;
  skillsPreviewUpdate(req: SkillTargetReq): Promise<SkillUpdatePreviewDto>;
  skillsApplyUpdate(req: SkillTargetReq): Promise<SkillBackupActionResultDto>;
  skillsRollback(req: SkillTargetReq): Promise<SkillBackupActionResultDto>;
  skillsCreateCustom(req: SkillCreateCustomReq): Promise<SkillsScanReportDto>;

  // AI 多通道配置、凭据、工作流与流式事件
  aiGetOverview(): Promise<AiOverviewDto>;
  aiSaveProfile(req: AiSaveProfileReq): Promise<AiOverviewDto>;
  aiDeleteProfile(profileId: string): Promise<AiOverviewDto>;
  aiSetDefaultProfile(profileId: string): Promise<AiOverviewDto>;
  aiSetProfileSecret(req: AiSetSecretReq): Promise<AiOverviewDto>;
  aiProbeProfile(profileId: string): Promise<AiProbeResultDto>;
  aiStartWorkflow(req: AiStartWorkflowReq): Promise<AiWorkflowStartDto>;
  aiCancelRun(runId: string): Promise<boolean>;
  aiParseCommitMessage(raw: string): Promise<AiParsedCommitMsgDto>;
  aiChatLoad(repoPath: string): Promise<AiChatStoreDto>;
  aiChatNewSession(repoPath: string): Promise<AiChatStoreDto>;
  aiChatSelectSession(repoPath: string, sessionId: string): Promise<AiChatStoreDto>;
  aiChatClearSession(repoPath: string): Promise<AiChatStoreDto>;
  aiChatSend(req: AiChatSendReq): Promise<AiChatSendResultDto>;
  aiExtractReplyLinks(repoPath: string, text: string): Promise<AiReplyLinkDto[]>;
  subscribeAiStream(handler: (event: AiStreamEventPayload) => void): () => void;
}
