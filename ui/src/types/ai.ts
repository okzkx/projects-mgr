import type { NavigationTarget } from './files';

export type AiProviderKind = 'local_cli' | 'open_ai_compat' | 'anthropic';

export type CliStreamFormat = 'plain_text' | 'stream_json';

export type AiTaskKind =
  | 'step_init'
  | 'step_work'
  | 'step_finish'
  | 'step_design'
  | 'git_auto_commit';

export type AiTaskStatus = 'running' | 'succeeded' | 'failed' | 'cancelled';

export type AiWorkflowKind =
  | 'step_init'
  | 'step_design'
  | 'step_work'
  | 'step_finish'
  | 'git_auto_commit'
  | 'git_commit_msg'
  | 'git_diff_explain';

export interface DetectedCliDto {
  binaryName: string;
  displayName: string;
  available: boolean;
  resolvedPath: string | null;
}

export interface AiProfileDto {
  id: string;
  name: string;
  kind: AiProviderKind;
  kindLabel: string;
  cliCommand: string;
  cliArgsTemplate: string[];
  cliStreamFormat: CliStreamFormat;
  baseUrl: string;
  model: string;
  temperature: number;
  timeoutSecs: number;
  httpProxy: string | null;
  secretMode: 'none' | 'env_var' | 'dpapi_key' | string;
  envVarName: string | null;
  secretLabel: string;
  secretConfigured: boolean;
}

export interface AiTaskRecordDto {
  id: string;
  projectPath: string;
  kind: AiTaskKind;
  kindLabel: string;
  label: string;
  targetId: string;
  status: AiTaskStatus;
  statusLabel: string;
  startedAt: string;
  finishedAt: string | null;
  outputPreview: string;
  errorSummary: string | null;
}

export interface AiRunLogEntryDto {
  timestamp: string;
  projectDir: string;
  profileId: string;
  profileName: string;
  kind: AiProviderKind;
  status: string;
  elapsedMs: number;
  outputPreview: string;
}

export interface AiOverviewDto {
  defaultCliProfileId: string | null;
  defaultApiProfileId: string | null;
  profiles: AiProfileDto[];
  detectedClis: DetectedCliDto[];
  recentTasks: AiTaskRecordDto[];
  recentLogs: AiRunLogEntryDto[];
}

export interface AiSaveProfileReq {
  id: string;
  name: string;
  kind: AiProviderKind;
  cliCommand: string;
  cliArgsTemplate: string[];
  cliStreamFormat: CliStreamFormat;
  baseUrl: string;
  model: string;
  temperature?: number | null;
  timeoutSecs?: number | null;
  httpProxy?: string | null;
  setAsDefault?: boolean;
}

export interface AiSetSecretReq {
  profileId: string;
  mode: 'none' | 'env_var' | 'dpapi_key';
  value?: string | null;
}

export interface AiProbeResultDto {
  ok: boolean;
  latencyMs: number;
  summary: string;
}

export interface AiStartWorkflowReq {
  repoPath: string;
  kind: AiWorkflowKind;
  profileId?: string | null;
  targetId?: string | null;
  title?: string | null;
  summary?: string | null;
  stepContext?: string | null;
  filePath?: string | null;
  diffText?: string | null;
  normalizeExisting?: boolean;
  pushAfter?: boolean;
}

export interface AiWorkflowStartDto {
  runId: string;
  kind: AiWorkflowKind | string;
  title: string;
  profileName: string;
  promptPreview: string;
}

export interface AiParsedCommitMsgDto {
  subject: string;
  body: string;
  fullMessage: string;
}

export interface AiStreamEventPayload {
  kind: 'ai_stream';
  run_id: string;
  stream_kind: 'started' | 'stage' | 'chunk' | 'finished' | 'failed' | 'cancelled' | string;
  text: string | null;
  elapsed_ms: number | null;
}

export type ChatRole = 'user' | 'assistant';

export type ChatContextKind =
  | 'file'
  | 'code_selection'
  | 'git_diff'
  | 'git_commit'
  | 'step_segment'
  | 'fix_item';

export interface ChatContextChipInput {
  id: string;
  kind: ChatContextKind;
  label: string;
  detail: string;
  content: string;
}

export interface AiReplyLinkDto {
  kind: 'file' | 'commit' | 'step' | string;
  tag: string;
  label: string;
  target: NavigationTarget;
}

export interface AiChatMessageDto {
  id: string;
  role: ChatRole;
  text: string;
  contextLabels: string[];
  timestamp: string;
  replyLinks: AiReplyLinkDto[];
}

export interface AiChatSessionDto {
  id: string;
  title: string;
  updatedAt: string;
  messages: AiChatMessageDto[];
}

export interface AiChatStoreDto {
  projectPath: string;
  activeSessionId: string | null;
  sessions: AiChatSessionDto[];
}

export interface AiChatSendReq {
  repoPath: string;
  message: string;
  chips: ChatContextChipInput[];
  profileId?: string | null;
}

export interface AiChatSendResultDto {
  runId: string;
  profileName: string;
  truncated: boolean;
  store: AiChatStoreDto;
}
