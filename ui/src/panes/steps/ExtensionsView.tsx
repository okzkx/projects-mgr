import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { StepsExtensionDto, StepsWorkspaceDto } from '../../types/steps';
import { renderInlineMarkdownSafe } from './markdown';
import { IconBook, IconChevronDown, IconChevronRight, IconSparkle } from './StepsIcons';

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
  const [promotedOpen, setPromotedOpen] = useState(false);
  const [expandedIds, setExpandedIds] = useState<Record<number, boolean>>(() => {
    const init: Record<number, boolean> = {};
    if (extensions[0]) init[extensions[0].id] = true;
    return init;
  });
  const [flashExtId, setFlashExtId] = useState<number | null>(null);
  const flashTimerRef = useRef<number | null>(null);

  const toggleExpand = (id: number) => {
    setExpandedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const jumpToExtensionCard = (targetId: number) => {
    setStatusFilter('all');
    setQuery('');
    setExpandedIds((prev) => ({ ...prev, [targetId]: true }));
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
      const s = e.status.trim() || '待排期';
      map.set(s, (map.get(s) ?? 0) + 1);
    }
    return Array.from(map.entries());
  }, [extensions]);

  const grouped = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = extensions.filter((e) => {
      if (statusFilter !== 'all' && (e.status.trim() || '待排期') !== statusFilter) {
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
      {/* Compact Extensions Hero with Embedded Promoted Accordion (1:1 agy-steps) */}
      <section className="ext-hero">
        <div className="ext-hero-row">
          <div>
            <h2 className="ledger-title">外置拓展需求池</h2>
            <p className="ext-hero-sub">
              在池 {extensions.length} 项 · 已转正 {promotedExtensions.length} 项 · 点击卡片展开详情或点
              #编号 跳转关联条目
            </p>
          </div>
          {extensionsRelPath && (
            <button
              type="button"
              className="btn-subtle-sm"
              onClick={() => onOpenDoc(extensionsRelPath)}
            >
              <IconBook size={12} />
              <span>原始清单</span>
            </button>
          )}
        </div>

        {promotedExtensions.length > 0 && (
          <div className="promoted-box">
            <button
              type="button"
              className="promoted-toggle"
              onClick={() => setPromotedOpen((v) => !v)}
            >
              {promotedOpen ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
              <span>已转正进入正式步骤（{promotedExtensions.length}）</span>
            </button>

            {promotedOpen && (
              <div className="promoted-list">
                {promotedExtensions.map((p) => {
                  const target = parsePromotedTarget(p.promotedTo);
                  return (
                    <div key={`${p.id}-${p.promotedTo}`} className="promoted-row">
                      <span className="promoted-ids mono">{p.id}</span>
                      <span className="promoted-title">{p.title}</span>
                      {target ? (
                        <button
                          type="button"
                          className="promoted-jump"
                          onClick={() => onJumpToStep(target.stepId, target.segmentId)}
                          title={`跳转到正式步骤 ${p.promotedTo}`}
                        >
                          → {p.promotedTo}
                        </button>
                      ) : (
                        <span className="promoted-target">→ {p.promotedTo}</span>
                      )}
                      {p.date && <span className="muted-tiny mono">{p.date}</span>}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </section>

      <div className="ledger-controls">
        <div className="filter-bar">
          <button
            type="button"
            className={`filter-pill ${statusFilter === 'all' ? 'is-active' : ''}`}
            onClick={() => setStatusFilter('all')}
          >
            <span>全部</span>
            <span className="pill-num mono">{extensions.length}</span>
          </button>
          {statuses.map(([st, cnt]) => (
            <button
              key={st}
              type="button"
              className={`filter-pill ${statusFilter === st ? 'is-active' : ''}`}
              onClick={() => setStatusFilter(st)}
            >
              <span>{st}</span>
              <span className="pill-num mono">{cnt}</span>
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
        <div className="ext-groups">
          {grouped.map(([groupName, items]) => (
            <section key={groupName} className="ext-group">
              <div className="ext-group-head">
                <h3 className="ext-group-title">
                  {groupName} <span className="pill-num mono">{items.length}</span>
                </h3>
              </div>
              <div className="card-stack">
                {items.map((ext) => {
                  const isOpen = Boolean(expandedIds[ext.id]);
                  return (
                    <article
                      key={ext.id}
                      id={`pm-ext-card-${ext.id}`}
                      className={`ext-card ${flashExtId === ext.id ? 'is-highlighted' : ''}`}
                    >
                      <button
                        type="button"
                        className="ext-card-head"
                        onClick={() => toggleExpand(ext.id)}
                      >
                        <span className="seg-expand-icon">
                          {isOpen ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
                        </span>
                        <span className="ext-id mono">#{ext.id}</span>
                        <span className="ext-title" title={ext.title}>
                          {ext.title}
                        </span>
                        {ext.status && (
                          <span className="ext-badge ext-badge-backlog">{ext.status}</span>
                        )}
                      </button>

                      {(ext.relations || ext.refIds.length > 0) && (
                        <div className="ext-meta-row">
                          {ext.relations && <span className="ext-relation">{ext.relations}</span>}
                          {ext.refIds.length > 0 && (
                            <div className="ext-dep-chips">
                              {ext.refIds.map((refId) => (
                                <button
                                  key={refId}
                                  type="button"
                                  className="dep-chip mono"
                                  onClick={() => jumpToExtensionCard(refId)}
                                  title={`定位并展开外置拓展 #${refId}`}
                                >
                                  #{refId}
                                </button>
                              ))}
                            </div>
                          )}
                        </div>
                      )}

                      {isOpen && (
                        <div className="ext-body">
                          {ext.bullets.map((b, idx) => (
                            <div key={`${ext.id}-b-${idx}`} className="ext-section">
                              {b.label && <span className="ext-label">{b.label}</span>}
                              <div
                                className="md-inline-prose inline-md"
                                dangerouslySetInnerHTML={{
                                  __html: renderInlineMarkdownSafe(b.text),
                                }}
                              />
                            </div>
                          ))}
                          {onRunStepDesign && (
                            <div className="ext-actions">
                              <button
                                type="button"
                                className="chip-action chip-run"
                                onClick={() =>
                                  onRunStepDesign(
                                    `#${ext.id}`,
                                    ext.title,
                                    ext.bullets
                                      .map((b) => `${b.label ? `${b.label}：` : ''}${b.text}`)
                                      .join('；'),
                                  )
                                }
                                title={`调用 AI /step-design 将 #${ext.id} 转正立案为正式开发步骤`}
                              >
                                <IconSparkle size={11} />
                                <span>AI 转正立案 /step-design</span>
                              </button>
                            </div>
                          )}
                        </div>
                      )}
                    </article>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
};
