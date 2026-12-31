import React, { useEffect, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { FilesFuzzyMatchDto } from '../../types/files';
import { usePresence } from '../../utils/usePresence';
import { IconClose, IconSearch } from './FilesIcons';

interface QuickOpenModalProps {
  open: boolean;
  repoPath: string;
  transport: ProjectsMgrTransport;
  onClose: () => void;
  onSelect: (relPath: string, openInSplit: boolean) => void;
}

export const QuickOpenModal: React.FC<QuickOpenModalProps> = ({
  open,
  repoPath,
  transport,
  onClose,
  onSelect,
}) => {
  const [query, setQuery] = useState('');
  const [matches, setMatches] = useState<FilesFuzzyMatchDto[]>([]);
  const [totalIndexed, setTotalIndexed] = useState(0);
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActiveIdx(0);
    window.setTimeout(() => inputRef.current?.focus(), 20);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void transport
        .filesFuzzySearch({ repoPath, query, limit: 40 })
        .then((res) => {
          if (cancelled) return;
          setMatches(res.matches);
          setTotalIndexed(res.totalIndexed);
          setActiveIdx(0);
        })
        .catch(() => {});
    }, 45);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, query, repoPath, transport]);

  const { mounted, dataState } = usePresence(open, 140);
  if (!mounted) return null;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((i) => Math.min(matches.length - 1, i + 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((i) => Math.max(0, i - 1));
    } else if (e.key === 'Enter' && matches[activeIdx]) {
      e.preventDefault();
      onSelect(matches[activeIdx].relPath, e.shiftKey);
      onClose();
    }
  };

  return (
    <div
      className="files-modal-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      onClick={onClose}
      onKeyDown={handleKeyDown}
    >
      <div className="files-quick-modal" data-state={dataState} onClick={(e) => e.stopPropagation()}>
        <div className="files-quick-head">
          <IconSearch size={14} className="fsp-icon" />
          <input
            ref={inputRef}
            type="text"
            className="files-quick-input"
            placeholder="快速定位文件（跳过构建噪声目录，含 .agents/steps）..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <span className="files-quick-meta">{totalIndexed} 文件</span>
          <button type="button" className="fv-icon-btn" onClick={onClose} aria-label="关闭">
            <IconClose size={13} />
          </button>
        </div>

        <div className="files-quick-list">
          {matches.length === 0 ? (
            <div className="files-muted-box">没有匹配的文件</div>
          ) : (
            matches.map((m, idx) => (
              <button
                key={m.relPath}
                type="button"
                className={`files-quick-item ${idx === activeIdx ? 'is-active' : ''}`}
                onMouseEnter={() => setActiveIdx(idx)}
                onClick={(e) => {
                  onSelect(m.relPath, e.shiftKey);
                  onClose();
                }}
              >
                <span className="files-quick-name">{m.fileName}</span>
                <span className="files-quick-path">{m.relPath}</span>
              </button>
            ))
          )}
        </div>

        <div className="files-quick-foot">
          <span>↑↓ 选择</span>
          <span>Enter 打开</span>
          <span>Shift+Enter 分屏打开</span>
          <span>Esc 关闭</span>
        </div>
      </div>
    </div>
  );
};
