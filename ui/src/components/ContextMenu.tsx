import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { usePresence, useRetainedValue } from '../utils/usePresence';

export type ContextMenuEntry =
  | {
      kind: 'header';
      id: string;
      label: string;
      subtitle?: string;
    }
  | {
      kind: 'separator';
      id: string;
    }
  | {
      kind: 'item';
      id: string;
      label: string;
      icon?: React.ReactNode;
      shortcut?: string;
      danger?: boolean;
      disabled?: boolean;
      title?: string;
      onSelect: () => void;
    };

interface OpenMenuState {
  x: number;
  y: number;
  items: ContextMenuEntry[];
  ariaLabel: string;
}

export interface ContextMenuApi {
  openContextMenu: (
    e: { clientX: number; clientY: number; preventDefault?: () => void; stopPropagation?: () => void },
    items: ContextMenuEntry[],
    opts?: { ariaLabel?: string },
  ) => void;
  closeContextMenu: () => void;
}

const NON_TEXT_INPUT_TYPES = new Set([
  'button',
  'checkbox',
  'color',
  'file',
  'hidden',
  'image',
  'radio',
  'range',
  'reset',
  'submit',
]);

/** 判断事件目标是否处于原生文本编辑控件内（放行原生剪切/复制/粘贴与输入法菜单） */
export function isNativeEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  const editable = target.closest('input, textarea, [contenteditable=""], [contenteditable="true"]');
  if (!editable) return false;
  if (editable instanceof HTMLTextAreaElement) {
    return !editable.disabled;
  }
  if (editable instanceof HTMLInputElement) {
    const t = (editable.type || 'text').toLowerCase();
    return !editable.disabled && !NON_TEXT_INPUT_TYPES.has(t);
  }
  return editable instanceof HTMLElement && editable.isContentEditable;
}

/** 安全复制纯文本到系统剪贴板（兼容剪贴板 API 不可用或嵌入 iframe 场景） */
export async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // 回退至离屏 textarea 复制
  }
  try {
    if (typeof document === 'undefined') return false;
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', 'true');
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    ta.style.pointerEvents = 'none';
    ta.style.left = '-9999px';
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

/** 将项目根目录与相对路径拼合为当前平台格式的绝对路径 */
export function joinProjectAbsPath(projectPath: string, relPath = ''): string {
  const cleanRoot = projectPath.replace(/[\\/]+$/, '');
  const cleanRel = relPath.replace(/^[\\/]+/, '');
  if (!cleanRel) return cleanRoot;
  const sep = cleanRoot.includes('\\') ? '\\' : '/';
  return `${cleanRoot}${sep}${cleanRel.replace(/[\\/]/g, sep)}`;
}

/** 规范化菜单条目：自动折叠连续分隔线并去掉首尾及标题紧邻的悬空分隔线 */
function normalizeMenuItems(raw: ContextMenuEntry[]): ContextMenuEntry[] {
  const out: ContextMenuEntry[] = [];
  for (const entry of raw) {
    if (entry.kind === 'separator') {
      const prev = out[out.length - 1];
      if (!prev || prev.kind === 'separator' || prev.kind === 'header') {
        continue;
      }
      out.push(entry);
    } else {
      out.push(entry);
    }
  }
  while (out.length > 0 && out[out.length - 1].kind === 'separator') {
    out.pop();
  }
  return out;
}

const ContextMenuContext = createContext<ContextMenuApi>({
  openContextMenu: () => {},
  closeContextMenu: () => {},
});

export function useContextMenu(): ContextMenuApi {
  return useContext(ContextMenuContext);
}

export const ContextMenuProvider: React.FC<{
  children: React.ReactNode;
  onFallbackContextMenu?: (e: React.MouseEvent) => ContextMenuEntry[] | null | undefined;
}> = ({ children, onFallbackContextMenu }) => {
  const [menu, setMenu] = useState<OpenMenuState | null>(null);
  const { mounted, dataState } = usePresence(Boolean(menu), 115);
  const displayMenu = useRetainedValue(menu);
  const [pos, setPos] = useState<{ left: number; top: number; origin: string; ready: boolean }>({
    left: 0,
    top: 0,
    origin: 'top left',
    ready: false,
  });
  const [activeItemId, setActiveItemId] = useState<string | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const closeContextMenu = useCallback(() => {
    setMenu(null);
    setActiveItemId(null);
  }, []);

  const openContextMenu = useCallback<ContextMenuApi['openContextMenu']>((e, rawItems, opts) => {
    e.preventDefault?.();
    e.stopPropagation?.();
    const items = normalizeMenuItems(rawItems);
    const hasActionable = items.some((it) => it.kind === 'item');
    if (!hasActionable) {
      setMenu(null);
      return;
    }
    setActiveItemId(null);
    setPos({ left: e.clientX, top: e.clientY, origin: 'top left', ready: false });
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items,
      ariaLabel: opts?.ariaLabel ?? '上下文菜单',
    });
  }, []);

  const enabledItemIds = useMemo(() => {
    if (!menu) return [] as string[];
    return menu.items
      .filter((it): it is Extract<ContextMenuEntry, { kind: 'item' }> => it.kind === 'item' && !it.disabled)
      .map((it) => it.id);
  }, [menu]);

  // 挂载后测量真实尺寸并做视口防裁切/智能翻转（兼容 80%–150% 原生缩放与窄栏）
  useLayoutEffect(() => {
    if (!menu || !menuRef.current) return;
    const rect = menuRef.current.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const pad = 8;

    let left = menu.x;
    let top = menu.y;
    let flipX = false;
    let flipY = false;

    if (left + rect.width > vw - pad) {
      left = menu.x - rect.width;
      flipX = true;
    }
    if (left + rect.width > vw - pad) {
      left = vw - rect.width - pad;
    }
    left = Math.max(pad, left);

    if (top + rect.height > vh - pad) {
      top = menu.y - rect.height;
      flipY = true;
    }
    if (top + rect.height > vh - pad) {
      top = vh - rect.height - pad;
    }
    top = Math.max(pad, top);

    const origin = `${flipY ? 'bottom' : 'top'} ${flipX ? 'right' : 'left'}`;
    setPos({ left: Math.round(left), top: Math.round(top), origin, ready: true });
  }, [menu]);

  // 外部点击、滚轮/滚动、窗口失焦、尺寸变化与键盘导航
  useEffect(() => {
    if (!menu) return;

    const onMouseDown = (ev: MouseEvent) => {
      if (menuRef.current && ev.target instanceof Node && menuRef.current.contains(ev.target)) {
        return;
      }
      setMenu(null);
    };

    const onScroll = (ev: Event) => {
      if (menuRef.current && ev.target instanceof Node && menuRef.current.contains(ev.target)) {
        return;
      }
      setMenu(null);
    };

    const onBlurOrResize = () => setMenu(null);

    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        setMenu(null);
        return;
      }
      if (enabledItemIds.length === 0) return;

      if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveItemId((cur) => {
          const idx = cur ? enabledItemIds.indexOf(cur) : -1;
          if (ev.key === 'ArrowDown') {
            return enabledItemIds[(idx + 1) % enabledItemIds.length];
          }
          return enabledItemIds[(idx - 1 + enabledItemIds.length) % enabledItemIds.length];
        });
        return;
      }

      if (ev.key === 'Home') {
        ev.preventDefault();
        setActiveItemId(enabledItemIds[0]);
        return;
      }
      if (ev.key === 'End') {
        ev.preventDefault();
        setActiveItemId(enabledItemIds[enabledItemIds.length - 1]);
        return;
      }
      if (ev.key === 'Enter' || ev.key === ' ') {
        if (!activeItemId) return;
        const found = menu.items.find(
          (it): it is Extract<ContextMenuEntry, { kind: 'item' }> =>
            it.kind === 'item' && it.id === activeItemId && !it.disabled,
        );
        if (found) {
          ev.preventDefault();
          ev.stopPropagation();
          setMenu(null);
          found.onSelect();
        }
      }
    };

    window.addEventListener('mousedown', onMouseDown, true);
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onBlurOrResize);
    window.addEventListener('blur', onBlurOrResize);
    window.addEventListener('keydown', onKeyDown, true);

    return () => {
      window.removeEventListener('mousedown', onMouseDown, true);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onBlurOrResize);
      window.removeEventListener('blur', onBlurOrResize);
      window.removeEventListener('keydown', onKeyDown, true);
    };
  }, [activeItemId, enabledItemIds, menu]);

  // 全局兜底：彻底拦截 WebView 默认浏览器菜单（放行原生文本输入控件以保留剪切/粘贴/输入法体验）
  useEffect(() => {
    const onDocumentContextMenu = (ev: MouseEvent) => {
      if (ev.defaultPrevented) return;
      if (isNativeEditableTarget(ev.target)) {
        setMenu(null);
        return;
      }
      ev.preventDefault();
    };
    document.addEventListener('contextmenu', onDocumentContextMenu);
    return () => document.removeEventListener('contextmenu', onDocumentContextMenu);
  }, []);

  const handleSurfaceContextMenu = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (e.defaultPrevented) return;
      if (isNativeEditableTarget(e.target)) {
        setMenu(null);
        return;
      }
      const targetEl = e.target instanceof Element ? e.target : null;
      if (targetEl?.closest('.pm-win-controls, .pm-modal-backdrop, .pm-palette-backdrop')) {
        e.preventDefault();
        setMenu(null);
        return;
      }
      e.preventDefault();
      const fallbackItems = onFallbackContextMenu?.(e);
      if (fallbackItems && fallbackItems.length > 0) {
        openContextMenu(e, fallbackItems, { ariaLabel: '工作台上下文菜单' });
      } else {
        setMenu(null);
      }
    },
    [onFallbackContextMenu, openContextMenu],
  );

  const api = useMemo<ContextMenuApi>(
    () => ({ openContextMenu, closeContextMenu }),
    [closeContextMenu, openContextMenu],
  );

  return (
    <ContextMenuContext.Provider value={api}>
      <div className="pm-ctx-surface" onContextMenu={handleSurfaceContextMenu}>
        {children}
      </div>
      {mounted && displayMenu && (
        <div
          ref={menuRef}
          className="pm-ctx-menu"
          data-state={dataState === 'exit' ? 'exit' : pos.ready ? dataState : 'enter'}
          aria-hidden={dataState === 'exit' || undefined}
          role="menu"
          aria-label={displayMenu.ariaLabel}
          style={
            {
              left: pos.left,
              top: pos.top,
              '--pop-origin': pos.origin,
            } as React.CSSProperties
          }
          onContextMenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
          }}
        >
          {displayMenu.items.map((entry) => {
            if (entry.kind === 'header') {
              return (
                <div key={entry.id} className="pm-ctx-header" role="presentation">
                  <span className="pm-ctx-header-title" title={entry.label}>
                    {entry.label}
                  </span>
                  {entry.subtitle && (
                    <span className="pm-ctx-header-sub pm-mono" title={entry.subtitle}>
                      {entry.subtitle}
                    </span>
                  )}
                </div>
              );
            }
            if (entry.kind === 'separator') {
              return <div key={entry.id} className="pm-ctx-sep" role="separator" />;
            }
            const isActive = activeItemId === entry.id;
            return (
              <button
                key={entry.id}
                type="button"
                role="menuitem"
                disabled={entry.disabled}
                title={entry.title}
                className={`pm-ctx-item ${entry.danger ? 'is-danger' : ''} ${
                  isActive ? 'is-focused' : ''
                }`}
                onMouseEnter={() => {
                  if (!entry.disabled) setActiveItemId(entry.id);
                }}
                onMouseLeave={() => {
                  setActiveItemId((cur) => (cur === entry.id ? null : cur));
                }}
                onClick={(e) => {
                  e.stopPropagation();
                  if (entry.disabled) return;
                  setMenu(null);
                  entry.onSelect();
                }}
              >
                <span className="pm-ctx-ico">{entry.icon ?? null}</span>
                <span className="pm-ctx-label">{entry.label}</span>
                {entry.shortcut && (
                  <span className="pm-ctx-shortcut pm-mono">{entry.shortcut}</span>
                )}
              </button>
            );
          })}
        </div>
      )}
    </ContextMenuContext.Provider>
  );
};
