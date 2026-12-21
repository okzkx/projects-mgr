import {
  applyDocumentTheme,
  applyHostFonts,
  applyHostStyleVariables,
  type App as McpApp,
} from '@modelcontextprotocol/ext-apps';
import { z } from 'zod';
import type { HostAiMode, HostBridge, HostPromptDispatchPayload } from './types';

type McpHostContext = ReturnType<McpApp['getHostContext']>;

const ToggleAuxPaneResultSchema = z
  .object({
    isError: z.boolean().optional(),
  })
  .passthrough();

function toFileUri(absPath: string): string {
  const normalized = absPath.replace(/\\/g, '/').trim();
  if (/^[a-zA-Z]:\//.test(normalized)) {
    return `file:///${encodeURI(normalized)}`;
  }
  if (normalized.startsWith('/')) {
    return `file://${encodeURI(normalized)}`;
  }
  return `file:///${encodeURI(normalized)}`;
}

function extractThemeVars(ctx: McpHostContext): Record<string, string> {
  const raw = ctx?.styles?.variables;
  if (!raw || typeof raw !== 'object') return {};
  const vars: Record<string, string> = {};
  for (const [key, val] of Object.entries(raw)) {
    if (typeof val === 'string' && val.trim().length > 0) {
      vars[key] = val;
    }
  }
  if (vars['--color-background-primary']) {
    vars['--pm-host-bg-primary'] = vars['--color-background-primary'];
  }
  if (vars['--color-background-secondary']) {
    vars['--pm-host-bg-secondary'] = vars['--color-background-secondary'];
  }
  if (vars['--color-background-tertiary']) {
    vars['--pm-host-bg-tertiary'] = vars['--color-background-tertiary'];
  }
  if (vars['--color-text-primary']) {
    vars['--pm-host-fg-primary'] = vars['--color-text-primary'];
  }
  if (vars['--color-text-secondary']) {
    vars['--pm-host-fg-secondary'] = vars['--color-text-secondary'];
  }
  if (vars['--color-text-tertiary']) {
    vars['--pm-host-fg-muted'] = vars['--color-text-tertiary'];
  }
  if (vars['--color-border-primary']) {
    vars['--pm-host-border-primary'] = vars['--color-border-primary'];
  }
  if (vars['--color-border-secondary']) {
    vars['--pm-host-border-secondary'] = vars['--color-border-secondary'];
  }
  if (vars['--color-text-info']) {
    vars['--pm-host-accent'] = vars['--color-text-info'];
  }
  return vars;
}

/**
 * Antigravity MCP Apps 宿主桥接实现：
 * 统一封装宿主浅/深主题跟随、窄屏/全页对话能力探测、上下文附带与侧栏打开文件。
 */
export class AgyHostBridge implements HostBridge {
  readonly hostKind = 'agy' as const;
  readonly aiMode: HostAiMode;
  readonly shortcutProfile = 'embedded_safe' as const;
  readonly canPickDirectory = false;
  readonly canControlWindow = false;
  readonly canToggleTheme = false;
  readonly canZoomUi = false;

  private readonly app: McpApp;
  private readonly canSendMessage: boolean;
  private readonly canUpdateContext: boolean;
  private themeVars: Record<string, string> = {};
  private themeMode: 'light' | 'dark' | null = null;
  private readonly varListeners = new Set<(vars: Record<string, string>) => void>();
  private readonly modeListeners = new Set<(mode: 'light' | 'dark') => void>();

  constructor(app: McpApp) {
    this.app = app;
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.host = 'mcp';
    }
    const caps = app.getHostCapabilities() as
      | { message?: unknown; updateModelContext?: unknown }
      | undefined;
    this.canSendMessage = Boolean(caps?.message);
    this.canUpdateContext = Boolean(caps?.updateModelContext);
    this.aiMode = this.canSendMessage || this.canUpdateContext ? 'host_session' : 'disabled';
    this.applyHostContext(app.getHostContext());
  }

  applyHostContext(ctx: McpHostContext): void {
    if (!ctx) return;
    if (ctx.theme === 'light' || ctx.theme === 'dark') {
      applyDocumentTheme(ctx.theme);
      if (typeof document !== 'undefined') {
        document.documentElement.dataset.theme = ctx.theme;
        document.documentElement.style.colorScheme = ctx.theme;
      }
      this.themeMode = ctx.theme;
      for (const cb of this.modeListeners) {
        cb(ctx.theme);
      }
    }
    if (ctx.styles?.variables) {
      applyHostStyleVariables(ctx.styles.variables);
      this.themeVars = extractThemeVars(ctx);
      for (const cb of this.varListeners) {
        cb(this.themeVars);
      }
    }
    const cssFonts = (ctx.styles as { css?: { fonts?: string } } | undefined)?.css?.fonts;
    if (typeof cssFonts === 'string' && cssFonts.trim().length > 0) {
      applyHostFonts(cssFonts);
    }
  }

  async pickDirectory(): Promise<string | null> {
    return null;
  }

  async setWindowTitle(): Promise<void> {
    // AGY 宿主管理侧栏标签与全页标题，iframe 内静默跳过
  }

  async dispatchHostPrompt(payload: HostPromptDispatchPayload): Promise<void> {
    const wantContext = payload.mode === 'context';
    if (wantContext && this.canUpdateContext) {
      await this.app.updateModelContext({
        content: [
          {
            type: 'text',
            text: payload.prompt,
            _meta: {
              'com.google.antigravity/ui': {
                label: payload.title,
              },
            },
          } as { type: 'text'; text: string },
        ],
      });
      return;
    }

    if (this.canSendMessage) {
      await this.app.sendMessage({
        role: 'user',
        content: [{ type: 'text', text: payload.prompt }],
      });
      return;
    }

    if (this.canUpdateContext) {
      await this.app.updateModelContext({
        content: [{ type: 'text', text: payload.prompt }],
      });
      return;
    }

    throw new Error('当前全页视图无关联对话会话，请在右侧辅助栏视图中使用对话交互');
  }

  async openHostFile(absPath: string): Promise<boolean> {
    const clean = absPath.trim();
    if (!clean) return false;
    try {
      const res = await this.app.request(
        {
          method: 'com.google.antigravity/toggle-aux-pane',
          params: {
            tabType: 'fileView',
            uri: toFileUri(clean),
          },
        },
        ToggleAuxPaneResultSchema,
      );
      return !res?.isError;
    } catch {
      return false;
    }
  }

  getHostThemeVariables(): Record<string, string> {
    return this.themeVars;
  }

  subscribeHostTheme(cb: (vars: Record<string, string>) => void): () => void {
    this.varListeners.add(cb);
    return () => {
      this.varListeners.delete(cb);
    };
  }

  getHostThemeMode(): 'light' | 'dark' | null {
    return this.themeMode;
  }

  subscribeHostThemeMode(cb: (mode: 'light' | 'dark') => void): () => void {
    this.modeListeners.add(cb);
    return () => {
      this.modeListeners.delete(cb);
    };
  }
}
