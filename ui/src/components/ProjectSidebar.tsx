import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  pathCompareKey,
  type ProjectEntry,
  type ProjectSummary,
  type SidebarFilter,
  type SidebarSort,
} from '../types/workspace';
import {
  IconAlert,
  IconBranch,
  IconCheck,
  IconPin,
  IconPinFilled,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconSort,
  IconX,
} from './Icons';

interface ProjectSidebarProps {
  width: number;
  projects: ProjectEntry[];
  summaries: Record<string, ProjectSummary>;
  parentHints: Record<string, string>;
  selectedProjectPath: string | null;
  refreshing: boolean;
  lastUpdatedAt?: number | null;
  onResizeWidth: (width: number) => void;
  onResizeCommit: (width: number) => void;
  onSelectProject: (path: string) => void;
  onSelectProjectToGit?: (path: string) => void;
  onSelectProjectToFixes?: (path: string) => void;
  onTogglePin: (path: string) => void;
  onRefreshAll: () => void;
  onRefreshOne: (path: string) => void;
  onRemoveProject: (path: string, name: string) => void;
  onOpenAddModal: () => void;
}

type CardHealth =
  | 'in_progress'
  | 'planned'
  | 'completed'
  | 'dirty'
  | 'nosteps'
  | 'missing'
  | 'loading';

const SORT_DEFS: { id: SidebarSort; label: string }[] = [
  { id: 'default', label: '默认顺序' },
  { id: 'status_priority', label: '状态优先' },
  { id: 'recent_opened', label: '最近打开' },
  { id: 'name_asc', label: '名称 A-Z' },
];

function totalDirty(s: ProjectSummary | undefined): number {
  if (!s) return 0;
  return s.git.staged + s.git.unstaged + s.git.untracked + s.git.conflicts;
}

function isStepsInProgress(s: ProjectSummary | undefined): boolean {
  if (!s || !s.exists || !s.steps.has_steps_dir) return false;
  return (s.steps.in_progress_steps ?? 0) > 0 || (s.steps.in_progress_segments ?? 0) > 0;
}

function resolveCardHealth(s: ProjectSummary | undefined): CardHealth {
  if (!s) return 'loading';
  if (!s.exists) return 'missing';
  if (s.steps.has_steps_dir) {
    if (isStepsInProgress(s)) return 'in_progress';
    if (s.steps.total_steps > 0 && s.steps.completed_steps >= s.steps.total_steps) {
      return 'completed';
    }
    if (s.steps.total_steps > 0) return 'planned';
    if (s.git.is_repo && totalDirty(s) > 0) return 'dirty';
    return 'nosteps';
  }
  if (s.git.is_repo && (s.git.conflicts > 0 || totalDirty(s) > 0)) return 'dirty';
  return 'nosteps';
}

function matchesFilter(filter: SidebarFilter, s: ProjectSummary | undefined): boolean {
  switch (filter) {
    case 'all':
      return true;
    case 'has_steps':
      return Boolean(s && s.exists && s.steps.has_steps_dir);
    case 'active_steps':
      return isStepsInProgress(s);
    case 'has_fixes':
      return Boolean(s && s.exists && s.steps.has_steps_dir && s.steps.open_fixes > 0);
    case 'dirty_git':
      return Boolean(s && s.exists && s.git.is_repo && totalDirty(s) > 0);
    case 'sync_pending':
      return Boolean(s && s.exists && s.git.is_repo && (s.git.ahead > 0 || s.git.behind > 0));
  }
}

function statusRank(s: ProjectSummary | undefined): number {
  if (!s) return 7;
  if (!s.exists) return 1;
  if (s.git.conflicts > 0) return 0;
  if (isStepsInProgress(s)) return 2;
  if (s.steps.open_fixes > 0) return 3;
  if (s.steps.has_steps_dir && s.steps.total_steps > 0 && s.steps.completed_steps < s.steps.total_steps) {
    return 4;
  }
  if (totalDirty(s) > 0) return 5;
  if (s.steps.has_steps_dir) return 6;
  return 7;
}

function formatClockTime(ts: number | null | undefined): string {
  if (!ts) return '';
  const d = new Date(ts);
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  return `${hh}:${mm}`;
}

export const ProjectSidebar: React.FC<ProjectSidebarProps> = ({
  width,
  projects,
  summaries,
  parentHints,
  selectedProjectPath,
  refreshing,
  lastUpdatedAt,
  onResizeWidth,
  onResizeCommit,
  onSelectProject,
  onSelectProjectToGit,
  onSelectProjectToFixes,
  onTogglePin,
  onRefreshAll,
  onRefreshOne,
  onRemoveProject,
  onOpenAddModal,
}) => {
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<SidebarFilter>('all');
  const [sort, setSort] = useState<SidebarSort>('default');
  const [sortOpen, setSortOpen] = useState(false);
  const [resizing, setResizing] = useState(false);
  const sortRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!sortOpen) return;
    const onDown = (e: MouseEvent) => {
      if (sortRef.current && !sortRef.current.contains(e.target as Node)) {
        setSortOpen(false);
      }
    };
    window.addEventListener('mousedown', onDown);
    return () => window.removeEventListener('mousedown', onDown);
  }, [sortOpen]);

  const selectedKey = pathCompareKey(selectedProjectPath);

  const fleetStats = useMemo(() => {
    let roadmap = 0;
    let active = 0;
    let fixes = 0;
    let dirty = 0;
    let sync = 0;
    for (const p of projects) {
      const s = summaries[pathCompareKey(p.path)];
      if (matchesFilter('has_steps', s)) roadmap += 1;
      if (matchesFilter('active_steps', s)) active += 1;
      if (matchesFilter('has_fixes', s)) fixes += 1;
      if (matchesFilter('dirty_git', s)) dirty += 1;
      if (matchesFilter('sync_pending', s)) sync += 1;
    }
    return {
      total: projects.length,
      roadmap,
      active,
      fixes,
      dirty,
      sync,
    };
  }, [projects, summaries]);

  const duplicateNames = useMemo(() => {
    const counts = new Map<string, number>();
    for (const p of projects) {
      const k = p.name.toLowerCase();
      counts.set(k, (counts.get(k) ?? 0) + 1);
    }
    const dups = new Set<string>();
    for (const [k, c] of counts) {
      if (c > 1) dups.add(k);
    }
    return dups;
  }, [projects]);

  const visibleProjects = useMemo(() => {
    const q = query.trim().toLowerCase();
    const indexMap = new Map(projects.map((p, i) => [pathCompareKey(p.path), i]));

    const filtered = projects.filter((p) => {
      const s = summaries[pathCompareKey(p.path)];
      if (!matchesFilter(filter, s)) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.path.toLowerCase().includes(q) ||
        (p.note ?? '').toLowerCase().includes(q) ||
        (s?.git.branch ?? '').toLowerCase().includes(q) ||
        (s?.steps.roadmap_title ?? '').toLowerCase().includes(q) ||
        (s?.steps.current_step_title ?? '').toLowerCase().includes(q) ||
        (s?.steps.next_segment ?? '').toLowerCase().includes(q) ||
        (s?.steps.next_segment_title ?? '').toLowerCase().includes(q)
      );
    });

    const sorted = [...filtered];
    sorted.sort((a, b) => {
      if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
      const ka = pathCompareKey(a.path);
      const kb = pathCompareKey(b.path);
      if (sort === 'name_asc') {
        return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
      }
      if (sort === 'recent_opened') {
        if (b.last_opened !== a.last_opened) return b.last_opened - a.last_opened;
        return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
      }
      if (sort === 'status_priority') {
        const sa = summaries[ka];
        const sb = summaries[kb];
        const r = statusRank(sa) - statusRank(sb);
        if (r !== 0) return r;
        const d = totalDirty(sb) - totalDirty(sa);
        if (d !== 0) return d;
        return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
      }
      return (indexMap.get(ka) ?? 0) - (indexMap.get(kb) ?? 0);
    });

    return sorted;
  }, [filter, projects, query, sort, summaries]);

  const handleResizeDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = width;
    let latest = startW;
    setResizing(true);

    const onMove = (ev: PointerEvent) => {
      latest = Math.max(210, Math.min(440, Math.round(startW + (ev.clientX - startX))));
      onResizeWidth(latest);
    };
    const onUp = () => {
      setResizing(false);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      onResizeCommit(latest);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  };

  return (
    <aside
      className={`pm-sidebar ${resizing ? 'is-resizing' : ''}`}
      style={{ width }}
      aria-label="左侧多项目监控栏"
    >
      {/* Top Sidebar Header */}
      <div className="pm-sb-header">
        <div className="pm-sb-title-wrap">
          <span className="pm-sb-title">监控项目</span>
          <span className="pm-sb-count pm-mono">{projects.length}</span>
        </div>

        <div className="pm-sb-actions">
          <button
            type="button"
            className="pm-icon-btn pm-ps-icon-btn"
            onClick={onOpenAddModal}
            title="添加项目、批量扫描或导入旧插件"
          >
            <IconPlus size={13} />
          </button>
          <button
            type="button"
            className="pm-icon-btn pm-ps-icon-btn"
            onClick={onRefreshAll}
            disabled={refreshing || projects.length === 0}
            title="并发刷新全部项目状态"
          >
            <IconRefresh size={13} className={refreshing ? 'pm-spin' : undefined} />
          </button>
          <div className="pm-sort-wrap" ref={sortRef}>
            <button
              type="button"
              className={`pm-icon-btn pm-ps-icon-btn ${sort !== 'default' || sortOpen ? 'is-active' : ''}`}
              onClick={() => setSortOpen((v) => !v)}
              title="切换项目排序方式（置顶始终优先）"
            >
              <IconSort size={13} />
            </button>
            {sortOpen && (
              <div className="pm-sort-menu" role="menu">
                <div className="pm-sort-menu-label">排序方式（置顶始终最前）</div>
                {SORT_DEFS.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={sort === item.id}
                    className={`pm-sort-item ${sort === item.id ? 'is-active' : ''}`}
                    onClick={() => {
                      setSort(item.id);
                      setSortOpen(false);
                    }}
                  >
                    <span>{item.label}</span>
                    {sort === item.id && <IconCheck size={12} />}
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Search & Status Filters */}
      <div className="pm-sb-controls">
        <div className="pm-ps-search-box">
          <IconSearch size={12} className="pm-ps-search-icon" />
          <input
            type="text"
            className="pm-ps-search-input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索项目、步骤或路径..."
          />
          {query && (
            <button
              type="button"
              className="pm-icon-btn pm-ps-clear-btn"
              onClick={() => setQuery('')}
              title="清除搜索"
            >
              <IconX size={11} />
            </button>
          )}
        </div>

        <div className="pm-ps-filter-row" role="tablist" aria-label="按项目状态筛选">
          <button
            type="button"
            role="tab"
            aria-selected={filter === 'all'}
            className={`pm-ps-filter-chip ${filter === 'all' ? 'is-active' : ''}`}
            onClick={() => setFilter('all')}
          >
            <span>全部</span>
            <span className="pm-mono pm-ps-filter-num">{fleetStats.total}</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={filter === 'has_steps'}
            className={`pm-ps-filter-chip ${fleetStats.roadmap > 0 ? 'has-roadmap' : ''} ${
              filter === 'has_steps' ? 'is-active' : ''
            }`}
            onClick={() => setFilter(filter === 'has_steps' ? 'all' : 'has_steps')}
            title="筛选已建档 .agents/steps 路线图的项目"
          >
            <span>路线图</span>
            <span className="pm-mono pm-ps-filter-num">{fleetStats.roadmap}</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={filter === 'active_steps'}
            className={`pm-ps-filter-chip ${fleetStats.active > 0 ? 'has-active' : ''} ${
              filter === 'active_steps' ? 'is-active' : ''
            }`}
            onClick={() => setFilter(filter === 'active_steps' ? 'all' : 'active_steps')}
            title="筛选存在进行中步骤/分段的项目"
          >
            <span>进行中</span>
            <span className="pm-mono pm-ps-filter-num">{fleetStats.active}</span>
          </button>

          {fleetStats.fixes > 0 && (
            <button
              type="button"
              role="tab"
              aria-selected={filter === 'has_fixes'}
              className={`pm-ps-filter-chip has-fixes ${filter === 'has_fixes' ? 'is-active' : ''}`}
              onClick={() => setFilter(filter === 'has_fixes' ? 'all' : 'has_fixes')}
              title="筛选存在未闭环待修复项的项目"
            >
              <span>待修</span>
              <span className="pm-mono pm-ps-filter-num">{fleetStats.fixes}</span>
            </button>
          )}

          {fleetStats.dirty > 0 && (
            <button
              type="button"
              role="tab"
              aria-selected={filter === 'dirty_git'}
              className={`pm-ps-filter-chip has-dirty ${filter === 'dirty_git' ? 'is-active' : ''}`}
              onClick={() => setFilter(filter === 'dirty_git' ? 'all' : 'dirty_git')}
              title="筛选有本地未提交 Git 变更的项目"
            >
              <span>变更</span>
              <span className="pm-mono pm-ps-filter-num">{fleetStats.dirty}</span>
            </button>
          )}

          {fleetStats.sync > 0 && (
            <button
              type="button"
              role="tab"
              aria-selected={filter === 'sync_pending'}
              className={`pm-ps-filter-chip ${filter === 'sync_pending' ? 'is-active' : ''}`}
              onClick={() => setFilter(filter === 'sync_pending' ? 'all' : 'sync_pending')}
              title="筛选存在领先/落后提交待同步的项目"
            >
              <span>同步</span>
              <span className="pm-mono pm-ps-filter-num">{fleetStats.sync}</span>
            </button>
          )}
        </div>
      </div>

      {/* Main Scrollable Project List */}
      <div className="pm-ps-scroll">
        {projects.length === 0 ? (
          <div className="pm-sb-empty">
            <div className="pm-sb-empty-title">还没有加入任何本地项目</div>
            <div className="pm-sb-empty-desc">
              点击上方 + 添加本地工程路径、扫描父目录两层批量加入，或一键只读导入旧插件清单。
            </div>
            <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
              <IconPlus size={12} />
              <span>添加第一个项目</span>
            </button>
          </div>
        ) : visibleProjects.length === 0 ? (
          <div className="pm-sb-empty is-compact">
            <div className="pm-sb-empty-desc">没有符合当前筛选条件的项目</div>
            <button
              type="button"
              className="pm-btn"
              onClick={() => {
                setQuery('');
                setFilter('all');
              }}
            >
              重置筛选
            </button>
          </div>
        ) : (
          <div className="pm-ps-card-list" role="listbox" aria-label="项目监控列表">
            {visibleProjects.map((proj) => {
              const key = pathCompareKey(proj.path);
              const sum = summaries[key];
              const isSelected = key === selectedKey;
              const hint = parentHints[key];
              const showParentHint = duplicateNames.has(proj.name.toLowerCase()) && Boolean(hint);
              const health = resolveCardHealth(sum);
              const dirty = totalDirty(sum);

              const progressPct =
                sum && sum.steps.has_steps_dir && sum.steps.total_segments > 0
                  ? Math.round((sum.steps.completed_segments / sum.steps.total_segments) * 100)
                  : sum && sum.steps.has_steps_dir && sum.steps.total_steps > 0
                    ? Math.round((sum.steps.completed_steps / sum.steps.total_steps) * 100)
                    : 0;

              const isAllStepsDone =
                Boolean(sum?.steps.has_steps_dir) &&
                (sum?.steps.total_steps ?? 0) > 0 &&
                sum!.steps.completed_steps >= sum!.steps.total_steps;

              const plannedSteps = sum
                ? Math.max(
                    0,
                    sum.steps.total_steps -
                      sum.steps.completed_steps -
                      (sum.steps.in_progress_steps ?? 0),
                  )
                : 0;

              const cardTooltip = [
                proj.path,
                sum
                  ? !sum.exists
                    ? '状态：目录不可访问或已被移动'
                    : !sum.steps.has_steps_dir
                      ? '状态：未发现开发步骤目录（仅识别 .agents/steps）'
                      : [
                          `步骤进度：${sum.steps.completed_steps}/${sum.steps.total_steps} 已完成 · ${sum.steps.in_progress_steps ?? 0} 进行中 · ${plannedSteps} 待开工`,
                          sum.steps.total_segments > 0
                            ? `分段进度：${sum.steps.completed_segments}/${sum.steps.total_segments}（${progressPct}%）`
                            : '',
                          sum.steps.next_segment
                            ? `下一推进段：${sum.steps.next_segment} ${sum.steps.next_segment_title || ''}`
                            : '',
                          sum.steps.open_fixes > 0 ? `待修复：${sum.steps.open_fixes} 项` : '',
                        ]
                          .filter(Boolean)
                          .join('\n')
                  : '正在读取项目状态...',
              ].join('\n');

              return (
                <div
                  key={proj.path}
                  role="option"
                  aria-selected={isSelected}
                  tabIndex={0}
                  data-health={health}
                  title={cardTooltip}
                  className={`pm-pc-card ${isSelected ? 'is-active' : ''} ${
                    proj.pinned ? 'is-pinned' : ''
                  } ${health === 'missing' ? 'is-missing' : ''}`}
                  onClick={() => onSelectProject(proj.path)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      onSelectProject(proj.path);
                    }
                  }}
                >
                  {/* Row 1: Status Dot + Pin + Name + Right Status / Hover Overlay */}
                  <div className="pm-pc-row-top">
                    <span className={`pm-pc-status-dot is-${health}`} />
                    {proj.pinned && <IconPinFilled size={10} className="pm-pc-pin-indicator" />}
                    <span className="pm-pc-name">{proj.name}</span>
                    {showParentHint && <span className="pm-pc-parent-hint pm-mono">{hint}</span>}

                    <div className="pm-pc-right-status">
                      {!sum ? (
                        <span className="pm-pc-loading-dot" />
                      ) : !sum.exists ? (
                        <span className="pm-pc-pill is-missing">失效</span>
                      ) : !sum.steps.has_steps_dir ? (
                        <span className="pm-pc-pill is-nosteps">无路线图</span>
                      ) : isAllStepsDone ? (
                        <span
                          className="pm-pc-clean-mark"
                          title={`全部 ${sum.steps.total_steps} 步已收官`}
                        >
                          <IconCheck size={11} />
                        </span>
                      ) : (
                        <span
                          className={`pm-pc-pill pm-mono ${
                            isStepsInProgress(sum) ? 'is-active' : 'is-planned'
                          }`}
                          title={`已完成 ${sum.steps.completed_steps} / 共 ${sum.steps.total_steps} 步`}
                        >
                          {sum.steps.completed_steps}/{sum.steps.total_steps}
                        </span>
                      )}
                    </div>

                    <div className="pm-pc-hover-actions" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        className={`pm-pc-act-btn ${proj.pinned ? 'is-pinned' : ''}`}
                        title={proj.pinned ? '取消置顶' : '置顶项目'}
                        onClick={() => onTogglePin(proj.path)}
                      >
                        {proj.pinned ? <IconPinFilled size={11} /> : <IconPin size={11} />}
                      </button>
                      <button
                        type="button"
                        className="pm-pc-act-btn"
                        title="刷新此项目状态"
                        onClick={() => onRefreshOne(proj.path)}
                      >
                        <IconRefresh size={11} />
                      </button>
                      <button
                        type="button"
                        className="pm-pc-act-btn is-danger"
                        title="从监控列表移除（不删除磁盘文件）"
                        onClick={() => onRemoveProject(proj.path, proj.name)}
                      >
                        <IconX size={11} />
                      </button>
                    </div>
                  </div>

                  {/* Row 2: Slim Progress Bar + % + Fixes Chip + Clickable Branch */}
                  <div className="pm-pc-row-meta">
                    {!sum ? (
                      <span className="pm-pc-skeleton-line short" />
                    ) : !sum.exists ? (
                      <span className="pm-pc-missing-path pm-mono">{proj.path}</span>
                    ) : sum.steps.has_steps_dir ? (
                      <>
                        <span
                          className="pm-pc-progress-track"
                          title={`分段进度 ${sum.steps.completed_segments}/${sum.steps.total_segments} (${progressPct}%)`}
                        >
                          <span
                            className={`pm-pc-progress-fill is-${health}`}
                            style={{
                              width: `${Math.max(progressPct, sum.steps.total_steps > 0 ? 4 : 0)}%`,
                            }}
                          />
                        </span>
                        <span className="pm-pc-pct pm-mono">{progressPct}%</span>
                        {sum.steps.open_fixes > 0 && (
                          <button
                            type="button"
                            className="pm-pc-meta-chip is-fix pm-mono"
                            title={`${sum.steps.open_fixes} 项待修复，点击直达待修复清单`}
                            onClick={(e) => {
                              e.stopPropagation();
                              if (onSelectProjectToFixes) {
                                onSelectProjectToFixes(proj.path);
                              } else {
                                onSelectProject(proj.path);
                              }
                            }}
                          >
                            修{sum.steps.open_fixes}
                          </button>
                        )}
                        {sum.git.is_repo && sum.git.branch && (
                          <span
                            className="pm-pc-branch-hint pm-mono"
                            title={`Git 分支：${sum.git.branch}${dirty > 0 ? `（${dirty} 处本地变更）` : ''}${sum.git.ahead > 0 ? ` · 领先 ${sum.git.ahead}` : ''}${sum.git.behind > 0 ? ` · 落后 ${sum.git.behind}` : ''}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              if (onSelectProjectToGit) {
                                onSelectProjectToGit(proj.path);
                              } else {
                                onSelectProject(proj.path);
                              }
                            }}
                          >
                            <IconBranch size={9} />
                            <span className="pm-pc-branch-name">{sum.git.branch}</span>
                            {dirty > 0 && <span className="pm-pc-dirty-num">·{dirty}</span>}
                            {sum.git.ahead > 0 && (
                              <span className="pm-pc-sync-num">↑{sum.git.ahead}</span>
                            )}
                            {sum.git.behind > 0 && (
                              <span className="pm-pc-sync-num">↓{sum.git.behind}</span>
                            )}
                          </span>
                        )}
                      </>
                    ) : (
                      <>
                        <span className="pm-pc-nosteps-hint">未建开发步骤</span>
                        {sum.git.is_repo && sum.git.branch && (
                          <span
                            className="pm-pc-branch-hint pm-mono"
                            title={`Git 分支：${sum.git.branch}${dirty > 0 ? `（${dirty} 处本地变更）` : ''}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              if (onSelectProjectToGit) {
                                onSelectProjectToGit(proj.path);
                              } else {
                                onSelectProject(proj.path);
                              }
                            }}
                          >
                            <IconBranch size={9} />
                            <span className="pm-pc-branch-name">{sum.git.branch}</span>
                            {dirty > 0 && <span className="pm-pc-dirty-num">·{dirty}</span>}
                          </span>
                        )}
                      </>
                    )}
                  </div>

                  {/* Row 3: Next Focus / Current Step / Path Hint */}
                  <div className="pm-pc-row-bottom">
                    {!sum ? (
                      <span className="pm-pc-skeleton-line long" />
                    ) : !sum.exists ? (
                      <div className="pm-pc-missing-msg">
                        <IconAlert size={11} />
                        <span>目录不存在</span>
                      </div>
                    ) : sum.steps.has_steps_dir ? (
                      sum.steps.next_segment ? (
                        <span className="pm-pc-focus-preview">
                          <span className="pm-pc-focus-tag pm-mono">{sum.steps.next_segment}</span>
                          <span className="pm-pc-focus-text">
                            {sum.steps.next_segment_title || sum.steps.current_step_title || ''}
                          </span>
                        </span>
                      ) : sum.steps.current_step != null ? (
                        <span className="pm-pc-focus-preview">
                          <span className="pm-pc-focus-tag pm-mono">
                            {String(sum.steps.current_step).padStart(2, '0')}
                          </span>
                          <span className="pm-pc-focus-text">
                            {sum.steps.current_step_title || ''}
                          </span>
                        </span>
                      ) : (
                        <span className="pm-pc-focus-empty">
                          {sum.steps.completed_steps > 0 ? '全部步骤已收官' : '暂无步骤条目'}
                        </span>
                      )
                    ) : (
                      <span className="pm-pc-focus-empty pm-mono" title={proj.path}>
                        {hint ? `${hint}/${proj.name}` : proj.path}
                      </span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Bottom Fleet Summary Footer */}
      <div className="pm-ps-footer">
        <div className="pm-ps-footer-summary">
          {fleetStats.total === 0 ? (
            <span className="pm-ps-footer-muted">尚未加入监控项目</span>
          ) : (
            <>
              <span className="pm-ps-foot-stat is-roadmap">{fleetStats.roadmap} 路线图</span>
              {fleetStats.active > 0 && (
                <span className="pm-ps-foot-stat is-active">{fleetStats.active} 进行中</span>
              )}
              {fleetStats.fixes > 0 && (
                <span className="pm-ps-foot-stat is-fixes">{fleetStats.fixes} 待修</span>
              )}
            </>
          )}
        </div>
        {lastUpdatedAt && (
          <span
            className="pm-ps-footer-time pm-mono"
            title={`上次状态检查：${new Date(lastUpdatedAt).toLocaleTimeString()}`}
          >
            {formatClockTime(lastUpdatedAt)}
          </span>
        )}
      </div>

      {/* Right Edge Draggable Resizer */}
      <div
        className="pm-sidebar-resizer"
        onPointerDown={handleResizeDown}
        onDoubleClick={() => {
          onResizeWidth(264);
          onResizeCommit(264);
        }}
        role="separator"
        aria-orientation="vertical"
        aria-label="拖拽调整左侧栏宽度"
        title="拖动调整宽度，双击还原 264px"
      />
    </aside>
  );
};
