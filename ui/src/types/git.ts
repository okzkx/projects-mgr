// Git 专题前后端纯 JSON 契约（与 src/service/git.rs 100% 对齐）

export type GitCacheLoadMode = 'normal' | 'prefer_cache' | 'force_refresh';

export interface GitLoadBundleReq {
  repoPath: string;
  refName?: string | null;
  search?: string | null;
  filePath?: string | null;
  historyLimit?: number | null;
  watchFilePath?: string | null;
  cacheMode?: GitCacheLoadMode;
  forceRefresh?: boolean;
}

export interface GitWorkingDiffReq {
  repoPath: string;
  filePath: string;
  origPath?: string | null;
  staged: boolean;
  untracked: boolean;
  ignoreWhitespace: boolean;
}

export interface GitStageReq {
  repoPath: string;
  paths: string[];
  all: boolean;
}

export interface GitDiscardReq {
  repoPath: string;
  paths: string[];
  untracked: boolean;
}

export interface GitCommitReq {
  repoPath: string;
  message: string;
  amend: boolean;
}

export interface GitHistoryReq {
  repoPath: string;
  refName?: string | null;
  search?: string | null;
  filePath?: string | null;
  skip?: number | null;
  limit?: number | null;
}

export interface GitCommitDetailReq {
  repoPath: string;
  hash: string;
}

export interface GitCommitFileDiffReq {
  repoPath: string;
  hash: string;
  filePath: string;
  origPath?: string | null;
  ignoreWhitespace: boolean;
}

export interface GitBranchCheckoutReq {
  repoPath: string;
  name: string;
  isRemote: boolean;
}

export interface GitBranchCreateReq {
  repoPath: string;
  name: string;
  checkout: boolean;
}

export interface GitBranchDeleteReq {
  repoPath: string;
  name: string;
}

export interface GitStashReq {
  repoPath: string;
  action: 'push' | 'apply' | 'pop' | 'drop';
  index?: number | null;
  refName?: string | null;
  message?: string | null;
  includeUntracked?: boolean | null;
}

export interface GitMergeChainPreviewReq {
  repoPath: string;
  source?: string | null;
  target?: string | null;
  cutoffCommit?: string | null;
}

export interface GitMergeChainExecuteReq {
  repoPath: string;
  sourceBranch: string;
  targetBase: string;
  cutoffCommit?: string | null;
  mergeMode: 'no_ff' | 'ff';
  mergeMessage: string;
  deleteSourceBranch: boolean;
  pushTarget: boolean;
  autoStashDirty: boolean;
}

export interface GitRepoStateReq {
  repoPath: string;
  watchFilePath?: string | null;
}

export interface GitBranchInfoDto {
  name: string;
  sha: string;
  isCurrent: boolean;
  isRemote: boolean;
  upstream: string | null;
  subject: string;
}

export interface GitTagInfoDto {
  name: string;
  sha: string;
}

export interface GitStashEntryDto {
  index: number;
  ref: string;
  message: string;
  relDate: string;
}

export interface GitWorktreeEntryDto {
  path: string;
  name: string;
  branch: string;
  head: string;
  isBare: boolean;
  isCurrent: boolean;
}

export interface GitPushTargetDto {
  remote: string;
  remoteBranch: string;
  hasUpstream: boolean;
}

export interface GitRepoOverviewDto {
  repoPath: string;
  name: string;
  branch: string;
  isDetached: boolean;
  hasCommits: boolean;
  headHash: string;
  headFullHash: string;
  upstream: string;
  ahead: number;
  behind: number;
  remotes: string[];
  pushTarget: GitPushTargetDto | null;
  isWorktree: boolean;
  activeOperation: string | null;
  localBranches: GitBranchInfoDto[];
  remoteBranches: GitBranchInfoDto[];
  tags: GitTagInfoDto[];
  stashes: GitStashEntryDto[];
  worktrees: GitWorktreeEntryDto[];
  stepContext?: GitStepContextDto | null;
}

export interface GitStepContextDto {
  stepId: number | null;
  segmentId: string | null;
  branchName: string | null;
}

export interface GitCommitStepBadgeDto {
  kind: 'step_merge' | 'segment_merge' | 'task';
  label: string;
  stepId: number;
  segmentId: string | null;
  taskId: string | null;
}

export type GitWorkingSection = 'staged' | 'unstaged' | 'untracked' | 'conflicted';

export interface GitWorkingFileDto {
  path: string;
  origPath: string | null;
  status: string;
  section: GitWorkingSection;
  additions: number;
  deletions: number;
  isBinary: boolean;
  absPath: string;
}

export interface GitWorkingCountsDto {
  staged: number;
  unstaged: number;
  untracked: number;
  conflicted: number;
  total: number;
}

export interface GitWorkingStatusDto {
  repoPath: string;
  staged: GitWorkingFileDto[];
  unstaged: GitWorkingFileDto[];
  untracked: GitWorkingFileDto[];
  conflicted: GitWorkingFileDto[];
  counts: GitWorkingCountsDto;
  lastCommitMessage: string | null;
}

export interface GitRefBadgeDto {
  type: 'head' | 'branch' | 'remote' | 'tag';
  label: string;
  isCurrent: boolean;
}

export interface GitCommitSummaryDto {
  hash: string;
  shortHash: string;
  parents: string[];
  authorName: string;
  authorEmail: string;
  authorTimestamp: number;
  relDate: string;
  refs: GitRefBadgeDto[];
  subject: string;
  stepBadges?: GitCommitStepBadgeDto[];
}

export interface GitCommitHistoryPageDto {
  repoPath: string;
  commits: GitCommitSummaryDto[];
  hasMore: boolean;
  skip: number;
}

export interface GitCommitFullMetaDto {
  hash: string;
  shortHash: string;
  parents: string[];
  authorName: string;
  authorEmail: string;
  authorDate: string;
  relDate: string;
  refs: GitRefBadgeDto[];
  subject: string;
  body: string;
  stepBadges?: GitCommitStepBadgeDto[];
}

export interface GitCommitFileDto {
  path: string;
  origPath: string | null;
  status: string;
  additions: number;
  deletions: number;
  isBinary: boolean;
  absPath: string;
}

export interface GitCommitStatsDto {
  filesChanged: number;
  insertions: number;
  deletions: number;
}

export interface GitCommitDetailDto {
  repoPath: string;
  commit: GitCommitFullMetaDto;
  files: GitCommitFileDto[];
  stats: GitCommitStatsDto;
}

export interface GitInlineSpanDto {
  text: string;
  changed: boolean;
}

export interface GitDiffLineDto {
  type: 'add' | 'del' | 'ctx' | 'meta';
  oldLine: number | null;
  newLine: number | null;
  content: string;
  spans: GitInlineSpanDto[];
}

export interface GitDiffHunkDto {
  header: string;
  oldStart: number;
  newStart: number;
  lines: GitDiffLineDto[];
}

export interface GitParsedDiffDto {
  repoPath: string;
  hash: string | null;
  filePath: string;
  origPath: string | null;
  staged: boolean | null;
  untracked: boolean | null;
  absPath: string;
  isBinary: boolean;
  truncated: boolean;
  totalBytes: number;
  additions: number;
  deletions: number;
  hunks: GitDiffHunkDto[];
}

export interface GitRepoStateDto {
  repoPath: string;
  repoSignature: string;
  historyToken: string;
  workingToken: string;
  dirtyCount: number;
  checkedAt: number;
}

export interface GitLoadBundleDto {
  isGitRepo: boolean;
  repoRoot: string | null;
  overview: GitRepoOverviewDto | null;
  status: GitWorkingStatusDto | null;
  history: GitCommitHistoryPageDto;
  repoState: GitRepoStateDto | null;
  cacheHit?: boolean;
  cacheSource?: string;
  cachedAtMs?: number;
  cacheStale?: boolean;
}

export interface GitFetchItemDto {
  repoPath: string;
  status: 'fetched' | 'skipped_no_remote' | 'failed';
  message: string;
}

export interface GitFetchAllResultDto {
  fetched: number;
  skipped: number;
  failed: number;
  items: GitFetchItemDto[];
}

export interface GitBatchSyncItemDto {
  repoPath: string;
  repoName: string;
  status: 'synced' | 'skipped' | 'failed';
  message: string;
}

export interface GitBatchSyncAllResultDto {
  synced: number;
  skipped: number;
  failed: number;
  items: GitBatchSyncItemDto[];
}

export interface GitMergeChainPreviewDto {
  repoPath: string;
  sourceBranch: string;
  detectedBase: string;
  candidateBases: string[];
  cutoffCommit: string | null;
  cutoffShort: string;
  cutoffSubject: string;
  commitsToMerge: GitCommitSummaryDto[];
  remainingCommits: GitCommitSummaryDto[];
  needsRebase: boolean;
  hasDirtyWorktree: boolean;
  potentialConflictFiles: string[];
  defaultMergeTitle: string;
  warnings: string[];
  pushRemote: string;
  canDeleteSource: boolean;
  canExecute: boolean;
}

export interface GitMergeChainOutcomeDto {
  mergedHead: string;
  deletedSource: boolean;
  pushedTarget: boolean;
  remainingRebased: number;
  summary: string;
}

export interface GitAutoCommitStartReq {
  repoPath: string;
  branch?: string | null;
  split?: boolean;
  push?: boolean;
}

export interface GitAutoCommitJobDto {
  id: string;
  repoPath: string;
  branch: string;
  status: 'running' | 'succeeded' | 'failed' | 'cancelled';
  split: boolean;
  push: boolean;
  startedAt: number;
  finishedAt: number | null;
  phase: string;
  stepCount: number;
  commitsCreated: number;
  remainingDirty: number | null;
  summary: string;
  error: string | null;
  conversationId: string | null;
}

export interface GitAutoCommitStatusDto {
  available: boolean;
  cliBin: string | null;
  cliSource: string;
  job: GitAutoCommitJobDto | null;
}

export interface GitAutoCommitCancelDto {
  cancelled: boolean;
  job: GitAutoCommitJobDto | null;
}
