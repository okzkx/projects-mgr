export type HostKind = 'tauri' | 'agy' | 'dsh' | 'codex' | 'web';

export type HostAiMode = 'builtin' | 'host_session' | 'disabled';

export type ShortcutProfile = 'desktop_full' | 'embedded_safe';

export interface HostPromptDispatchPayload {
  title: string;
  prompt: string;
  projectPath?: string;
  /** 'context' 附带为下一条用户消息的上下文胶囊；'message' 直接向宿主对话发送工作流指令 */
  mode?: 'message' | 'context';
}

/**
 * 宿主能力桥接接口：
 * 统一抽象独立桌面窗体与嵌入宿主（AGY / DSH / Codex）在原生对话框、
 * 窗体标题、主题 CSS 变量接管、快捷键档位、侧栏开文件与 AI 协同模式上的差异。
 */
export interface HostBridge {
  readonly hostKind: HostKind;
  readonly aiMode: HostAiMode;
  readonly shortcutProfile: ShortcutProfile;
  readonly canPickDirectory: boolean;
  readonly canControlWindow: boolean;
  readonly canToggleTheme: boolean;
  readonly canZoomUi: boolean;
  readonly canSendMessage?: boolean;
  pickDirectory(title?: string, defaultPath?: string, signal?: AbortSignal): Promise<string | null>;
  setWindowTitle(title: string): Promise<void>;
  setUiZoom?(zoom: number): Promise<number>;
  minimizeWindow?(): Promise<void>;
  toggleMaximizeWindow?(): Promise<boolean>;
  closeWindow?(): Promise<void>;
  forceCloseWindow?(): Promise<void>;
  isWindowMaximized?(): Promise<boolean>;
  subscribeWindowMaximized?(cb: (maximized: boolean) => void): () => void;
  subscribeWindowCloseGuard?(hasDirty: () => boolean, onBlocked: () => void): () => void;
  dispatchHostPrompt?(payload: HostPromptDispatchPayload): Promise<void>;
  openHostFile?(absPath: string): Promise<boolean>;
  getHostThemeVariables?(): Record<string, string>;
  subscribeHostTheme?(cb: (vars: Record<string, string>) => void): () => void;
  getHostThemeMode?(): 'light' | 'dark' | null;
  subscribeHostThemeMode?(cb: (mode: 'light' | 'dark') => void): () => void;
}
