export type HostKind = 'tauri' | 'agy' | 'dsh' | 'codex' | 'web';

export type HostAiMode = 'builtin' | 'host_session' | 'disabled';

export type ShortcutProfile = 'desktop_full' | 'embedded_safe';

export interface HostPromptDispatchPayload {
  title: string;
  prompt: string;
  projectPath?: string;
}

/**
 * 宿主能力桥接接口：
 * 统一抽象独立桌面窗体与未来嵌入宿主（AGY / DSH / Codex）在原生对话框、
 * 窗体标题、主题 CSS 变量接管、快捷键档位与 AI 协同模式上的差异。
 */
export interface HostBridge {
  readonly hostKind: HostKind;
  readonly aiMode: HostAiMode;
  readonly shortcutProfile: ShortcutProfile;
  readonly canPickDirectory: boolean;
  readonly canControlWindow: boolean;
  pickDirectory(title?: string, defaultPath?: string): Promise<string | null>;
  setWindowTitle(title: string): Promise<void>;
  dispatchHostPrompt?(payload: HostPromptDispatchPayload): Promise<void>;
  getHostThemeVariables?(): Record<string, string>;
  subscribeHostTheme?(cb: (vars: Record<string, string>) => void): () => void;
}
