import type { ActiveTopic } from './workspace';

export type StepsSubTabWire = 'roadmap' | 'fixes' | 'extensions' | 'notes';

/** 与纯 Rust `crate::navigation::NavigationTarget` 严格对齐 */
export type NavigationTarget =
  | { kind: 'overview' }
  | { kind: 'project_topic'; project_path: string; topic: ActiveTopic }
  | {
      kind: 'step_segment';
      project_path: string;
      step_id: number;
      segment_id: string | null;
      highlight_task: string | null;
    }
  | { kind: 'step_doc'; project_path: string; rel_path: string }
  | { kind: 'step_registry'; project_path: string; sub_tab: StepsSubTabWire }
  | {
      kind: 'git_commit';
      project_path: string;
      oid: string | null;
      branch_filter: string | null;
      file_filter: string | null;
    }
  | { kind: 'git_change_file'; project_path: string; rel_path: string }
  | {
      kind: 'file_location';
      project_path: string;
      rel_path: string;
      line: number | null;
      open_in_split: boolean;
    };

export interface FilesListDirReq {
  repoPath: string;
  relDir: string;
  showHidden?: boolean;
}

export interface FilesEntryDto {
  name: string;
  relPath: string;
  isDir: boolean;
  sizeBytes: number;
  isHidden: boolean;
  ext: string | null;
  gitBadge: string | null;
}

export interface FilesListDirDto {
  relDir: string;
  entries: FilesEntryDto[];
}

export interface FilesGitBadgesDto {
  isRepo: boolean;
  files: Record<string, string>;
  dirs: Record<string, string>;
}

export interface FilesReadReq {
  repoPath: string;
  relPath: string;
}

export type FilePreviewKindKey = 'code' | 'markdown' | 'csv' | 'image' | 'binary' | 'too_large';

export interface FilesReadDto {
  relPath: string;
  absPath: string;
  name: string;
  ext: string | null;
  language: string;
  sizeBytes: number;
  mtimeMs: number;
  kind: FilePreviewKindKey;
  kindLabel: string;
  content: string | null;
  imageDataUrl: string | null;
  delimiter: string | null;
  truncated: boolean;
  lineCount: number;
  stepsBackTarget: NavigationTarget | null;
}

export interface FilesSaveReq {
  repoPath: string;
  relPath: string;
  content: string;
  expectedMtimeMs: number;
  forceOverwrite?: boolean;
}

export interface FilesSaveOutcomeDto {
  status: 'saved' | 'conflict';
  newMtimeMs: number | null;
  diskMtimeMs: number | null;
}

export interface FilesCreateReq {
  repoPath: string;
  parentRelDir: string;
  name: string;
  isDir: boolean;
}

export interface FilesRenameReq {
  repoPath: string;
  relPath: string;
  newName: string;
}

export interface FilesPathReq {
  repoPath: string;
  relPath: string;
}

export interface FilesFuzzySearchReq {
  repoPath: string;
  query: string;
  limit?: number;
}

export interface FilesFuzzyMatchDto {
  relPath: string;
  fileName: string;
  score: number;
}

export interface FilesFuzzySearchDto {
  matches: FilesFuzzyMatchDto[];
  totalIndexed: number;
  truncated: boolean;
}

export interface FilesContentSearchReq {
  repoPath: string;
  query: string;
  caseSensitive?: boolean;
  useRegex?: boolean;
  maxMatches?: number;
}

export interface FilesContentMatchLineDto {
  lineNumber: number;
  colStart: number;
  before: string;
  matched: string;
  after: string;
}

export interface FilesContentMatchFileDto {
  relPath: string;
  fileName: string;
  matches: FilesContentMatchLineDto[];
}

export interface FilesContentSearchDto {
  files: FilesContentMatchFileDto[];
  totalMatches: number;
  scannedFiles: number;
  truncated: boolean;
}

export interface FilesResolveLocationReq {
  repoPath: string;
  rawRef: string;
  baseRelPath?: string | null;
}

export interface FilesResolvedLocationDto {
  relPath: string;
  line: number | null;
}
