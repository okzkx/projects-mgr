import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open } from '@tauri-apps/plugin-dialog';
import type { HostBridge } from './types';

/**
 * Tauri 桌面版宿主桥接实现（前端唯一允许调用 `@tauri-apps/plugin-dialog` 与窗口 API 的文件）。
 */
export class TauriHostBridge implements HostBridge {
  readonly hostKind = 'tauri' as const;
  readonly aiMode = 'builtin' as const;
  readonly shortcutProfile = 'desktop_full' as const;
  readonly canPickDirectory = true;
  readonly canControlWindow = true;
  readonly canToggleTheme = true;
  readonly canZoomUi = true;

  constructor() {
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.host = 'tauri';
    }
  }

  async pickDirectory(title?: string, defaultPath?: string): Promise<string | null> {
    const selected = await open({
      directory: true,
      multiple: false,
      title: title || '选择本地项目文件夹',
      defaultPath: defaultPath || undefined,
    });
    if (typeof selected === 'string' && selected.trim().length > 0) {
      return selected;
    }
    return null;
  }

  async setWindowTitle(title: string): Promise<void> {
    try {
      await getCurrentWindow().setTitle(title);
    } catch {
      // 忽略测试环境无原生窗体时的标题设置异常
    }
  }

  async setUiZoom(zoom: number): Promise<number> {
    try {
      return await invoke<number>('set_ui_zoom', { zoom });
    } catch {
      return zoom;
    }
  }

  async minimizeWindow(): Promise<void> {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // 忽略测试环境无原生窗体时的异常
    }
  }

  async toggleMaximizeWindow(): Promise<boolean> {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      return await win.isMaximized();
    } catch {
      return false;
    }
  }

  async closeWindow(): Promise<void> {
    try {
      await getCurrentWindow().close();
    } catch {
      await this.forceCloseWindow();
    }
  }

  async forceCloseWindow(): Promise<void> {
    try {
      await invoke('force_close_window');
    } catch {
      try {
        await getCurrentWindow().destroy();
      } catch {
        // 忽略测试环境无原生窗体时的异常
      }
    }
  }

  async isWindowMaximized(): Promise<boolean> {
    try {
      return await getCurrentWindow().isMaximized();
    } catch {
      return false;
    }
  }

  subscribeWindowCloseGuard(hasDirty: () => boolean, onBlocked: () => void): () => void {
    let disposed = false;
    let unlisten: (() => void) | null = null;

    void getCurrentWindow()
      .onCloseRequested((ev) => {
        if (disposed) return;
        if (hasDirty()) {
          ev.preventDefault();
          onBlocked();
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  subscribeWindowMaximized(cb: (maximized: boolean) => void): () => void {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    let lastState: boolean | null = null;

    const syncState = async () => {
      try {
        const maximized = await getCurrentWindow().isMaximized();
        if (disposed || maximized === lastState) return;
        lastState = maximized;
        cb(maximized);
      } catch {
        // 忽略测试环境无原生窗体时的异常
      }
    };

    void syncState();
    void getCurrentWindow()
      .onResized(() => {
        void syncState();
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
  }
}
