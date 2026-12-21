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
}
