import type {
  AddProjectResultDto,
  BatchAddResultDto,
  BootstrapDto,
  ImportLegacyResultDto,
  LegacyImportPreview,
  ProjectSummary,
  ProjectUpdatedEvent,
  RemoveProjectResultDto,
  ScannedProjectCandidate,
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
  subscribeProjectUpdates(handler: (event: ProjectUpdatedEvent) => void): () => void;
}
