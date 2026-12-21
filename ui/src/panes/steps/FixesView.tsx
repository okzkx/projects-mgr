import React, { useMemo, useState } from 'react';
import type { ChatContextChipInput } from '../../types/ai';
import type { StepsWorkspaceDto } from '../../types/steps';
import { IconBook } from './StepsIcons';

interface FixesViewProps {
  workspace: StepsWorkspaceDto;
  onOpenDoc: (relPath: string) => void;
  onJumpToCodeLocation?: (rawRef: string, openInSplit: boolean) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
}

type FixFilter = 'pending' | 'open' | 'partial' | 'closed' | 'all';
type PrioFilter = 'all' | 'P0' | 'P1' | 'P2' | 'P3';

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
        const hay = `${f.id} ${f.priority} ${f.category} ${f.titleAndSymptom} ${f.locations.join(' ')} ${f.conclusion}`.toLowerCase();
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
              未修复与部分闭环条目默认置顶，只读展示问题定位与结论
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

        <div className="kpi-row">
          <div className="kpi-tile">
            <span className="kpi-val is-danger">{stats.openFixes}</span>
            <span className="kpi-label">未修复</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val is-partial">{stats.partialFixes}</span>
            <span className="kpi-label">部分闭环</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val is-done">{stats.closedFixes}</span>
            <span className="kpi-label">已关闭</span>
          </div>
          <div className="kpi-tile">
            <span className="kpi-val">{fixes.length}</span>
            <span className="kpi-label">总记录数</span>
          </div>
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
              <span className="pill-num">{count}</span>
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

      <div className="filter-bar">
        {(['all', 'P0', 'P1', 'P2', 'P3'] as const).map((p) => (
          <button
            key={p}
            type="button"
            className={`filter-pill ${prioFilter === p ? 'is-active' : ''}`}
            onClick={() => setPrioFilter(p)}
          >
            {p === 'all' ? '全部优先级' : p}
          </button>
        ))}
      </div>

      {fixes.length === 0 ? (
        <div className="steps-muted-box">
          当前项目暂无待修复清单条目，表现很干净！
        </div>
      ) : filtered.length === 0 ? (
        <div className="steps-muted-box">当前筛选条件下没有匹配的待修复条目。</div>
      ) : (
        <div className="card-stack">
          {filtered.map((fix) => (
            <article key={fix.id} className={`fix-card status-${fix.status}`}>
              <div className="fix-card-head">
                <span className={`prio-badge prio-${fix.priority.toUpperCase()}`}>
                  {fix.priority || 'P?'}
                </span>
                <span className="fix-id">{fix.id}</span>
                {fix.category && <span className="fix-cat">{fix.category}</span>}
                <span className={`status-badge fix-status-${fix.status}`}>
                  {fix.statusLabel}
                </span>
                {onAttachAiContext && (
                  <button
                    type="button"
                    className="pm-ai-attach-btn"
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
                    + AI
                  </button>
                )}
              </div>

              <p className="fix-symptom">{fix.titleAndSymptom}</p>

              {fix.locations.length > 0 && (
                <div className="fix-locations">
                  {fix.locations.map((loc) => (
                    <button
                      key={loc}
                      type="button"
                      className="fix-loc-chip is-link"
                      onClick={(e) => onJumpToCodeLocation?.(loc, e.shiftKey)}
                      title="点击跳至文件专题对应行号（Shift+点击在右侧分屏打开）"
                    >
                      {loc}
                    </button>
                  ))}
                </div>
              )}

              {fix.conclusion && <p className="fix-conclusion">{fix.conclusion}</p>}
            </article>
          ))}
        </div>
      )}
    </div>
  );
};
