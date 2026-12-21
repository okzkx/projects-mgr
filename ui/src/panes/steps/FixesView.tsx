import React, { useMemo, useState } from 'react';
import type { ChatContextChipInput } from '../../types/ai';
import type { StepsWorkspaceDto } from '../../types/steps';
import { renderInlineMarkdownSafe } from './markdown';
import { IconBook, IconChevronDown, IconChevronRight, IconSparkle } from './StepsIcons';

interface FixesViewProps {
  workspace: StepsWorkspaceDto;
  onOpenDoc: (relPath: string) => void;
  onJumpToCodeLocation?: (rawRef: string, openInSplit: boolean) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
}

type FixFilter = 'pending' | 'open' | 'partial' | 'closed' | 'all';
type PrioFilter = 'all' | 'P0' | 'P1' | 'P2' | 'P3';

function prioClass(priority: string): string {
  const up = priority.toUpperCase();
  if (up === 'P0' || up === 'P1') return 'pri-p1';
  if (up === 'P2') return 'pri-p2';
  if (up === 'P3') return 'pri-p3';
  return 'pri-other';
}

export const FixesView: React.FC<FixesViewProps> = ({
  workspace,
  onOpenDoc,
  onJumpToCodeLocation,
  onAttachAiContext,
}) => {
  const { fixes, stats, fixesRelPath } = workspace;
  const pendingCount = stats.openFixes + stats.partialFixes;

  const [statusFilter, setStatusFilter] = useState<FixFilter>(
    pendingCount > 0 ? 'pending' : 'all',
  );
  const [prioFilter, setPrioFilter] = useState<PrioFilter>('all');
  const [query, setQuery] = useState('');
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>(() => {
    const firstOpen = fixes.find((f) => f.status !== 'closed');
    return firstOpen ? { [firstOpen.id]: true } : {};
  });

  const toggleExpand = (id: string) => {
    setExpandedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return fixes.filter((f) => {
      if (statusFilter === 'pending' && f.status === 'closed') return false;
      if (
        (statusFilter === 'open' || statusFilter === 'partial' || statusFilter === 'closed') &&
        f.status !== statusFilter
      ) {
        return false;
      }
      if (prioFilter !== 'all' && f.priority.toUpperCase() !== prioFilter) return false;
      if (q) {
        const hay =
          `${f.id} ${f.priority} ${f.category} ${f.titleAndSymptom} ${f.locations.join(' ')} ${f.conclusion}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [fixes, prioFilter, query, statusFilter]);

  return (
    <div className="ledger-view">
      <section className="ledger-head-card">
        <div className="ledger-head-top">
          <div>
            <h2 className="ledger-title">待修复清单</h2>
            <span className="muted-tiny">
              点击下方统计瓷砖快速筛选，展开条目查看完整定位与复核结论
            </span>
          </div>
          {fixesRelPath && (
            <button
              type="button"
              className="btn-subtle-sm"
              onClick={() => onOpenDoc(fixesRelPath)}
            >
              <IconBook size={12} />
              <span>读原始清单</span>
            </button>
          )}
        </div>

        {/* Clickable 4-column KPI Grid (1:1 agy-steps) */}
        <div className="kpi-grid">
          <button
            type="button"
            className={`kpi-tile kpi-open ${statusFilter === 'open' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter(statusFilter === 'open' ? 'pending' : 'open')}
          >
            <span className="kpi-num mono">{stats.openFixes}</span>
            <span className="kpi-label">未修复</span>
          </button>
          <button
            type="button"
            className={`kpi-tile kpi-partial ${statusFilter === 'partial' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter(statusFilter === 'partial' ? 'pending' : 'partial')}
          >
            <span className="kpi-num mono">{stats.partialFixes}</span>
            <span className="kpi-label">部分闭环</span>
          </button>
          <button
            type="button"
            className={`kpi-tile kpi-closed ${statusFilter === 'closed' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter(statusFilter === 'closed' ? 'all' : 'closed')}
          >
            <span className="kpi-num mono">{stats.closedFixes}</span>
            <span className="kpi-label">已关闭</span>
          </button>
          <button
            type="button"
            className={`kpi-tile ${statusFilter === 'all' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter('all')}
          >
            <span className="kpi-num mono">{fixes.length}</span>
            <span className="kpi-label">总记录数</span>
          </button>
        </div>
      </section>

      <div className="ledger-controls">
        <div className="filter-bar">
          {(
            [
              ['pending', '待处理', pendingCount],
              ['open', '未修复', stats.openFixes],
              ['partial', '部分闭环', stats.partialFixes],
              ['closed', '已关闭', stats.closedFixes],
              ['all', '全部', fixes.length],
            ] as const
          ).map(([key, label, count]) => (
            <button
              key={key}
              type="button"
              className={`filter-pill ${statusFilter === key ? 'is-active' : ''}`}
              onClick={() => setStatusFilter(key)}
            >
              <span>{label}</span>
              <span className="pill-num mono">{count}</span>
            </button>
          ))}
        </div>

        <input
          type="text"
          className="ledger-search"
          placeholder="筛选编号、分类、现象或代码路径..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>

      <div className="subfilter-row">
        {(['all', 'P0', 'P1', 'P2', 'P3'] as const).map((p) => (
          <button
            key={p}
            type="button"
            className={`mini-filter ${prioFilter === p ? 'is-active' : ''}`}
            onClick={() => setPrioFilter(p)}
          >
            {p === 'all' ? '全部优先级' : p}
          </button>
        ))}
      </div>

      {fixes.length === 0 ? (
        <div className="steps-muted-box">当前项目暂无待修复清单条目，表现很干净！</div>
      ) : filtered.length === 0 ? (
        <div className="steps-muted-box">当前筛选条件下没有匹配的待修复条目。</div>
      ) : (
        <div className="card-stack">
          {filtered.map((fix) => {
            const isOpen = Boolean(expandedIds[fix.id]);
            const symptomHtml = renderInlineMarkdownSafe(fix.titleAndSymptom);
            const conclusionHtml = fix.conclusion ? renderInlineMarkdownSafe(fix.conclusion) : '';

            return (
              <article key={fix.id} className={`fix-card fix-status-${fix.status}`}>
                <button
                  type="button"
                  className="fix-card-head"
                  onClick={() => toggleExpand(fix.id)}
                >
                  <span className="seg-expand-icon">
                    {isOpen ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
                  </span>
                  <span className={`pri-badge mono ${prioClass(fix.priority)}`}>
                    {fix.priority || 'P?'}
                  </span>
                  <span className="fix-id mono">{fix.id}</span>
                  <span className="fix-title" title={fix.titleAndSymptom}>
                    {fix.titleAndSymptom.replace(/`/g, '')}
                  </span>
                  <span className={`fix-status-pill pill-${fix.status}`}>{fix.statusLabel}</span>
                </button>

                {!isOpen && (
                  <div
                    className="fix-preview inline-md"
                    dangerouslySetInnerHTML={{ __html: symptomHtml }}
                  />
                )}

                {isOpen && (
                  <div className="fix-body">
                    {fix.category && (
                      <div className="fix-meta-tags">
                        <span className="micro-tag">{fix.category}</span>
                      </div>
                    )}

                    <div className="fix-field">
                      <span className="fix-field-label">问题现象</span>
                      <p
                        className="fix-field-text inline-md"
                        dangerouslySetInnerHTML={{ __html: symptomHtml }}
                      />
                    </div>

                    {fix.locations.length > 0 && (
                      <div className="fix-field">
                        <span className="fix-field-label">代码定位</span>
                        <div className="loc-chips">
                          {fix.locations.map((loc) => (
                            <button
                              key={loc}
                              type="button"
                              className="loc-chip is-clickable mono"
                              onClick={(e) => onJumpToCodeLocation?.(loc, e.shiftKey)}
                              title="点击跳至文件专题对应行号（Shift+点击在右侧分屏打开）"
                            >
                              {loc}
                            </button>
                          ))}
                        </div>
                      </div>
                    )}

                    {fix.conclusion && (
                      <div className="fix-field">
                        <span className="fix-field-label">复核结论</span>
                        <p
                          className="fix-field-text inline-md"
                          dangerouslySetInnerHTML={{ __html: conclusionHtml }}
                        />
                      </div>
                    )}

                    {onAttachAiContext && (
                      <div className="fix-actions">
                        <button
                          type="button"
                          className="chip-action"
                          onClick={() =>
                            onAttachAiContext({
                              id: `fix:${fix.id}`,
                              kind: 'fix_item',
                              label: `${fix.id} ${fix.priority}`,
                              detail: fix.category || fix.statusLabel,
                              content: [
                                `待修复项 ${fix.id} (${fix.priority} · ${fix.statusLabel})`,
                                `现象：${fix.titleAndSymptom}`,
                                fix.locations.length ? `定位：${fix.locations.join(', ')}` : '',
                                fix.conclusion ? `结论：${fix.conclusion}` : '',
                              ]
                                .filter(Boolean)
                                .join('\n'),
                            })
                          }
                          title="将此待修复问题与代码定位一键带入 AI 上下文对话"
                        >
                          <IconSparkle size={11} />
                          <span>+ AI 协助排查</span>
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
};
