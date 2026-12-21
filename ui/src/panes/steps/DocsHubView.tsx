import React, { useMemo, useState } from 'react';
import type { StepsDocKindKey, StepsNoteDto, StepsWorkspaceDto } from '../../types/steps';
import { IconCheck, IconChevronDown, IconChevronRight } from './StepsIcons';

interface DocsHubViewProps {
  workspace: StepsWorkspaceDto;
  onOpenDoc: (relPath: string) => void;
}

type Perspective = 'topic' | 'step' | 'kind';
type KindFilter = 'all' | 'research' | 'design' | 'report';

interface NoteGroup {
  key: string;
  label: string;
  completed: boolean;
  stepId: number | null;
  items: StepsNoteDto[];
}

const CAT_META: Array<{ key: 'research' | 'design' | 'report'; label: string }> = [
  { key: 'research', label: '调研分析' },
  { key: 'design', label: '原理设计' },
  { key: 'report', label: '复盘验收' },
];

export const DocsHubView: React.FC<DocsHubViewProps> = ({ workspace, onOpenDoc }) => {
  const [perspective, setPerspective] = useState<Perspective>('topic');
  const [kindFilter, setKindFilter] = useState<KindFilter>('all');
  const [query, setQuery] = useState('');
  const [completedStepsExpanded, setCompletedStepsExpanded] = useState(false);
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>({});
  const [allExpanded, setAllExpanded] = useState(true);

  const nonPlanNotes = useMemo(
    () => workspace.notes.filter((n) => n.kind !== 'plan'),
    [workspace.notes],
  );

  const counts = useMemo(() => {
    const map: Record<StepsDocKindKey, number> = {
      plan: 0,
      research: 0,
      design: 0,
      report: 0,
    };
    for (const n of nonPlanNotes) {
      map[n.kind] = (map[n.kind] ?? 0) + 1;
    }
    return map;
  }, [nonPlanNotes]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return nonPlanNotes.filter((n) => {
      if (kindFilter !== 'all' && n.kind !== kindFilter) return false;
      if (q) {
        const hay =
          `${n.title} ${n.relPath} ${n.topicGroup} ${n.kindLabel} ${n.stepTitle ?? ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [kindFilter, nonPlanNotes, query]);

  const grouped = useMemo<NoteGroup[]>(() => {
    const map = new Map<string, NoteGroup>();
    for (const n of filtered) {
      let key: string;
      let label: string;
      let completed = false;
      let stepId: number | null = null;
      if (perspective === 'topic') {
        key = n.topicGroup || '通用项目笔记';
        label = key;
      } else if (perspective === 'step') {
        if (n.stepId !== null) {
          key = `step-${String(n.stepId).padStart(3, '0')}`;
          label = `步骤 ${String(n.stepId).padStart(2, '0')} · ${n.stepTitle ?? ''}`;
          completed = n.stepCompleted;
          stepId = n.stepId;
        } else {
          key = 'zzz-standalone';
          label = '项目级独立笔记';
        }
      } else {
        key = n.kind;
        label = n.kindLabel;
      }
      const existing = map.get(key) ?? { key, label, completed, stepId, items: [] };
      existing.items.push(n);
      map.set(key, existing);
    }
    return Array.from(map.values()).sort((a, b) => a.key.localeCompare(b.key));
  }, [filtered, perspective]);

  const completedGroups = useMemo(
    () => (perspective === 'step' ? grouped.filter((g) => g.completed) : []),
    [grouped, perspective],
  );
  const activeGroups = useMemo(
    () => (perspective === 'step' ? grouped.filter((g) => !g.completed) : grouped),
    [grouped, perspective],
  );

  const isGroupOpen = (key: string): boolean => {
    if (query.trim().length > 0) return true;
    if (expandedGroups[key] !== undefined) return expandedGroups[key];
    return allExpanded;
  };

  const toggleGroup = (key: string) => {
    setExpandedGroups((prev) => {
      const current = prev[key] !== undefined ? prev[key] : allExpanded;
      return { ...prev, [key]: !current };
    });
  };

  const handleToggleAll = () => {
    const next = !allExpanded;
    setAllExpanded(next);
    setExpandedGroups({});
  };

  const totalNotes = nonPlanNotes.length;

  const renderGroupCard = (group: NoteGroup) => {
    const open = isGroupOpen(group.key);
    return (
      <section key={group.key} className={`note-group-card ${open ? 'is-expanded' : ''}`}>
        <div className="note-group-head-row">
          <button
            type="button"
            className="note-group-head"
            onClick={() => toggleGroup(group.key)}
          >
            <span className="note-group-chevron">
              {open ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
            </span>
            <span className="note-group-title">{group.label}</span>
            <span className="note-group-count mono">{group.items.length}</span>
          </button>
        </div>

        {open && (
          <div className="note-group-body">
            <div className="note-group-list">
              {group.items.map((note) => (
                <button
                  key={note.relPath}
                  type="button"
                  className="note-item-row"
                  onClick={() => onOpenDoc(note.relPath)}
                >
                  <span className={`doc-cat-pill cat-${note.kind}`}>{note.kindLabel}</span>
                  <div className="note-item-main">
                    <div className="note-item-title">{note.title}</div>
                    <div className="note-item-meta">
                      {perspective !== 'topic' && note.topicGroup && (
                        <span className="note-meta-topic">{note.topicGroup}</span>
                      )}
                      {note.segmentId && <span className="note-meta-sub mono">{note.segmentId}</span>}
                      <span className="doc-row-path mono">{note.relPath}</span>
                    </div>
                  </div>
                  <IconChevronRight size={12} className="doc-row-arrow" />
                </button>
              ))}
            </div>
          </div>
        )}
      </section>
    );
  };

  return (
    <div className="ledger-view">
      {/* Proportional 4-color Notes Hero Card (1:1 agy-steps) */}
      <section className="hero-card notes-hero">
        <div className="hero-top">
          <div className="hero-title-group">
            <span className="hero-eyebrow mono">PROJECT NOTES</span>
            <h2 className="hero-title">三视角分类项目笔记库</h2>
          </div>
          <div className="hero-ratio">
            <span className="notes-hero-total mono">{totalNotes}</span>
            <span className="hero-ratio-sub">篇笔记（不含施工计划）</span>
          </div>
        </div>

        {totalNotes > 0 && (
          <div className="progress-track notes-dist-track">
            {CAT_META.filter((c) => counts[c.key] > 0).map((c) => (
              <button
                key={c.key}
                type="button"
                className={`progress-seg seg-cat-${c.key} ${
                  kindFilter !== 'all' && kindFilter !== c.key ? 'is-dimmed' : ''
                }`}
                style={{ width: `${(counts[c.key] / totalNotes) * 100}%` }}
                title={`${c.label}：${counts[c.key]} 篇`}
                onClick={() => setKindFilter(kindFilter === c.key ? 'all' : c.key)}
              />
            ))}
          </div>
        )}

        <div className="hero-legend notes-hero-legend">
          {CAT_META.map((c) => (
            <button
              key={c.key}
              type="button"
              className={`notes-legend-btn ${kindFilter === c.key ? 'is-active' : ''}`}
              onClick={() => setKindFilter(kindFilter === c.key ? 'all' : c.key)}
            >
              <i className={`dot dot-cat-${c.key}`} />
              <span>{c.label}</span>
              <b className="mono">{counts[c.key]}</b>
            </button>
          ))}
        </div>
      </section>

      {/* Toolbar: Group Switch + Expand/Collapse All + Search */}
      <div className="notes-toolbar">
        <div className="notes-group-switch" role="group" aria-label="笔记归类视角">
          {(
            [
              ['topic', '按专题'],
              ['step', '按步骤'],
              ['kind', '按类型'],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className={`notes-mode-btn ${perspective === key ? 'is-active' : ''}`}
              onClick={() => setPerspective(key)}
            >
              {label}
            </button>
          ))}
        </div>

        <button type="button" className="notes-expand-all-btn" onClick={handleToggleAll}>
          {allExpanded ? '收起全部' : '展开全部'}
        </button>

        <input
          type="text"
          className="ledger-search"
          placeholder="筛选笔记标题、专题或路径..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>

      {nonPlanNotes.length === 0 ? (
        <div className="steps-muted-box">
          当前项目的 `.agents/steps` 与声明笔记目录下暂无调研、设计或验收类笔记。
        </div>
      ) : filtered.length === 0 ? (
        <div className="steps-muted-box">没有匹配当前筛选条件的笔记。</div>
      ) : (
        <div className="note-group-stack">
          {completedGroups.length > 0 && (
            <div className="notes-completed-fold">
              <button
                type="button"
                className={`completed-fold-bar notes-fold-bar ${
                  completedStepsExpanded ? 'is-expanded' : ''
                }`}
                onClick={() => setCompletedStepsExpanded((v) => !v)}
              >
                <div className="fold-main">
                  <span className="notes-fold-check">
                    <IconCheck size={9} />
                  </span>
                  <span className="fold-label">已收官步骤的历史笔记</span>
                  <span className="fold-meta mono">
                    {completedGroups.length} 组 ·{' '}
                    {completedGroups.reduce((s, g) => s + g.items.length, 0)} 篇
                  </span>
                </div>
                <span className="fold-action">{completedStepsExpanded ? '收起' : '展开'}</span>
              </button>
              {completedStepsExpanded && (
                <div className="notes-fold-children note-group-stack">
                  {completedGroups.map(renderGroupCard)}
                </div>
              )}
            </div>
          )}

          {activeGroups.map(renderGroupCard)}
        </div>
      )}
    </div>
  );
};
