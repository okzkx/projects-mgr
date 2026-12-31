import React, { useEffect, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../transport/types';
import type { PaletteActionDto, PaletteEntryDto } from '../types/navigation';
import { usePresence } from '../utils/usePresence';

export type PaletteMode = 'commands' | 'cross_search';

interface PaletteModalProps {
  open: boolean;
  mode: PaletteMode;
  activeProjectPath: string | null;
  transport: ProjectsMgrTransport;
  onChangeMode: (mode: PaletteMode) => void;
  onClose: () => void;
  onExecuteAction: (action: PaletteActionDto) => void;
}

export const PaletteModal: React.FC<PaletteModalProps> = ({
  open,
  mode,
  activeProjectPath,
  transport,
  onChangeMode,
  onClose,
  onExecuteAction,
}) => {
  const [query, setQuery] = useState('');
  const [entries, setEntries] = useState<PaletteEntryDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActiveIdx(0);
    window.setTimeout(() => inputRef.current?.focus(), 20);
  }, [mode, open]);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setLoading(true);
    const timer = window.setTimeout(() => {
      const req = { query, activeProject: activeProjectPath };
      const p =
        mode === 'commands'
          ? transport.paletteCommands(req)
          : transport.paletteCrossSearch(req);
      void p
        .then((res) => {
          if (cancelled) return;
          setEntries(res);
          setActiveIdx(0);
          setLoading(false);
        })
        .catch(() => {
          if (!cancelled) setLoading(false);
        });
    }, 55);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeProjectPath, mode, open, query, transport]);

  const { mounted, dataState } = usePresence(open, 140);
  if (!mounted) return null;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((i) => Math.min(entries.length - 1, i + 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((i) => Math.max(0, i - 1));
    } else if (e.key === 'Enter' && entries[activeIdx]) {
      e.preventDefault();
      onExecuteAction(entries[activeIdx].action);
      onClose();
    }
  };

  return (
    <div
      className="pm-palette-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      onClick={onClose}
      onKeyDown={handleKeyDown}
    >
      <div className="pm-palette" data-state={dataState} onClick={(e) => e.stopPropagation()}>
        <div className="pm-palette-tabs">
          <button
            type="button"
            className={`pm-palette-tab ${mode === 'commands' ? 'is-active' : ''}`}
            onClick={() => onChangeMode('commands')}
          >
            命令面板 (Ctrl+Shift+P)
          </button>
          <button
            type="button"
            className={`pm-palette-tab ${mode === 'cross_search' ? 'is-active' : ''}`}
            onClick={() => onChangeMode('cross_search')}
          >
            跨专题聚合检索 (Ctrl+K)
          </button>
        </div>

        <div className="pm-palette-input-wrap">
          <input
            ref={inputRef}
            type="text"
            className="pm-palette-input"
            placeholder={
              mode === 'commands'
                ? '输入命令、专题、主题或项目名...'
                : '跨项目搜项目、步骤分段、待修复、外置拓展、文件名或近期 Git 提交...'
            }
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {loading && <span className="pm-palette-loading">检索中...</span>}
        </div>

        <div className="pm-palette-list">
          {entries.length === 0 && !loading ? (
            <div className="pm-palette-empty">没有匹配项</div>
          ) : (
            entries.map((item, idx) => (
              <button
                key={`${item.category}-${item.title}-${idx}`}
                type="button"
                className={`pm-palette-item ${idx === activeIdx ? 'is-active' : ''}`}
                onMouseEnter={() => setActiveIdx(idx)}
                onClick={() => {
                  onExecuteAction(item.action);
                  onClose();
                }}
              >
                <span className="pm-palette-cat">{item.category}</span>
                <div className="pm-palette-main">
                  <div className="pm-palette-title">{item.title}</div>
                  {item.subtitle && <div className="pm-palette-sub">{item.subtitle}</div>}
                </div>
                {item.shortcut && <kbd className="pm-palette-kbd">{item.shortcut}</kbd>}
              </button>
            ))
          )}
        </div>

        <div className="pm-palette-foot">
          <span>↑↓ 选择</span>
          <span>Enter 执行 / 跳转</span>
          <span>Esc 关闭</span>
        </div>
      </div>
    </div>
  );
};
