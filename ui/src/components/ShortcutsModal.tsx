import React, { useEffect, useMemo, useState } from 'react';
import type { ShortcutProfile } from '../host/types';
import type { ProjectsMgrTransport } from '../transport/types';
import type { ShortcutEntryDto } from '../types/navigation';
import { usePresence } from '../utils/usePresence';

interface ShortcutsModalProps {
  open: boolean;
  shortcutProfile: ShortcutProfile;
  transport: ProjectsMgrTransport;
  onClose: () => void;
}

export const ShortcutsModal: React.FC<ShortcutsModalProps> = ({
  open,
  shortcutProfile,
  transport,
  onClose,
}) => {
  const [items, setItems] = useState<ShortcutEntryDto[]>([]);

  useEffect(() => {
    if (!open) return;
    void transport
      .shortcutsList()
      .then(setItems)
      .catch(() => {});
  }, [open, transport]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose, open]);

  const grouped = useMemo(() => {
    const map = new Map<string, ShortcutEntryDto[]>();
    for (const item of items) {
      const arr = map.get(item.category) ?? [];
      arr.push(item);
      map.set(item.category, arr);
    }
    return Array.from(map.entries());
  }, [items]);

  const { mounted, dataState } = usePresence(open, 155);
  if (!mounted) return null;

  return (
    <div
      className="pm-modal-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      onClick={onClose}
    >
      <div
        className="pm-shortcuts-card"
        data-state={dataState}
        role="dialog"
        aria-modal="true"
        aria-label="全局快捷键速查表"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="pm-ai-modal-head">
          <div className="pm-ai-actions-row">
            <strong style={{ fontSize: 13.5 }}>全局快捷键速查表</strong>
            <span className="pm-ai-badge is-ready">
              当前档位：
              {shortcutProfile === 'desktop_full'
                ? '桌面全量档 (desktop_full)'
                : '宿主安全档 (embedded_safe)'}
            </span>
          </div>
          <button type="button" className="pm-btn pm-btn-subtle" onClick={onClose}>
            关闭 Esc
          </button>
        </div>

        <div className="pm-shortcuts-grid">
          {grouped.map(([category, rows]) => (
            <section key={category} className="pm-shortcut-group">
              <h4 className="pm-ai-section-title">{category}</h4>
              {rows.map((row) => {
                const activeInHost =
                  shortcutProfile === 'desktop_full' || row.embeddedSafe;
                return (
                  <div
                    key={row.id}
                    className="pm-shortcut-row"
                    style={{ opacity: activeInHost ? 1 : 0.55 }}
                    title={
                      activeInHost
                        ? `${row.label} (${row.displayKeys})`
                        : '仅独立桌面版启用，避免与外部插件宿主快捷键冲突'
                    }
                  >
                    <span>
                      {row.label}
                      {!row.embeddedSafe && shortcutProfile === 'embedded_safe' && (
                        <span className="pm-ai-muted">（仅桌面版）</span>
                      )}
                    </span>
                    <kbd className="pm-kbd">{row.displayKeys}</kbd>
                  </div>
                );
              })}
            </section>
          ))}
        </div>
      </div>
    </div>
  );
};
