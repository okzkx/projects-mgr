import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { StepsExtensionDto, StepsWorkspaceDto } from '../../types/steps';
import { IconBook, IconChevronDown, IconChevronRight } from './StepsIcons';

interface ExtensionsViewProps {
  workspace: StepsWorkspaceDto;
  focusExtId: number | null;
  onConsumeFocusExt: () => void;
  onJumpToStep: (stepId: number, segmentId?: string | null) => void;
  onOpenDoc: (relPath: string) => void;
  onRunStepDesign?: (extId: string, title: string, summary: string) => void;
}

function parsePromotedTarget(text: string): { stepId: number; segmentId: string | null } | null {
  const segMatch = text.match(/(\d+)\.(\d+)/);
  if (segMatch) {
    return { stepId: Number(segMatch[1]), segmentId: `${segMatch[1]}.${segMatch[2]}` };
  }
  const stepMatch = text.match(/(?:步骤|步|step\s*)\s*(\d+)/i) || text.match(/\b(\d+)\b/);
  if (stepMatch) {
    return { stepId: Number(stepMatch[1]), segmentId: null };
  }
  return null;
}

export const ExtensionsView: React.FC<ExtensionsViewProps> = ({
  workspace,
  focusExtId,
  onConsumeFocusExt,
  onJumpToStep,
  onOpenDoc,
  onRunStepDesign,
}) => {
  const { extensions, promotedExtensions, extensionsRelPath } = workspace;
  const [statusFilter, setStatusFilter] = useState<string>('all');
  const [query, setQuery] = useState('');
  const [promotedOpen, setPromotedOpen] = useState(promotedExtensions.length > 0);
  const [flashExtId, setFlashExtId] = useState<number | null>(null);
  const flashTimerRef = useRef<number | null>(null);

  const jumpToExtensionCard = (targetId: number) => {
    setStatusFilter('all');
    setQuery('');
    window.setTimeout(() => {
      const el = document.getElementById(`pm-ext-card-${targetId}`);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
      setFlashExtId(targetId);
      if (flashTimerRef.current !== null) {
        window.clearTimeout(flashTimerRef.current);
      }
      flashTimerRef.current = window.setTimeout(() => {
        setFlashExtId(null);
      }, 1500);
    }, 40);
  };

  useEffect(() => {
    if (focusExtId !== null) {
      jumpToExtensionCard(focusExtId);
      onConsumeFocusExt();
    }
  }, [focusExtId, onConsumeFocusExt]);

  useEffect(() => {
    return () => {
      if (flashTimerRef.current !== null) {
        window.clearTimeout(flashTimerRef.current);
      }
    };
  }, []);

  const statuses = useMemo(() => {
    const map = new Map<string, number>();
    for (const e of extensions) {
      const s = e.status.trim() || '未分类';
      map.set(s, (map.get(s) ?? 0) + 1);
    }
    return Array.from(map.entries());
  }, [extensions]);

  const grouped = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = extensions.filter((e) => {
      if (statusFilter !== 'all' && (e.status.trim() || '未分类') !== statusFilter) {
        return false;
      }
      if (q) {
        const hay = `#${e.id} ${e.title} ${e.group} ${e.status} ${e.relations} ${e.bullets
          .map((b) => `${b.label} ${b.text}`)
          .join(' ')}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    const groups = new Map<string, StepsExtensionDto[]>();
    for (const item of filtered) {
      const g = item.group.trim() || '未分组方向';
      const arr = groups.get(g) ?? [];
      arr.push(item);
      groups.set(g, arr);
    }
    return Array.from(groups.entries());
  }, [extensions, query, statusFilter]);

  return (
    <div className="ledger-view">
      <section className="ledger-head-card">
        <div className="ledger-head-top">
          <div>
            <h2 className="ledger-title">外置拓展需求池</h2>
            <span className="muted-tiny">
              在池 {extensions.length} 项 · 已转正 {promotedExtensions.length} 项 · 点击 #编号
              可跳转关联条目
            </span>
          </div>
          {extensionsRelPath && (
            <button
              type="button"
              className="btn-subtle-sm"
              onClick={() => onOpenDoc(extensionsRelPath)}
            >
              <IconBook size={12} />
              <span>读原始清单</span>
            </button>
          )}
        </div>
      </section>

      {promotedExtensions.length > 0 && (
        <section className="promoted-box">
          <button
            type="button"
            className="promoted-toggle"
            onClick={() => setPromotedOpen((v) => !v)}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              {promotedOpen ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
              <span>已转正进入正式步骤（{promotedExtensions.length}）</span>
            </span>
            <span className="muted-tiny">{promotedOpen ? '收起' : '展开'}</span>
          </button>

          {promotedOpen && (
            <div className="promoted-list">
              {promotedExtensions.map((p) => {
                const target = parsePromotedTarget(p.promotedTo);
                return (
                  <button
                    key={`${p.id}-${p.promotedTo}`}
                    type="button"
                    className="promoted-row"
                    onClick={() => {
                      if (target) {
                        onJumpToStep(target.stepId, target.segmentId);
                      }
                    }}
                    title={target ? `点击跳转到正式步骤 ${p.promotedTo}` : p.promotedTo}
                  >
                    <span className="ext-num">{p.id}</span>
                    <span style={{ flex: 1, fontWeight: 600 }}>{p.title}</span>
                    <span className="status-badge badge-completed">→ {p.promotedTo}</span>
                    {p.date && <span className="muted-tiny">{p.date}</span>}
                  </button>
                );
              })}
            </div>
          )}
        </section>
      )}

      <div className="ledger-controls">
        <div className="filter-bar">
          <button
            type="button"
            className={`filter-pill ${statusFilter === 'all' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter('all')}
          >
            <span>全部</span>
            <span className="pill-num">{extensions.length}</span>
          </button>
          {statuses.map(([st, cnt]) => (
            <button
              key={st}
              type="button"
              className={`filter-pill ${statusFilter === st ? 'is-active' : ''}`}
              onClick={() => setStatusFilter(st)}
            >
              <span>{st}</span>
              <span className="pill-num">{cnt}</span>
            </button>
          ))}
        </div>

        <input
          type="text"
          className="ledger-search"
          placeholder="筛选 #编号、名称、方向或说明..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>

      {grouped.length === 0 ? (
        <div className="steps-muted-box">当前条件下没有匹配的外置拓展需求。</div>
      ) : (
        grouped.map(([groupName, items]) => (
          <section key={groupName} className="ext-group">
            <h3 className="ext-group-title">
              {groupName}（{items.length}）
            </h3>
            {items.map((ext) => (
              <article
                key={ext.id}
                id={`pm-ext-card-${ext.id}`}
                className={`ext-card ${flashExtId === ext.id ? 'is-flash' : ''}`}
              >
                <div className="ext-card-head">
                  <span className="ext-num">#{ext.id}</span>
                  <h4 className="ext-title">{ext.title}</h4>
                  {ext.status && <span className="status-badge badge-planned">{ext.status}</span>}
                  {onRunStepDesign && (
                    <button
                      type="button"
                      className="pm-ai-attach-btn"
                      onClick={() =>
                        onRunStepDesign(
                          `#${ext.id}`,
                          ext.title,
                          ext.bullets.map((b) => `${b.label ? `${b.label}：` : ''}${b.text}`).join('；'),
                        )
                      }
                      title={`调用 AI /step-design 将 #${ext.id} 转正立案为正式开发步骤`}
                    >
                      AI 立案 /step-design
                    </button>
                  )}
                </div>

                {ext.bullets.length > 0 && (
                  <ul className="ext-bullets">
                    {ext.bullets.map((b, idx) => (
                      <li key={`${ext.id}-b-${idx}`}>
                        {b.label && <span className="ext-bullet-label">{b.label}：</span>}
                        <span>{b.text}</span>
                      </li>
                    ))}
                  </ul>
                )}

                {(ext.relations || ext.refIds.length > 0) && (
                  <div className="ext-refs-row">
                    {ext.relations && <span className="muted-tiny">关联：{ext.relations}</span>}
                    {ext.refIds.map((refId) => (
                      <button
                        key={refId}
                        type="button"
                        className="ext-ref-chip"
                        onClick={() => jumpToExtensionCard(refId)}
                        title={`定位并高亮外置拓展 #${refId}`}
                      >
                        跳至 #{refId}
                      </button>
                    ))}
                  </div>
                )}
              </article>
            ))}
          </section>
        ))
      )}
    </div>
  );
};
