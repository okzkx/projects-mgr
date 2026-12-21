export type SkillScope = 'user_global' | 'project_local';

export type CoreSkillStatus = 'ready' | 'missing' | 'updatable' | 'locally_customized';

export interface SkillsScanReq {
  repoPath?: string | null;
  scope: SkillScope;
}

export interface SkillsPreflightReq {
  repoPath?: string | null;
  skillNames: string[];
}

export interface SkillTargetReq {
  repoPath?: string | null;
  scope: SkillScope;
  skillName: string;
}

export interface SkillCreateCustomReq {
  repoPath?: string | null;
  scope: SkillScope;
  name: string;
  summaryCn: string;
  triggerHint: string;
}

export interface CoreSkillEntryDto {
  name: string;
  bundledVersion: string;
  summaryCn: string;
  triggerHint: string;
  status: CoreSkillStatus;
  statusLabel: string;
  skillDir: string;
  skillMdPath: string;
  installedVersion: string | null;
  localFiles: string[];
  parseWarning: string | null;
  latestBackupLabel: string | null;
}

export interface CustomSkillEntryDto {
  name: string;
  description: string;
  skillDir: string;
  skillMdPath: string;
  files: string[];
  parseWarning: string | null;
}

export interface SkillsScanSummaryDto {
  readyCount: number;
  missingCount: number;
  updatableCount: number;
  customizedCount: number;
  customCount: number;
}

export interface SkillsScanReportDto {
  scope: SkillScope;
  scopeLabel: string;
  rootDir: string;
  rootExists: boolean;
  coreSkills: CoreSkillEntryDto[];
  customSkills: CustomSkillEntryDto[];
  summary: SkillsScanSummaryDto;
}

export interface SkillPreflightDto {
  skillName: string;
  summaryCn: string;
  triggerHint: string;
  available: boolean;
  foundScope: SkillScope | null;
  userStatus: CoreSkillStatus | null;
  projectStatus: CoreSkillStatus | null;
  recommendedScope: SkillScope;
}

export interface SkillsInstallBatchResultDto {
  installedNames: string[];
  report: SkillsScanReportDto;
}

export interface SkillDiffLineDto {
  kind: 'context' | 'added' | 'removed' | 'meta' | string;
  oldLine: number | null;
  newLine: number | null;
  content: string;
}

export interface SkillDiffHunkDto {
  header: string;
  lines: SkillDiffLineDto[];
}

export interface SkillUpdateFileDiffDto {
  relPath: string;
  changeKind: 'added' | 'modified' | 'removed' | string;
  changeLabel: string;
  additions: number;
  deletions: number;
  hunks: SkillDiffHunkDto[];
}

export interface SkillUpdatePreviewDto {
  skillName: string;
  bundledVersion: string;
  targetDir: string;
  localIsCustomized: boolean;
  totalAdditions: number;
  totalDeletions: number;
  files: SkillUpdateFileDiffDto[];
}

export interface SkillBackupActionResultDto {
  skillName: string;
  backupLabel: string;
  backupDir: string;
  report: SkillsScanReportDto;
}
