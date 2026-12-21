import React, { useMemo, useState } from 'react';
import type { StepsDocKindKey, StepsNoteDto, StepsWorkspaceDto } from '../../types/steps';
import { IconChevronDown, IconChevronRight } from './StepsIcons';

interface DocsHubViewProps {
  workspace: StepsWorkspaceDto;
  onOpenDoc: (relPath: string) => void;
}

type Perspective = 'topic' | 'step' | 'kind';
type KindFilter = 'all' | 'research' | 'design' | 'report';

export const DocsHubView: React.FC<DocsHubViewProps> = ({ workspace, onOpenDoc }) => {
  const [perspective, setPerspective] = useState<Perspective>('topic');
  const [kindFilter, setKindFilter] = useState<KindFilter>('all');
  const [query, setQuery] = useState('');
  const [completedStepsExpanded, setCompletedStepsExpanded] = useState(false);

  // 严格双重兜底：笔记库绝不混入施工计划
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
        const hay = `${n.title} ${n.relPath} ${n.topicGroup} ${n.kindLabel} ${n.stepTitle ?? ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [kindFilter, nonPlanNotes, query]);

  const grouped = useMemo(() => {
    const map = new Map<string, { label: string; completed: boolean; items: StepsNoteDto[] }>();
    for (const n of filtered) {
      let key: string;
      let label: string;
      let completed = false;
      if (perspective === 'topic') {
        key = n.topicGroup || '通用项目笔记';
        label = key;
      } else if (perspective === 'step') {
        if (n.stepId !== null) {
          key = `step-${String(n.stepId).padStart(3, '0')}`;
          label = `步骤 ${n.stepId} · ${n.stepTitle ?? ''}`;
          completed = n.stepCompleted;
        } else {
          key = 'zzz-standalone';
          label = '项目级独立笔记';
        }
      } else {
        key = n.kind;
        label = n.kindLabel;
      }
      const existing = map.get(key) ?? { label, completed, items: [] };
      existing.items.push(n);
      map.set(key, existing);
    }
    return Array.from(map.entries())
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([, val]) => val);
  }, [filtered, perspective]);

  const completedGroups = useMemo(
    () => (perspective === 'step' ? grouped.filter((g) => g.completed) : []),
    [grouped, perspective],
  );
  const activeGroups = useMemo(
    () => (perspective === 'step' ? grouped.filter((g) => !g.completed) : grouped),
    [grouped, perspective],
  );

  const renderGroup = (group: { label: string; items: StepsNoteDto[] }) => (
    <section key={group.label} className="ext-group">
      <h3 className="ext-group-title">
        {group.label}（{group.items.length}）
      </h3>
      <div className="card-stack">
        {group.items.map((note) => (
          <button
            key={note.relPath}
            type="button"
            className="doc-list-row"
            onClick={() => onOpenDoc(note.relPath)}
          >
            <span className={`micro-chip chip-${note.kind}`}>{note.kindLabel}</span>
            <div className="doc-row-main">
              <div className="doc-row-title">{note.title}</div>
              <div className="doc-row-path">{note.relPath}</div>
            </div>
            {note.segmentId && <span className="seg-id">{note.segmentId}</span>}
          </button>
        ))}
      </div>
    </section>
  );

  return (
    <div className="ledger-view">
      <section className="ledger-head-card">
        <div className="ledger-head-top">
          <div>
            <h2 className="ledger-title">三视角分类项目笔记库</h2>
            <span className="muted-tiny">
              仅收录调研分析、设计说明与验收报告，严禁混入任何施工计划与 N.M.K 日志
            </span>
          </div>

          <div className="perspective-group" role="group" aria-label="笔记归类视角">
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
                className={`perspective-btn ${perspective === key ? 'is-active' : ''}`}
                onClick={() => setPerspective(key)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="kpi-row">
          <div className="kpi-tile">
            <span className="kpi-val">{nonPlanNotes.length}</span>
            <span className="kpi-label">全部笔记</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val">{counts.research}</span>
            <span className="kpi-label">调研分析</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val">{counts.design}</span>
            <span className="kpi-label">设计笔记</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val">{counts.report}</span>
            <span className="kpi-label">验收报告</span>
          </div>
        </div>
      </section>

      <div className="ledger-controls">
        <div className="filter-bar">
          {(
            [
              ['all', '全部', nonPlanNotes.length],
              ['research', '调研分析', counts.research],
              ['design', '设计笔记', counts.design],
              ['report', '验收报告', counts.report],
            ] as const
          ).map(([key, label, cnt]) => (
            <button
              key={key}
              type="button"
              className={`filter-pill ${kindFilter === key ? 'is-active' : ''}`}
              onClick={() => setKindFilter(key)}
            >
              <span>{label}</span>
              <span className="pill-num">{cnt}</span>
            </button>
          ))}
        </div>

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
        <>
          {completedGroups.length > 0 && (
            <div className="promoted-box">
              <button
                type="button"
                className="promoted-toggle"
                onClick={() => setCompletedStepsExpanded((v) => !v)}
              >
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  {completedStepsExpanded ? (
                    <IconChevronDown size={13} />
                  ) : (
                    <IconChevronRight size={13} />
                  )}
                  <span>
                    已收官步骤的历史笔记（{completedGroups.length} 组 ·{' '}
                    {completedGroups.reduce((s, g) => s + g.items.length, 0)} 篇）
                  </span>
                </span>
                <span className="muted-tiny">{completedStepsExpanded ? '收起' : '展开'}</span>
              </button>
              {completedStepsExpanded && (
                <div className="promoted-list">{completedGroups.map(renderGroup)}</div>
              )}
            </div>
          )}

          {activeGroups.map(renderGroup)}
        </>
      )}
    </div>
  );
};
