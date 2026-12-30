export type CacheLoadMode = 'normal' | 'prefer_cache' | 'force_refresh';

export interface StepsWorkspaceReq {
  repoPath: string;
  forceRefresh?: boolean;
  cacheMode?: CacheLoadMode;
}

export interface StepsDocReadReq {
  repoPath: string;
  relPath: string;
}

export interface StepsLocalAssetReq {
  repoPath: string;
  baseRelPath: string;
  assetHref: string;
}

export interface StepsSignatureDto {
  found: boolean;
  signature: string;
  checkedAt: string;
}

export interface StepsBranchSummaryDto {
  branchName: string | null;
  isCurrent: boolean;
  ahead: number;
  behind: number;
  mergedShortOid: string | null;
  mergedSubject: string | null;
}

export interface StepsTaskCommitDto {
  oid: string;
  shortOid: string;
  subject: string;
  body: string;
  dateShort: string;
}

export interface StepsSubTaskDto {
  id: string;
  plan: string;
  result: string;
  record: string;
  commits: StepsTaskCommitDto[];
}

export type StepsDocKindKey = 'plan' | 'research' | 'report' | 'design';

export interface StepsDocRefDto {
  title: string;
  relPath: string;
  kind: StepsDocKindKey;
  kindLabel: string;
  stepId: number | null;
  segmentId: string | null;
}

export type StepStatusKey = 'completed' | 'in_progress' | 'planned' | 'skipped';

export interface StepsSegmentDto {
  id: string;
  stepId: number;
  title: string;
  dirName: string;
  readmeRelPath: string | null;
  status: StepStatusKey;
  statusLabel: string;
  summary: string;
  resultSummary: string;
  planMd: string;
  resultMd: string;
  planDocPath: string | null;
  tasks: StepsSubTaskDto[];
  docs: StepsDocRefDto[];
  git: StepsBranchSummaryDto | null;
}

export interface StepsStepDto {
  id: number;
  title: string;
  milestone: string | null;
  dirName: string;
  readmeRelPath: string | null;
  status: StepStatusKey;
  statusLabel: string;
  summary: string;
  updatedAt: string | null;
  planMd: string;
  resultMd: string;
  planDocPath: string | null;
  completedSegments: number;
  totalSegments: number;
  segments: StepsSegmentDto[];
  docs: StepsDocRefDto[];
  git: StepsBranchSummaryDto | null;
}

export interface StepsNextFocusDto {
  stepId: number;
  stepTitle: string;
  segmentId: string;
  segmentTitle: string;
  summary: string;
  planDocPath: string | null;
}

export interface StepsStatsDto {
  totalSteps: number;
  completedSteps: number;
  inProgressSteps: number;
  plannedSteps: number;
  totalSegments: number;
  completedSegments: number;
  inProgressSegments: number;
  plannedSegments: number;
  totalSubtasks: number;
  progressPct: number;
  openFixes: number;
  partialFixes: number;
  closedFixes: number;
  totalExtensions: number;
  promotedExtensions: number;
  totalNotes: number;
  nextFocus: StepsNextFocusDto | null;
}

export type FixStatusKey = 'open' | 'partial' | 'closed';

export interface StepsFixDto {
  id: string;
  priority: string;
  category: string;
  status: FixStatusKey;
  statusLabel: string;
  titleAndSymptom: string;
  locations: string[];
  conclusion: string;
}

export interface StepsExtensionBulletDto {
  label: string;
  text: string;
}

export interface StepsExtensionDto {
  id: number;
  title: string;
  group: string;
  status: string;
  relations: string;
  bullets: StepsExtensionBulletDto[];
  refIds: number[];
}

export interface StepsPromotedExtDto {
  id: string;
  title: string;
  promotedTo: string;
  date: string;
}

export interface StepsNoteStepRefDto {
  stepId: number;
  stepTitle: string;
  stepCompleted: boolean;
  segmentId: string | null;
}

export interface StepsNoteDto {
  title: string;
  relPath: string;
  kind: StepsDocKindKey;
  kindLabel: string;
  topicGroup: string;
  topicPath?: string[];
  fromNotesRoot?: boolean;
  sortOrder?: number | null;
  stepId: number | null;
  stepTitle: string | null;
  stepCompleted: boolean;
  segmentId: string | null;
  stepRefs?: StepsNoteStepRefDto[];
}

export interface StepsGitContextDto {
  isGitRepo: boolean;
  currentBranch: string | null;
  currentStepId: number | null;
  currentSegmentId: string | null;
}

export interface StepsWorkspaceDto {
  found: boolean;
  rootPath: string;
  stepsRootRel: string;
  roadmapRelPath: string | null;
  fixesRelPath: string | null;
  extensionsRelPath: string | null;
  title: string;
  subtitle: string;
  updatedAt: string | null;
  currentStep: number | null;
  nextSegment: string | null;
  signature: string;
  stats: StepsStatsDto;
  steps: StepsStepDto[];
  fixes: StepsFixDto[];
  extensions: StepsExtensionDto[];
  promotedExtensions: StepsPromotedExtDto[];
  notes: StepsNoteDto[];
  noteFolderReadmes?: Record<string, string>;
  noteFolderOrders?: Record<string, number>;
  gitContext: StepsGitContextDto;
  cacheHit?: boolean;
  cacheSource?: string;
  cachedAtMs?: number;
  cacheStale?: boolean;
}

export interface StepsTocHeadingDto {
  depth: number;
  text: string;
  slug: string;
}

export interface StepsDocReadDto {
  relPath: string;
  absPath: string;
  name: string;
  size: number;
  truncated: boolean;
  hasFrontmatter: boolean;
  body: string;
  raw: string;
  toc: StepsTocHeadingDto[];
}
