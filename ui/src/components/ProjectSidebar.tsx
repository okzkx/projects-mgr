import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  pathCompareKey,
  type ActiveTopic,
  type ProjectEntry,
  type ProjectSummary,
  type SidebarFilter,
  type SidebarSort,
} from '../types/workspace';
import { useContextMenu, type ContextMenuEntry } from './ContextMenu';
import { usePresence } from '../utils/usePresence';
import {
  IconAlert,
  IconBranch,
  IconCheck,
  IconCloudSync,
  IconFilter,
  IconGitClone,
  IconPin,
  IconPinFilled,
  IconPlus,
  IconPull,
  IconPush,
  IconRefresh,
  IconSearch,
  IconSort,
  IconX,
} from './Icons';
import { buildProjectContextMenuItems } from './projectContextMenu';

interface ProjectSidebarProps {
  width: number;
  projects: ProjectEntry[];
  summaries: Record<string, ProjectSummary>;
  parentHints: Record<string, string>;
  selectedProjectPath: string | null;
  recentlyAddedPath?: string | null;
  sort?: SidebarSort;
  refreshing: boolean;
  fetchingAll?: boolean;
  pullingAll?: boolean;
  pushingAll?: boolean;
  lastUpdatedAt?: number | null;
  onChangeSort?: (sort: SidebarSort) => void;
  onResizeWidth: (width: number) => void;
  onResizeCommit: (width: number) => void;
  onResizingChange?: (resizing: boolean) => void;
  onSelectProject: (path: string) => void;
  onSelectProjectToGit?: (path: string) => void;
  onSelectProjectToFixes?: (path: string) => void;
  onOpenProjectTopic?: (path: string, topic: ActiveTopic) => void;
  onOpenInExplorer?: (path: string) => void;
  onOpenInTerminal?: (path: string) => void;
  onCopyPath?: (path: string) => void;
  onTogglePin: (path: string) => void;
  onRefreshAll: () => void;
  onFetchAll?: () => void;
  onPullAll?: () => void;
  onPushAll?: () => void;
  onGitFetchOne?: (path: string, name: string) => void;
  onGitPullOne?: (path: string, name: string) => void;
  onGitPushOne?: (path: string, name: string) => void;
  onRefreshOne: (path: string) => void;
  onRemoveProject: (path: string, name: string) => void;
  onOpenAddModal: () => void;
  onOpenCloneModal?: () => void;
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
  { id: 'latest_git_commit', label: '最新 Git 提交' },
  { id: 'status_priority', label: '状态优先' },
  { id: 'recent_opened', label: '最近打开' },
  { id: 'name_asc', label: '名称 A-Z' },
];

function totalDirty(s: ProjectSummary | undefined): number {
  if (!s) return 0;
  return s.git.staged + s.git.unstaged + s.git.untracked + s.git.conflicts;
}

function isUnpublishedBranch(s: ProjectSummary | undefined): boolean {
  if (!s || !s.exists || !s.git.is_repo) return false;
  return Boolean(
    s.git.has_remote && !s.git.upstream && !s.git.detached_head && s.git.branch,
  );
}

function needsRemoteSync(s: ProjectSummary | undefined): boolean {
  if (!s || !s.exists || !s.git.is_repo) return false;
  return s.git.ahead > 0 || s.git.behind > 0 || isUnpublishedBranch(s);
}

function isSyncedWithRemote(s: ProjectSummary | undefined): boolean {
  if (!s || !s.exists || !s.git.is_repo) return false;
  return Boolean(
    s.git.upstream && s.git.ahead === 0 && s.git.behind === 0 && totalDirty(s) === 0,
  );
}

function displayBranchName(s: ProjectSummary): string {
  if (s.git.branch) {
    return s.git.detached_head ? `游离@${s.git.branch}` : s.git.branch;
  }
  return s.git.detached_head ? '游离 HEAD' : '未知分支';
}

function formatCommitTimestamp(sec: number | null | undefined): string {
  if (!sec || !Number.isFinite(sec) || sec <= 0) return '';
  const d = new Date(sec * 1000);
  const yyyy = d.getFullYear();
  const mm = String(d.getMonth() + 1).padStart(2, '0');
  const dd = String(d.getDate()).padStart(2, '0');
  const hh = String(d.getHours()).padStart(2, '0');
  const mi = String(d.getMinutes()).padStart(2, '0');
  return `${yyyy}-${mm}-${dd} ${hh}:${mi}`;
}

function buildGitDetailLines(s: ProjectSummary): string[] {
  if (!s.git.is_repo) return [];
  const branchText = displayBranchName(s);
  const lines: string[] = [
    `Git 分支：${branchText}${s.git.upstream ? ` → ${s.git.upstream}` : ''}`,
  ];
  const commitTime = formatCommitTimestamp(s.git.last_commit_at);
  if (commitTime) {
    lines.push(`最近提交：${commitTime}`);
  }
  if (s.git.error) {
    lines.push(`Git 状态异常：${s.git.error}`);
    return lines;
  }
  const dirty = totalDirty(s);
  if (dirty > 0) {
    const parts: string[] = [];
    if (s.git.conflicts > 0) parts.push(`冲突 ${s.git.conflicts}`);
    if (s.git.staged > 0) parts.push(`已暂存 ${s.git.staged}`);
    if (s.git.unstaged > 0) parts.push(`未暂存 ${s.git.unstaged}`);
    if (s.git.untracked > 0) parts.push(`未跟踪 ${s.git.untracked}`);
    lines.push(`本地未提交：共 ${dirty} 项（${parts.join(' / ')}）`);
  } else {
    lines.push('本地工作区：干净（无未提交变更）');
  }
  if (s.git.upstream) {
    if (s.git.ahead === 0 && s.git.behind === 0) {
      lines.push(`远端同步：与 ${s.git.upstream} 保持最新`);
    } else {
      const syncParts: string[] = [];
      if (s.git.ahead > 0) syncParts.push(`领先 ${s.git.ahead} 笔待推送`);
      if (s.git.behind > 0) syncParts.push(`落后 ${s.git.behind} 笔待拉取`);
      lines.push(`远端同步：${syncParts.join('，')}`);
    }
  } else if (isUnpublishedBranch(s)) {
    lines.push('远端同步：已配置远端，但当前分支尚未推送发布');
  } else if (!s.git.has_remote) {
    lines.push('远端同步：纯本地仓库（未配置远端）');
  }
  return lines;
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
    const allSegsDone =
      s.steps.total_segments === 0 || s.steps.completed_segments >= s.steps.total_segments;
    if (s.steps.total_steps > 0 && s.steps.completed_steps >= s.steps.total_steps && allSegsDone) {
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
      return needsRemoteSync(s);
  }
}

function statusRank(s: ProjectSummary | undefined): number {
  if (!s) return 7;
  if (!s.exists) return 1;
  if (s.git.conflicts > 0) return 0;
  if (isStepsInProgress(s)) return 2;
  if (s.steps.open_fixes > 0) return 3;
  if (totalDirty(s) > 0) return 4;
  if (needsRemoteSync(s)) return 5;
  if (s.steps.has_steps_dir && s.steps.total_steps > 0 && s.steps.completed_steps < s.steps.total_steps) {
    return 6;
  }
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
  recentlyAddedPath = null,
  sort: controlledSort,
  refreshing,
  fetchingAll = false,
  pullingAll = false,
  pushingAll = false,
  lastUpdatedAt,
  onChangeSort,
  onResizeWidth,
  onResizeCommit,
  onResizingChange,
  onSelectProject,
  onSelectProjectToGit,
  onSelectProjectToFixes,
  onOpenProjectTopic,
  onOpenInExplorer,
  onOpenInTerminal,
  onCopyPath,
  onTogglePin,
  onRefreshAll,
  onFetchAll,
  onPullAll,
  onPushAll,
  onGitFetchOne,
  onGitPullOne,
  onGitPushOne,
  onRefreshOne,
  onRemoveProject,
  onOpenAddModal,
  onOpenCloneModal,
}) => {
  const { openContextMenu } = useContextMenu();
  const [query, setQuery] = useState('');
  const [searchOpen, setSearchOpen] = useState(false);
  const [filter, setFilter] = useState<SidebarFilter>('all');
  const [filterOpen, setFilterOpen] = useState(false);
  const [localSort, setLocalSort] = useState<SidebarSort>(controlledSort ?? 'default');
  const [sortOpen, setSortOpen] = useState(false);
  const filterPresence = usePresence(filterOpen, 120);
  const sortPresence = usePresence(sortOpen, 120);
  const [resizing, setResizing] = useState(false);
  const sortRef = useRef<HTMLDivElement>(null);
  const filterRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  const sort: SidebarSort = controlledSort ?? localSort;
  const applySort = (next: SidebarSort) => {
    setLocalSort(next);
    onChangeSort?.(next);
  };

  useEffect(() => {
    if (!sortOpen && !filterOpen) return;
    const onDown = (e: MouseEvent) => {
      if (sortOpen && sortRef.current && !sortRef.current.contains(e.target as Node)) {
        setSortOpen(false);
      }
      if (filterOpen && filterRef.current && !filterRef.current.contains(e.target as Node)) {
        setFilterOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setSortOpen(false);
        setFilterOpen(false);
      }
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [sortOpen, filterOpen]);

  useEffect(() => {
    if (searchOpen) {
      window.setTimeout(() => searchInputRef.current?.focus(), 0);
    }
  }, [searchOpen]);

  const selectedKey = pathCompareKey(selectedProjectPath);
  const recentlyAddedKey = pathCompareKey(recentlyAddedPath);

  const fleetStats = useMemo(() => {
    let roadmap = 0;
    let active = 0;
    let fixes = 0;
    let dirty = 0;
    let sync = 0;
    let repos = 0;
    let behindRepos = 0;
    let aheadRepos = 0;
    for (const p of projects) {
      const s = summaries[pathCompareKey(p.path)];
      if (s && s.exists && s.git.is_repo) {
        repos += 1;
        if (s.git.behind > 0) behindRepos += 1;
        if (s.git.ahead > 0 || isUnpublishedBranch(s)) aheadRepos += 1;
      }
      if (matchesFilter('has_steps', s)) roadmap += 1;
      if (matchesFilter('active_steps', s)) active += 1;
      if (matchesFilter('has_fixes', s)) fixes += 1;
      if (matchesFilter('dirty_git', s)) dirty += 1;
      if (matchesFilter('sync_pending', s)) sync += 1;
    }
    return {
      total: projects.length,
      repos,
      roadmap,
      active,
      fixes,
      dirty,
      sync,
      behindRepos,
      aheadRepos,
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
      if (sort === 'latest_git_commit') {
        const ta = summaries[ka]?.git.last_commit_at ?? null;
        const tb = summaries[kb]?.git.last_commit_at ?? null;
        if (ta !== tb) {
          if (ta == null) return 1;
          if (tb == null) return -1;
          return tb - ta;
        }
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
    onResizingChange?.(true);

    const onMove = (ev: PointerEvent) => {
      latest = Math.max(210, Math.min(440, Math.round(startW + (ev.clientX - startX))));
      onResizeWidth(latest);
    };
    const onUp = () => {
      setResizing(false);
      onResizingChange?.(false);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      onResizeCommit(latest);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  };

  const handleOpenSidebarBgMenu = (e: React.MouseEvent) => {
    const items: ContextMenuEntry[] = [
      { kind: 'header', id: 'sb-bg-header', label: '监控项目栏', subtitle: `共 ${projects.length} 个项目` },
      {
        kind: 'item',
        id: 'sb-add-project',
        label: '添加本地项目...',
        icon: <IconPlus size={13} />,
        onSelect: onOpenAddModal,
      },
      ...(onOpenCloneModal
        ? [
            {
              kind: 'item' as const,
              id: 'sb-clone-repo',
              label: '克隆 Git 仓库...',
              icon: <IconGitClone size={13} />,
              onSelect: onOpenCloneModal,
            },
          ]
        : []),
      {
        kind: 'item',
        id: 'sb-refresh-all',
        label: '刷新全部项目状态',
        icon: <IconRefresh size={13} />,
        shortcut: 'Ctrl+R',
        disabled: refreshing || projects.length === 0,
        onSelect: onRefreshAll,
      },
    ];
    if (fleetStats.repos > 0 && (onFetchAll || onPullAll || onPushAll)) {
      items.push({ kind: 'separator', id: 'sb-sep-git' });
      if (onFetchAll) {
        items.push({
          kind: 'item',
          id: 'sb-fetch-all',
          label: '全量 Git Fetch',
          icon: <IconCloudSync size={13} />,
          disabled: fetchingAll,
          onSelect: onFetchAll,
        });
      }
      if (onPullAll) {
        items.push({
          kind: 'item',
          id: 'sb-pull-all',
          label:
            fleetStats.behindRepos > 0
              ? `全量 Git Pull (↓${fleetStats.behindRepos})`
              : '全量 Git Pull',
          icon: <IconPull size={13} />,
          disabled: pullingAll || pushingAll,
          onSelect: onPullAll,
        });
      }
      if (onPushAll) {
        items.push({
          kind: 'item',
          id: 'sb-push-all',
          label:
            fleetStats.aheadRepos > 0
              ? `全量 Git Push (↑${fleetStats.aheadRepos})`
              : '全量 Git Push',
          icon: <IconPush size={13} />,
          disabled: pushingAll || pullingAll,
          onSelect: onPushAll,
        });
      }
    }
    if (query || filter !== 'all') {
      items.push(
        { kind: 'separator', id: 'sb-sep-reset' },
        {
          kind: 'item',
          id: 'sb-reset-filter',
          label: '重置搜索与筛选',
          icon: <IconX size={13} />,
          onSelect: () => {
            setQuery('');
            setFilter('all');
          },
        },
      );
    }
    openContextMenu(e, items, { ariaLabel: '监控项目栏操作菜单' });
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
            className={`pm-icon-btn pm-ps-icon-btn ${searchOpen || query ? 'is-active' : ''}`}
            onClick={() => {
              if (searchOpen) {
                setQuery('');
                setSearchOpen(false);
              } else {
                setFilterOpen(false);
                setSortOpen(false);
                setSearchOpen(true);
              }
            }}
            title={searchOpen ? '收起并清空搜索' : '搜索项目、步骤或路径'}
            aria-label="搜索项目"
            aria-expanded={searchOpen}
          >
            <IconSearch size={12} />
          </button>

          <div className="pm-sort-wrap" ref={filterRef}>
            <button
              type="button"
              className={`pm-icon-btn pm-ps-icon-btn ${filter !== 'all' || filterOpen ? 'is-active' : ''}`}
              onClick={() => {
                setSortOpen(false);
                setFilterOpen((v) => !v);
              }}
              title="按项目状态分类筛选"
              aria-label="分类筛选"
              aria-expanded={filterOpen}
            >
              <IconFilter size={12} />
              {filter !== 'all' && <span className="pm-sb-action-dot" aria-hidden="true" />}
            </button>
            {filterPresence.mounted && (
              <div
                className="pm-sort-menu pm-filter-menu"
                data-state={filterPresence.dataState}
                aria-hidden={filterPresence.dataState === 'exit' || undefined}
                role="menu"
                aria-label="按项目状态筛选"
              >
                <div className="pm-sort-menu-label">分类筛选</div>
                {[
                  { id: 'all' as SidebarFilter, label: '全部', count: fleetStats.total, show: true },
                  { id: 'has_steps' as SidebarFilter, label: '路线图', count: fleetStats.roadmap, show: true },
                  { id: 'active_steps' as SidebarFilter, label: '进行中', count: fleetStats.active, show: true },
                  { id: 'has_fixes' as SidebarFilter, label: '待修', count: fleetStats.fixes, show: fleetStats.fixes > 0 || filter === 'has_fixes' },
                  { id: 'dirty_git' as SidebarFilter, label: '未提交', count: fleetStats.dirty, show: fleetStats.dirty > 0 || filter === 'dirty_git' },
                  { id: 'sync_pending' as SidebarFilter, label: '待同步', count: fleetStats.sync, show: fleetStats.sync > 0 || filter === 'sync_pending' },
                ]
                  .filter((opt) => opt.show)
                  .map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      role="menuitemradio"
                      aria-checked={filter === opt.id}
                      className={`pm-sort-item ${filter === opt.id ? 'is-active' : ''}`}
                      onClick={() => {
                        setFilter(opt.id);
                        setFilterOpen(false);
                      }}
                    >
                      <span>{opt.label}</span>
                      <span className="pm-filter-menu-right">
                        <span className="pm-mono pm-filter-menu-num">{opt.count}</span>
                        {filter === opt.id && <IconCheck size={12} />}
                      </span>
                    </button>
                  ))}
              </div>
            )}
          </div>

          <button
            type="button"
            className="pm-icon-btn pm-ps-icon-btn"
            onClick={onOpenAddModal}
            title="添加本地项目或克隆 Git 仓库"
          >
            <IconPlus size={13} />
          </button>
          {onFetchAll && (
            <button
              type="button"
              className={`pm-icon-btn pm-ps-icon-btn ${fetchingAll ? 'is-active' : ''}`}
              onClick={onFetchAll}
              disabled={fetchingAll || fleetStats.repos === 0}
              title="对全部有远端的监控仓库执行安全 git fetch，刷新最新领先/落后状态"
            >
              <IconCloudSync size={13} className={fetchingAll ? 'pm-spin' : undefined} />
            </button>
          )}
          {onPullAll && (
            <button
              type="button"
              className={`pm-icon-btn pm-ps-icon-btn ${pullingAll || fleetStats.behindRepos > 0 ? 'is-active' : ''}`}
              onClick={onPullAll}
              disabled={pullingAll || pushingAll || fleetStats.repos === 0}
              title={
                pullingAll
                  ? '正在并发拉取全部监控仓库...'
                  : fleetStats.behindRepos > 0
                    ? `一键全量 Git Pull（当前 ${fleetStats.behindRepos} 个项目落后远端待拉取）`
                    : '一键全量 Git Pull（并发拉取全部有远端监控仓库当前分支更新）'
              }
            >
              <IconPull size={13} />
            </button>
          )}
          {onPushAll && (
            <button
              type="button"
              className={`pm-icon-btn pm-ps-icon-btn ${pushingAll || fleetStats.aheadRepos > 0 ? 'is-active' : ''}`}
              onClick={onPushAll}
              disabled={pushingAll || pullingAll || fleetStats.repos === 0}
              title={
                pushingAll
                  ? '正在并发推送全部有待推提交的仓库...'
                  : fleetStats.aheadRepos > 0
                    ? `一键全量 Git Push（当前 ${fleetStats.aheadRepos} 个项目有待推送提交或未发布分支，绝不 --force）`
                    : '一键全量 Git Push（并发安全推送全部有待推提交的监控仓库，绝不 --force）'
              }
            >
              <IconPush size={13} />
            </button>
          )}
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
              onClick={() => {
                setFilterOpen(false);
                setSortOpen((v) => !v);
              }}
              title={`切换项目排序方式（当前：${SORT_DEFS.find((d) => d.id === sort)?.label ?? '默认顺序'}，置顶始终优先）`}
            >
              <IconSort size={13} />
            </button>
            {sortPresence.mounted && (
              <div
                className="pm-sort-menu"
                data-state={sortPresence.dataState}
                aria-hidden={sortPresence.dataState === 'exit' || undefined}
                role="menu"
              >
                <div className="pm-sort-menu-label">排序方式（置顶始终最前）</div>
                {SORT_DEFS.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={sort === item.id}
                    className={`pm-sort-item ${sort === item.id ? 'is-active' : ''}`}
                    onClick={() => {
                      applySort(item.id);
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

      {/* 默认收起不占空间：仅在点击搜索图标或激活分类筛选时按需 Grid 平滑展开 */}
      <div
        className="pm-grid-collapse"
        data-open={searchOpen || Boolean(query) || filter !== 'all' ? 'true' : 'false'}
        aria-hidden={!(searchOpen || query || filter !== 'all') || undefined}
      >
        <div className="pm-grid-collapse-inner">
          <div className="pm-sb-controls">
            {(searchOpen || query) && (
              <div className="pm-ps-search-box">
                <IconSearch size={12} className="pm-ps-search-icon" />
                <input
                  ref={searchInputRef}
                  type="text"
                  className="pm-ps-search-input"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Escape') {
                      setQuery('');
                      setSearchOpen(false);
                    }
                  }}
                  placeholder="搜索项目、步骤或路径..."
                  aria-label="搜索监控项目"
                />
                <button
                  type="button"
                  className="pm-icon-btn pm-ps-clear-btn"
                  onClick={() => {
                    setQuery('');
                    setSearchOpen(false);
                  }}
                  title="清空并收起搜索"
                  aria-label="关闭搜索"
                >
                  <IconX size={11} />
                </button>
              </div>
            )}

            {filter !== 'all' && (
              <div className="pm-sb-active-filter">
                <span>
                  分类：
                  <strong>
                    {filter === 'has_steps'
                      ? '路线图'
                      : filter === 'active_steps'
                        ? '进行中'
                        : filter === 'has_fixes'
                          ? '待修'
                          : filter === 'dirty_git'
                            ? '未提交'
                            : '待同步'}
                  </strong>
                  <span className="pm-mono" style={{ marginLeft: 4 }}>
                    ({visibleProjects.length})
                  </span>
                </span>
                <button
                  type="button"
                  className="pm-icon-btn pm-ps-clear-btn"
                  onClick={() => setFilter('all')}
                  title="恢复显示全部项目"
                  aria-label="清除分类筛选"
                >
                  <IconX size={11} />
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Main Scrollable Project List */}
      <div className="pm-ps-scroll" onContextMenu={handleOpenSidebarBgMenu}>
        {projects.length === 0 ? (
          <div className="pm-sb-empty">
            <div className="pm-sb-empty-title">还没有加入任何本地项目</div>
            <div className="pm-sb-empty-desc">
              点击上方 + 输入或选择本地工程文件夹路径，即可加入监控。
            </div>
            <div className="pm-sb-empty-actions">
              <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
                <IconPlus size={12} />
                <span>添加本地项目</span>
              </button>
              {onOpenCloneModal && (
                <button type="button" className="pm-btn" onClick={onOpenCloneModal}>
                  <IconGitClone size={12} />
                  <span>克隆 Git 仓库</span>
                </button>
              )}
            </div>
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
              const isRecentlyAdded = Boolean(recentlyAddedKey) && key === recentlyAddedKey;
              const hint = parentHints[key];
              const showParentHint = duplicateNames.has(proj.name.toLowerCase()) && Boolean(hint);
              const health = resolveCardHealth(sum);
              const dirty = totalDirty(sum);

              const hasSegs = Boolean(sum?.steps.has_steps_dir && sum.steps.total_segments > 0);
              const hasSteps = Boolean(sum?.steps.has_steps_dir && sum.steps.total_steps > 0);
              const doneRatio = hasSegs
                ? Math.min(100, (sum!.steps.completed_segments / sum!.steps.total_segments) * 100)
                : hasSteps
                  ? Math.min(100, (sum!.steps.completed_steps / sum!.steps.total_steps) * 100)
                  : 0;
              const activeRatio = hasSegs
                ? Math.min(
                    100 - doneRatio,
                    ((sum!.steps.in_progress_segments ?? 0) / sum!.steps.total_segments) * 100,
                  )
                : hasSteps
                  ? Math.min(
                      100 - doneRatio,
                      ((sum!.steps.in_progress_steps ?? 0) / sum!.steps.total_steps) * 100,
                    )
                  : 0;
              const progressPct = Math.round(doneRatio);

              const isAllStepsDone =
                Boolean(sum?.steps.has_steps_dir) &&
                (sum?.steps.total_steps ?? 0) > 0 &&
                sum!.steps.completed_steps >= sum!.steps.total_steps &&
                (sum!.steps.total_segments === 0 ||
                  sum!.steps.completed_segments >= sum!.steps.total_segments);

              const plannedSteps = sum
                ? Math.max(
                    0,
                    sum.steps.total_steps -
                      sum.steps.completed_steps -
                      (sum.steps.in_progress_steps ?? 0),
                  )
                : 0;

              const gitDetailLines = sum && sum.exists ? buildGitDetailLines(sum) : [];
              const nonConflictDirty = sum
                ? sum.git.staged + sum.git.unstaged + sum.git.untracked
                : 0;
              const unpubBranch = isUnpublishedBranch(sum);
              const syncedRemote = isSyncedWithRemote(sum);

              const cardTooltip = [
                proj.path,
                ...gitDetailLines,
                sum
                  ? !sum.exists
                    ? '状态：目录不可访问或已被移动'
                    : !sum.steps.has_steps_dir
                      ? '步骤：未发现开发步骤目录（仅识别 .agents/steps）'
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
              ]
                .filter(Boolean)
                .join('\n');

              const gitRowTooltip = [
                ...gitDetailLines,
                '点击直达该项目 Git 管理工作台',
              ]
                .filter(Boolean)
                .join('\n');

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
                  } ${health === 'missing' ? 'is-missing' : ''} ${
                    isRecentlyAdded ? 'pm-card-arriving pm-card-just-succeeded' : ''
                  }`}
                  onClick={() => onSelectProject(proj.path)}
                  onContextMenu={(e) => {
                    const items = buildProjectContextMenuItems(proj, sum, {
                      onOpenInExplorer,
                      onOpenInTerminal,
                      onCopyPath,
                      onOpenTopic: onOpenProjectTopic,
                      onTogglePin,
                      onRefreshOne,
                      onGitFetchOne,
                      onGitPullOne,
                      onGitPushOne,
                      onRemoveProject,
                    });
                    openContextMenu(e, items, { ariaLabel: `${proj.name} 项目操作菜单` });
                  }}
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

                  {/* Row 2: Slim Progress Bar + % + Fixes Chip + Next Segment Preview */}
                  <div className="pm-pc-row-meta">
                    {!sum ? (
                      <span className="pm-pc-skeleton-line short" />
                    ) : !sum.exists ? (
                      <span className="pm-pc-missing-path pm-mono">{proj.path}</span>
                    ) : sum.steps.has_steps_dir ? (
                      <>
                        <span
                          className="pm-pc-progress-track"
                          title={
                            sum.steps.total_segments > 0
                              ? `分段进度 ${sum.steps.completed_segments}/${sum.steps.total_segments} (${progressPct}%)`
                              : `步骤进度 ${sum.steps.completed_steps}/${sum.steps.total_steps} (${progressPct}%)`
                          }
                        >
                          {doneRatio > 0 && (
                            <span
                              className="pm-pc-progress-seg is-done"
                              style={{ width: `${doneRatio}%` }}
                            />
                          )}
                          {activeRatio > 0 && (
                            <span
                              className="pm-pc-progress-seg is-active"
                              style={{ width: `${activeRatio}%` }}
                            />
                          )}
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
                        {sum.steps.next_segment ? (
                          <span className="pm-pc-focus-preview">
                            <span className="pm-pc-focus-tag pm-mono">{sum.steps.next_segment}</span>
                            {(sum.steps.next_segment_title || sum.steps.current_step_title) && (
                              <span className="pm-pc-focus-text">
                                {sum.steps.next_segment_title || sum.steps.current_step_title}
                              </span>
                            )}
                          </span>
                        ) : sum.steps.current_step != null ? (
                          <span className="pm-pc-focus-preview">
                            <span className="pm-pc-focus-tag pm-mono">
                              {String(sum.steps.current_step).padStart(2, '0')}
                            </span>
                            {sum.steps.current_step_title && (
                              <span className="pm-pc-focus-text">
                                {sum.steps.current_step_title}
                              </span>
                            )}
                          </span>
                        ) : (
                          <span className="pm-pc-focus-empty">
                            {sum.steps.completed_steps > 0 ? '全部步骤已收官' : '暂无步骤条目'}
                          </span>
                        )}
                      </>
                    ) : (
                      <>
                        <span className="pm-pc-nosteps-hint">未建步骤</span>
                        <span className="pm-pc-focus-empty pm-mono" title={proj.path}>
                          {hint ? `${hint}/${proj.name}` : proj.path}
                        </span>
                      </>
                    )}
                  </div>

                  {/* Row 3: Dedicated Git Status Row (or Missing Warning / Loading) */}
                  {!sum ? (
                    <div className="pm-pc-row-bottom">
                      <span className="pm-pc-skeleton-line long" />
                    </div>
                  ) : !sum.exists ? (
                    <div className="pm-pc-row-bottom">
                      <div className="pm-pc-missing-msg">
                        <IconAlert size={11} />
                        <span>目录不存在</span>
                      </div>
                    </div>
                  ) : sum.git.is_repo ? (
                    <div
                      className={`pm-pc-row-git ${
                        sum.git.conflicts > 0
                          ? 'is-conflict'
                          : dirty > 0
                            ? 'is-dirty'
                            : sum.git.ahead > 0 || sum.git.behind > 0 || unpubBranch
                              ? 'is-sync'
                              : syncedRemote
                                ? 'is-synced'
                                : ''
                      }`}
                      title={gitRowTooltip}
                      onClick={(e) => {
                        e.stopPropagation();
                        if (onSelectProjectToGit) {
                          onSelectProjectToGit(proj.path);
                        } else {
                          onSelectProject(proj.path);
                        }
                      }}
                    >
                      <span className="pm-pc-git-branch pm-mono">
                        <IconBranch size={10} className="pm-pc-git-branch-ico" />
                        <span className="pm-pc-git-branch-name">{displayBranchName(sum)}</span>
                      </span>

                      <span className="pm-pc-git-badges">
                        {sum.git.error ? (
                          <span className="pm-pc-git-badge is-conflict">Git异常</span>
                        ) : (
                          <>
                            {sum.git.conflicts > 0 && (
                              <span className="pm-pc-git-badge is-conflict pm-mono">
                                冲突 {sum.git.conflicts}
                              </span>
                            )}
                            {nonConflictDirty > 0 && (
                              <span className="pm-pc-git-badge is-dirty pm-mono">
                                <span className="pm-pc-git-dot" />
                                未提交 {nonConflictDirty}
                              </span>
                            )}
                            {sum.git.ahead > 0 && (
                              <span className="pm-pc-git-badge is-ahead pm-mono">
                                未推 ↑{sum.git.ahead}
                              </span>
                            )}
                            {sum.git.behind > 0 && (
                              <span className="pm-pc-git-badge is-behind pm-mono">
                                待拉 ↓{sum.git.behind}
                              </span>
                            )}
                            {unpubBranch && (
                              <span className="pm-pc-git-badge is-unpub">未发布 ↑</span>
                            )}
                            {syncedRemote && (
                              <span className="pm-pc-git-badge is-synced">
                                <IconCheck size={9} />
                                <span>已最新</span>
                              </span>
                            )}
                            {!syncedRemote &&
                              dirty === 0 &&
                              sum.git.ahead === 0 &&
                              sum.git.behind === 0 &&
                              !unpubBranch && (
                                <span className="pm-pc-git-badge is-local">
                                  {sum.git.has_remote ? '游离' : '纯本地'}
                                </span>
                              )}
                          </>
                        )}
                      </span>
                    </div>
                  ) : null}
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
              {fleetStats.dirty > 0 && (
                <button
                  type="button"
                  className={`pm-ps-foot-btn is-dirty ${filter === 'dirty_git' ? 'is-active' : ''}`}
                  onClick={() => setFilter(filter === 'dirty_git' ? 'all' : 'dirty_git')}
                  title="点击筛选有本地未提交变更的仓库"
                >
                  {fleetStats.dirty} 未提交
                </button>
              )}
              {fleetStats.sync > 0 && (
                <button
                  type="button"
                  className={`pm-ps-foot-btn is-sync ${filter === 'sync_pending' ? 'is-active' : ''}`}
                  onClick={() => setFilter(filter === 'sync_pending' ? 'all' : 'sync_pending')}
                  title="点击筛选待推送/待拉取或未发布分支的仓库"
                >
                  {fleetStats.sync} 待同步
                </button>
              )}
              {fleetStats.repos > 0 && fleetStats.dirty === 0 && fleetStats.sync === 0 && (
                <span className="pm-ps-foot-stat is-synced" title="所有已关联上游的监控仓库均干净且与远端一致">
                  ✓ Git 干净
                </span>
              )}
              {fleetStats.fixes > 0 && (
                <button
                  type="button"
                  className={`pm-ps-foot-btn is-fixes ${filter === 'has_fixes' ? 'is-active' : ''}`}
                  onClick={() => setFilter(filter === 'has_fixes' ? 'all' : 'has_fixes')}
                  title="点击筛选存在待修复项的项目"
                >
                  {fleetStats.fixes} 待修
                </button>
              )}
              {fleetStats.dirty === 0 && fleetStats.sync === 0 && fleetStats.fixes === 0 && (
                <span className="pm-ps-foot-stat is-roadmap">{fleetStats.roadmap} 路线图</span>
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
