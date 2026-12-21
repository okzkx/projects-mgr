import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  pathCompareKey,
  type ProjectEntry,
  type ProjectSummary,
  type SidebarFilter,
  type SidebarSort,
} from '../types/workspace';
import {
  IconBranch,
  IconCheck,
  IconPin,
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
  onResizeWidth: (width: number) => void;
  onResizeCommit: (width: number) => void;
  onSelectProject: (path: string) => void;
  onTogglePin: (path: string) => void;
  onRefreshAll: () => void;
  onRefreshOne: (path: string) => void;
  onRemoveProject: (path: string, name: string) => void;
  onOpenAddModal: () => void;
}

const FILTER_DEFS: { id: SidebarFilter; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'active_steps', label: '进行中' },
  { id: 'dirty_git', label: '有变更' },
  { id: 'sync_pending', label: '待同步' },
  { id: 'has_fixes', label: '有修复' },
  { id: 'has_steps', label: '有步骤' },
];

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

function isStepsActive(s: ProjectSummary | undefined): boolean {
  if (!s || !s.exists || !s.steps.has_steps_dir) return false;
  return (
    Boolean(s.steps.next_segment && s.steps.next_segment.length > 0) ||
    (s.steps.total_segments > 0 && s.steps.completed_segments < s.steps.total_segments)
  );
}

function matchesFilter(filter: SidebarFilter, s: ProjectSummary | undefined): boolean {
  switch (filter) {
    case 'all':
      return true;
    case 'active_steps':
      return isStepsActive(s);
    case 'dirty_git':
      return Boolean(s && s.exists && s.git.is_repo && totalDirty(s) > 0);
    case 'sync_pending':
      return Boolean(s && s.exists && s.git.is_repo && (s.git.ahead > 0 || s.git.behind > 0));
    case 'has_fixes':
      return Boolean(s && s.exists && s.steps.has_steps_dir && s.steps.open_fixes > 0);
    case 'has_steps':
      return Boolean(s && s.exists && s.steps.has_steps_dir);
  }
}

function healthClass(s: ProjectSummary | undefined): string {
  if (!s) return 'is-healthy';
  if (!s.exists) return 'is-missing_path';
  if (s.git.conflicts > 0) return 'is-conflict';
  if (totalDirty(s) > 0) return 'is-dirty';
  if (isStepsActive(s)) return 'is-active_steps';
  return 'is-healthy';
}

function statusRank(s: ProjectSummary | undefined): number {
  if (!s) return 7;
  if (!s.exists) return 1;
  if (s.git.conflicts > 0) return 0;
  if (s.steps.open_fixes > 0) return 2;
  if (totalDirty(s) > 0) return 3;
  if (s.git.ahead > 0 || s.git.behind > 0) return 4;
  if (isStepsActive(s)) return 5;
  return 6;
}

export const ProjectSidebar: React.FC<ProjectSidebarProps> = ({
  width,
  projects,
  summaries,
  parentHints,
  selectedProjectPath,
  refreshing,
  onResizeWidth,
  onResizeCommit,
  onSelectProject,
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

  const filterCounts = useMemo(() => {
    const map: Record<SidebarFilter, number> = {
      all: projects.length,
      active_steps: 0,
      dirty_git: 0,
      sync_pending: 0,
      has_fixes: 0,
      has_steps: 0,
    };
    for (const p of projects) {
      const s = summaries[pathCompareKey(p.path)];
      for (const f of FILTER_DEFS) {
        if (f.id !== 'all' && matchesFilter(f.id, s)) {
          map[f.id] += 1;
        }
      }
    }
    return map;
  }, [projects, summaries]);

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
        (s?.git.branch ?? '').toLowerCase().includes(q)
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
      latest = Math.max(220, Math.min(480, Math.round(startW + (ev.clientX - startX))));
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
      <div className="pm-sb-header">
        <div className="pm-sb-title-wrap">
          <span className="pm-sb-title">监控项目</span>
          <span className="pm-sb-count pm-mono">{projects.length}</span>
        </div>

        <div className="pm-sb-actions">
          <button
            type="button"
            className="pm-icon-btn"
            onClick={onOpenAddModal}
            title="添加项目、批量扫描或导入旧插件"
          >
            <IconPlus size={13} />
          </button>
          <button
            type="button"
            className="pm-icon-btn"
            onClick={onRefreshAll}
            disabled={refreshing || projects.length === 0}
            title="并发刷新全部项目状态"
          >
            <IconRefresh size={13} className={refreshing ? 'pm-spin' : undefined} />
          </button>
          <div className="pm-sort-wrap" ref={sortRef}>
            <button
              type="button"
              className={`pm-icon-btn ${sort !== 'default' || sortOpen ? 'is-active' : ''}`}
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

      <div className="pm-sb-controls">
        <div className="pm-search-box">
          <IconSearch size={12} className="pm-search-icon" />
          <input
            type="text"
            className="pm-search-input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索项目名、分支或路径..."
          />
          {query && (
            <button
              type="button"
              className="pm-card-op-btn"
              onClick={() => setQuery('')}
              title="清除搜索"
            >
              <IconX size={11} />
            </button>
          )}
        </div>

        <div className="pm-filter-grid" role="tablist" aria-label="按项目状态筛选">
          {FILTER_DEFS.map((f) => (
            <button
              key={f.id}
              type="button"
              role="tab"
              aria-selected={filter === f.id}
              className={`pm-filter-chip ${filter === f.id ? 'is-active' : ''}`}
              onClick={() => setFilter(f.id === filter && f.id !== 'all' ? 'all' : f.id)}
            >
              <span>{f.label}</span>
              <span className="pm-mono pm-filter-num">{filterCounts[f.id]}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="pm-sb-list" role="listbox" aria-label="项目监控列表">
        {projects.length === 0 ? (
          <div className="pm-sb-empty">
            <div className="pm-sb-empty-title">还没有加入任何本地项目</div>
            <div className="pm-sb-empty-desc">
              支持单目录添加、扫描父目录两层批量加入，或一键只读导入旧插件清单。
            </div>
            <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
              <IconPlus size={12} />
              <span>添加第一个项目</span>
            </button>
          </div>
        ) : visibleProjects.length === 0 ? (
          <div className="pm-sb-empty">
            <div className="pm-sb-empty-desc">当前筛选条件下没有匹配项目</div>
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
          visibleProjects.map((proj) => {
            const key = pathCompareKey(proj.path);
            const sum = summaries[key];
            const isSelected = key === selectedKey;
            const hint = parentHints[key];
            const dirty = totalDirty(sum);
            const progressRatio =
              sum && sum.steps.total_segments > 0
                ? Math.min(1, sum.steps.completed_segments / sum.steps.total_segments)
                : 0;
            const isAllStepsDone =
              Boolean(sum?.steps.has_steps_dir) &&
              (sum?.steps.total_segments ?? 0) > 0 &&
              sum!.steps.completed_segments >= sum!.steps.total_segments;

            return (
              <div
                key={proj.path}
                role="option"
                aria-selected={isSelected}
                tabIndex={0}
                className={`pm-proj-card ${isSelected ? 'is-selected' : ''}`}
                onClick={() => onSelectProject(proj.path)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    onSelectProject(proj.path);
                  }
                }}
              >
                <div className="pm-card-row1">
                  <div className="pm-card-name-wrap">
                    <span className={`pm-health-dot ${healthClass(sum)}`} />
                    <span className="pm-card-name" title={proj.path}>
                      {proj.name}
                    </span>
                    {hint && <span className="pm-parent-hint pm-mono">{hint}</span>}
                  </div>

                  <div className={`pm-card-hover-ops ${proj.pinned ? 'has-pin' : ''}`}>
                    <button
                      type="button"
                      className={`pm-card-op-btn ${proj.pinned ? 'is-pinned' : ''}`}
                      title={proj.pinned ? '取消置顶' : '置顶项目'}
                      onClick={(e) => {
                        e.stopPropagation();
                        onTogglePin(proj.path);
                      }}
                    >
                      <IconPin size={11} />
                    </button>
                    <button
                      type="button"
                      className="pm-card-op-btn"
                      title="立即刷新该项目"
                      onClick={(e) => {
                        e.stopPropagation();
                        onRefreshOne(proj.path);
                      }}
                    >
                      <IconRefresh size={11} />
                    </button>
                    <button
                      type="button"
                      className="pm-card-op-btn is-danger"
                      title="移出监控列表（不删除本地文件夹）"
                      onClick={(e) => {
                        e.stopPropagation();
                        onRemoveProject(proj.path, proj.name);
                      }}
                    >
                      <IconX size={11} />
                    </button>
                  </div>
                </div>

                <div className="pm-card-row2 pm-mono">
                  {sum && !sum.exists ? (
                    <span className="pm-pill is-danger">目录失效</span>
                  ) : sum?.git.is_repo ? (
                    <>
                      <span className="pm-branch-chip" title={sum.git.branch || 'HEAD'}>
                        <IconBranch size={10} />
                        {sum.git.branch || 'HEAD'}
                      </span>
                      {sum.git.conflicts > 0 && (
                        <span className="pm-pill is-danger">冲突 {sum.git.conflicts}</span>
                      )}
                      {dirty > 0 ? (
                        <span className="pm-pill is-dirty">改 {dirty}</span>
                      ) : (
                        <span className="pm-pill is-success">干净</span>
                      )}
                      {sum.git.ahead > 0 && <span className="pm-pill">↑{sum.git.ahead}</span>}
                      {sum.git.behind > 0 && <span className="pm-pill">↓{sum.git.behind}</span>}
                    </>
                  ) : (
                    <span className="pm-pill">非 Git 目录</span>
                  )}
                </div>

                {sum?.steps.has_steps_dir && (
                  <div className="pm-card-steps-row pm-mono">
                    <div className="pm-progress-track">
                      <div
                        className={`pm-progress-fill ${isAllStepsDone ? 'is-done' : ''}`}
                        style={{ width: `${Math.round(progressRatio * 100)}%` }}
                      />
                    </div>
                    <span>
                      {sum.steps.completed_segments}/{sum.steps.total_segments}
                    </span>
                    {sum.steps.next_segment && (
                      <span className="pm-pill is-accent">→{sum.steps.next_segment}</span>
                    )}
                    {sum.steps.open_fixes > 0 && (
                      <span className="pm-pill is-danger">修 {sum.steps.open_fixes}</span>
                    )}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>

      <div
        className="pm-sidebar-resizer"
        onPointerDown={handleResizeDown}
        role="separator"
        aria-orientation="vertical"
        aria-label="拖拽调整左侧栏宽度"
      />
    </aside>
  );
};
