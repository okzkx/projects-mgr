import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { StepsWorkspaceDto } from '../../types/steps';
import { usePresence } from '../../utils/usePresence';
import { IconClose, IconSearch } from './StepsIcons';

export interface SearchHit {
  key: string;
  kind: 'step' | 'segment' | 'task' | 'fix' | 'extension' | 'note';
  badge: string;
  title: string;
  subtitle: string;
  stepId?: number;
  segmentId?: string;
  extId?: number;
  docPath?: string;
}

interface SearchModalProps {
  open: boolean;
  workspace: StepsWorkspaceDto;
  onClose: () => void;
  onSelectHit: (hit: SearchHit) => void;
}

export const SearchModal: React.FC<SearchModalProps> = ({
  open,
  workspace,
  onClose,
  onSelectHit,
}) => {
  const [query, setQuery] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIdx(0);
      window.setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [open]);

  const allItems = useMemo<SearchHit[]>(() => {
    const list: SearchHit[] = [];
    for (const step of workspace.steps) {
      list.push({
        key: `step-${step.id}`,
        kind: 'step',
        badge: `步 ${step.id}`,
        title: step.title,
        subtitle: step.summary || `${step.completedSegments}/${step.totalSegments} 段完成`,
        stepId: step.id,
      });
      for (const seg of step.segments) {
        list.push({
          key: `seg-${seg.id}`,
          kind: 'segment',
          badge: seg.id,
          title: seg.title,
          subtitle: `步骤 ${step.id} · ${seg.summary || seg.statusLabel}`,
          stepId: step.id,
          segmentId: seg.id,
        });
        for (const t of seg.tasks) {
          list.push({
            key: `task-${t.id}`,
            kind: 'task',
            badge: t.id,
            title: t.plan || t.result || t.id,
            subtitle: `分段 ${seg.id} ${seg.title}`,
            stepId: step.id,
            segmentId: seg.id,
          });
        }
      }
    }
    for (const f of workspace.fixes) {
      list.push({
        key: `fix-${f.id}`,
        kind: 'fix',
        badge: `${f.priority || '缺陷'} · ${f.id}`,
        title: f.titleAndSymptom,
        subtitle: `${f.statusLabel} · ${f.category}`,
      });
    }
    for (const ext of workspace.extensions) {
      list.push({
        key: `ext-${ext.id}`,
        kind: 'extension',
        badge: `#${ext.id}`,
        title: ext.title,
        subtitle: `${ext.group} · ${ext.status}`,
        extId: ext.id,
      });
    }
    for (const note of workspace.notes) {
      const topicTrail =
        note.topicPath && note.topicPath.length > 0 ? note.topicPath.join(' / ') : note.topicGroup;
      list.push({
        key: `note-${note.relPath}`,
        kind: 'note',
        badge: note.kindLabel,
        title: note.title,
        subtitle: topicTrail ? `${topicTrail} · ${note.relPath}` : note.relPath,
        docPath: note.relPath,
      });
    }
    return list;
  }, [workspace]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return allItems.slice(0, 30);
    const tokens = q.split(/\s+/).filter(Boolean);
    return allItems
      .filter((item) => {
        const hay = `${item.badge} ${item.title} ${item.subtitle}`.toLowerCase();
        return tokens.every((tk) => hay.includes(tk));
      })
      .slice(0, 40);
  }, [allItems, query]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query]);

  const { mounted, dataState } = usePresence(open, 140);
  if (!mounted) return null;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((i) => Math.min(filtered.length - 1, i + 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((i) => Math.max(0, i - 1));
    } else if (e.key === 'Enter' && filtered[activeIdx]) {
      e.preventDefault();
      onSelectHit(filtered[activeIdx]);
      onClose();
    }
  };

  return (
    <div
      className="steps-modal-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      onClick={onClose}
      onKeyDown={handleKeyDown}
    >
      <div className="steps-search-modal" data-state={dataState} onClick={(e) => e.stopPropagation()}>
        <div className="steps-search-head">
          <IconSearch size={15} className="steps-search-icon" />
          <input
            ref={inputRef}
            type="text"
            className="steps-search-input"
            placeholder="搜索步骤、分段、小步任务、待修复、外置拓展或项目笔记..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <button
            type="button"
            className="reader-icon-btn"
            onClick={onClose}
            aria-label="关闭搜索"
          >
            <IconClose size={14} />
          </button>
        </div>

        <div className="steps-search-list">
          {filtered.length === 0 ? (
            <div className="steps-muted-box">没有匹配「{query}」的步骤或文档条目</div>
          ) : (
            filtered.map((item, idx) => (
              <button
                key={item.key}
                type="button"
                className={`steps-search-item ${idx === activeIdx ? 'is-active' : ''}`}
                onMouseEnter={() => setActiveIdx(idx)}
                onClick={() => {
                  onSelectHit(item);
                  onClose();
                }}
              >
                <span className={`search-kind-badge kind-${item.kind}`}>{item.badge}</span>
                <div className="search-item-main">
                  <div className="search-item-title">{item.title}</div>
                  <div className="search-item-sub">{item.subtitle}</div>
                </div>
              </button>
            ))
          )}
        </div>
        <div className="steps-search-foot">
          <span>↑↓ 切换</span>
          <span>Enter 打开</span>
          <span>Esc 关闭</span>
        </div>
      </div>
    </div>
  );
};
