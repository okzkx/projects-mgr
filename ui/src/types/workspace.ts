export type ActiveTopic = 'steps' | 'git' | 'files';

export type ThemeId = 'light' | 'dark' | 'clean_white';

/** 规范化历史主题键名（旧版 warm_beige 自动无损升迁为 clean_white） */
export function normalizeThemeId(raw: string | undefined | null): ThemeId {
  if (raw === 'dark') return 'dark';
  if (raw === 'clean_white' || raw === 'warm_beige') return 'clean_white';
  return 'light';
}

export type SidebarFilter =
  | 'all'
  | 'active_steps'
  | 'dirty_git'
  | 'sync_pending'
  | 'has_fixes'
  | 'has_steps';

export type SidebarSort =
  | 'default'
  | 'latest_git_commit'
  | 'status_priority'
  | 'recent_opened'
  | 'name_asc';

export interface ProjectEntry {
  path: string;
  name: string;
  pinned: boolean;
  added_at: number;
  last_opened: number;
  note?: string | null;
}

export interface GitSummary {
  is_repo: boolean;
  branch: string | null;
  detached_head: boolean;
  upstream: string | null;
  has_remote?: boolean;
  ahead: number;
  behind: number;
  staged: number;
  unstaged: number;
  untracked: number;
  conflicts: number;
  last_commit_at?: number | null;
  error: string | null;
}

export interface StepsSummary {
  has_steps_dir: boolean;
  roadmap_title: string | null;
  current_step: number | null;
  current_step_title?: string | null;
  next_segment: string | null;
  next_segment_title?: string | null;
  total_steps: number;
  completed_steps: number;
  in_progress_steps?: number;
  total_segments: number;
  completed_segments: number;
  in_progress_segments?: number;
  open_fixes: number;
  error: string | null;
}

export interface ProjectSummary {
  path: string;
  exists: boolean;
  git: GitSummary;
  steps: StepsSummary;
  collected_at_ms: number;
}

export interface ScannedProjectCandidate {
  path: string;
  name: string;
  parent_hint: string | null;
  is_git_repo: boolean;
  has_steps_dir: boolean;
  already_added: boolean;
}

export interface LegacyImportPreview {
  candidates: ProjectEntry[];
  skipped_missing: number;
  sources_found: string[];
}

export interface LegacyImportReport {
  imported_count: number;
  skipped_duplicate: number;
  skipped_missing: number;
  sources_found: string[];
}

export const DEFAULT_UI_ZOOM = 1.0;
export const MIN_UI_ZOOM = 0.8;
export const MAX_UI_ZOOM = 1.5;
export const UI_ZOOM_STEP = 0.1;
export const UI_ZOOM_PRESETS = [0.8, 0.9, 1.0, 1.1, 1.2, 1.25, 1.3, 1.4, 1.5] as const;

export function clampUiZoom(raw: number | undefined | null): number {
  if (typeof raw !== 'number' || !Number.isFinite(raw)) return DEFAULT_UI_ZOOM;
  const clamped = Math.min(MAX_UI_ZOOM, Math.max(MIN_UI_ZOOM, raw));
  return Math.round(clamped * 100) / 100;
}

export interface UiLayoutState {
  window_x: number | null;
  window_y: number | null;
  window_width: number;
  window_height: number;
  maximized: boolean;
  sidebar_collapsed: boolean;
  sidebar_width: number;
  last_selected_project: string | null;
  active_topic: ActiveTopic;
  chat_drawer_open: boolean;
  chat_drawer_width: number;
  theme_id: ThemeId;
  ui_zoom: number;
  sidebar_sort?: SidebarSort;
}

export interface StartupOptions {
  show_version: boolean;
  self_check: boolean;
  target_dir: string | null;
  initial_topic: ActiveTopic | null;
  state_dir: string | null;
  open_file: string | null;
  search_query: string | null;
  git_tab: string | null;
  steps_tab: string | null;
  overview: boolean;
  open_chat: boolean;
  open_settings: string | null;
}

export interface StateSignatureDto {
  revision: number;
  signature: string;
  dirty_projects: string[];
}

export interface WorkspaceSnapshotDto {
  projects: ProjectEntry[];
  summaries: Record<string, ProjectSummary>;
  parent_hints: Record<string, string>;
  last_project: string | null;
  can_undo_remove: boolean;
  state_signature: StateSignatureDto;
}

export interface BootstrapDto {
  version: string;
  data_dir: string;
  startup: StartupOptions;
  ui_state: UiLayoutState;
  workspace: WorkspaceSnapshotDto;
  legacy_preview: LegacyImportPreview;
}

export interface AddProjectResultDto {
  entry: ProjectEntry;
  is_new: boolean;
  workspace: WorkspaceSnapshotDto;
}

export interface BatchAddResultDto {
  added_count: number;
  workspace: WorkspaceSnapshotDto;
}

export interface RemoveProjectResultDto {
  removed: boolean;
  removed_name: string | null;
  workspace: WorkspaceSnapshotDto;
}

export interface ImportLegacyResultDto {
  report: LegacyImportReport;
  workspace: WorkspaceSnapshotDto;
}

export interface ProjectUpdatedEvent {
  kind: 'project_updated';
  path: string;
  summary: ProjectSummary;
  state_signature: StateSignatureDto;
}

export interface SharedCacheStatsDto {
  cacheDir: string;
  repoCount: number;
  entryCount: number;
  totalBytes: number;
  hasSummariesCache: boolean;
}

export interface GitCloneStartReq {
  url: string;
  parentDir: string;
  folderName?: string | null;
  branch?: string | null;
  depth?: number | null;
  recurseSubmodules?: boolean;
  autoAdd?: boolean;
}

export interface GitCloneJobDto {
  jobId: string;
  status: 'running' | 'succeeded' | 'failed' | 'cancelled';
  displayUrl: string;
  targetPath: string;
  folderName: string;
  phase: string;
  progressPct: number | null;
  logLines: string[];
  error: string | null;
  autoAdd: boolean;
  addedProject: ProjectEntry | null;
  startedAt: number;
  finishedAt: number | null;
}

export function pathCompareKey(raw: string | null | undefined): string {
  if (!raw) return '';
  let norm = raw.trim().replace(/\//g, '\\');
  while (norm.length > 1 && norm.endsWith('\\')) {
    if (norm.length === 3 && norm[1] === ':') break;
    norm = norm.slice(0, -1);
  }
  return norm.toLowerCase();
}
