import React, { useMemo, useState } from 'react';
import {
  pathCompareKey,
  type ActiveTopic,
  type ProjectEntry,
  type ProjectSummary,
} from '../types/workspace';
import { useContextMenu } from './ContextMenu';
import {
  IconBranch,
  IconCloudSync,
  IconFiles,
  IconGitClone,
  IconPin,
  IconPlus,
  IconPull,
  IconPush,
  IconRefresh,
  IconSteps,
} from './Icons';
import { buildProjectContextMenuItems } from './projectContextMenu';

interface OverviewPaneProps {
  projects: ProjectEntry[];
  summaries: Record<string, ProjectSummary>;
  parentHints: Record<string, string>;
  refreshing: boolean;
  fetchingAll: boolean;
  pullingAll?: boolean;
  pushingAll?: boolean;
  onRefreshAll: () => void;
  onFetchAll: () => void;
  onPullAll?: () => void;
  onPushAll?: () => void;
  onOpenAddModal: () => void;
  onOpenCloneModal?: () => void;
  onOpenProjectTopic: (projectPath: string, topic: ActiveTopic) => void;
  onOpenInExplorer?: (projectPath: string) => void;
  onOpenInTerminal?: (projectPath: string) => void;
  onCopyPath?: (projectPath: string) => void;
  onTogglePin?: (projectPath: string) => void;
  onRefreshOne?: (projectPath: string) => void;
  onGitFetchOne?: (projectPath: string, projectName: string) => void;
  onGitPullOne?: (projectPath: string, projectName: string) => void;
  onGitPushOne?: (projectPath: string, projectName: string) => void;
  onRemoveProject?: (projectPath: string, projectName: string) => void;
}

type OverviewFilter = 'all' | 'active' | 'dirty' | 'sync' | 'fixes' | 'steps';
type OverviewSort = 'recent_opened' | 'latest_git_commit' | 'name_asc';

function dirtyCountOf(s?: ProjectSummary): number {
  if (!s || !s.git.is_repo) return 0;
  return s.git.staged + s.git.unstaged + s.git.untracked + s.git.conflicts;
}

function isUnpublishedOf(s?: ProjectSummary): boolean {
  if (!s || !s.exists || !s.git.is_repo) return false;
  return Boolean(s.git.has_remote && !s.git.upstream && !s.git.detached_head && s.git.branch);
}

function needsSyncOf(s?: ProjectSummary): boolean {
  if (!s || !s.exists || !s.git.is_repo) return false;
  return s.git.ahead > 0 || s.git.behind > 0 || isUnpublishedOf(s);
}

export const OverviewPane: React.FC<OverviewPaneProps> = ({
  projects,
  summaries,
  parentHints,
  refreshing,
  fetchingAll,
  pullingAll = false,
  pushingAll = false,
  onRefreshAll,
  onFetchAll,
  onPullAll,
  onPushAll,
  onOpenAddModal,
  onOpenCloneModal,
  onOpenProjectTopic,
  onOpenInExplorer,
  onOpenInTerminal,
  onCopyPath,
  onTogglePin,
  onRefreshOne,
  onGitFetchOne,
  onGitPullOne,
  onGitPushOne,
  onRemoveProject,
}) => {
  const { openContextMenu } = useContextMenu();
  const [filter, setFilter] = useState<OverviewFilter>('all');
  const [sortMode, setSortMode] = useState<OverviewSort>('recent_opened');
  const [query, setQuery] = useState('');

  const metrics = useMemo(() => {
    let dirtyRepos = 0;
    let needSync = 0;
    let behindRepos = 0;
    let aheadRepos = 0;
    let activeSteps = 0;
    let openFixesTotal = 0;
    let withSteps = 0;

    for (const p of projects) {
      const s = summaries[pathCompareKey(p.path)];
      if (!s) continue;
      if (dirtyCountOf(s) > 0) dirtyRepos += 1;
      if (needsSyncOf(s)) needSync += 1;
      if (s.exists && s.git.is_repo) {
        if (s.git.behind > 0) behindRepos += 1;
        if (s.git.ahead > 0 || isUnpublishedOf(s)) aheadRepos += 1;
      }
      if (s.steps.has_steps_dir) {
        withSteps += 1;
        if (s.steps.completed_segments < s.steps.total_segments) activeSteps += 1;
        openFixesTotal += s.steps.open_fixes;
      }
    }
    return {
      total: projects.length,
      dirtyRepos,
      needSync,
      behindRepos,
      aheadRepos,
      activeSteps,
      openFixesTotal,
      withSteps,
    };
  }, [projects, summaries]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return projects
      .filter((p) => {
        const s = summaries[pathCompareKey(p.path)];
        const dirty = dirtyCountOf(s);
        const sync = needsSyncOf(s);
        const hasSteps = Boolean(s?.steps.has_steps_dir);
        const inProgress = Boolean(
          hasSteps && s && s.steps.completed_segments < s.steps.total_segments,
        );
        const hasFixes = Boolean(s && s.steps.open_fixes > 0);

        if (filter === 'active' && !inProgress) return false;
        if (filter === 'dirty' && dirty === 0) return false;
        if (filter === 'sync' && !sync) return false;
        if (filter === 'fixes' && !hasFixes) return false;
        if (filter === 'steps' && !hasSteps) return false;

        if (q) {
          const hay = `${p.name} ${p.path} ${s?.git.branch ?? ''} ${p.note ?? ''}`.toLowerCase();
          if (!hay.includes(q)) return false;
        }
        return true;
      })
      .sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
        if (sortMode === 'latest_git_commit') {
          const ta = summaries[pathCompareKey(a.path)]?.git.last_commit_at ?? null;
          const tb = summaries[pathCompareKey(b.path)]?.git.last_commit_at ?? null;
          if (ta !== tb) {
            if (ta == null) return 1;
            if (tb == null) return -1;
            return tb - ta;
          }
          return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
        }
        if (sortMode === 'name_asc') {
          return a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
        }
        return b.last_opened - a.last_opened;
      });
  }, [filter, projects, query, sortMode, summaries]);

  return (
    <div className="pm-overview">
      <div className="pm-overview-inner">
        <header className="pm-ov-hero">
          <div className="pm-ov-head">
            <div>
              <h1 className="pm-ov-title">全部项目总览指挥台</h1>
              <p className="pm-ov-sub">
                一屏汇聚所有监控仓库的 Git 变更、远端同步与严格单路径 <code>.agents/steps</code> 进度，点击直达任一专题
              </p>
            </div>
            <div className="pm-ov-actions">
              <button
                type="button"
                className="pm-btn"
                disabled={fetchingAll}
                onClick={onFetchAll}
                title="对所有含远端的监控仓库执行安全 git fetch"
              >
                <IconCloudSync size={12} />
                <span>{fetchingAll ? '全量 Fetch 中...' : '全量 Fetch'}</span>
              </button>
              {onPullAll && (
                <button
                  type="button"
                  className="pm-btn"
                  disabled={pullingAll || pushingAll}
                  onClick={onPullAll}
                  title="并发拉取全部监控仓库当前分支的远端更新（无远端或已是最新自动跳过）"
                >
                  <IconPull size={12} />
                  <span>
                    {pullingAll
                      ? '全量 Pull 中...'
                      : metrics.behindRepos > 0
                        ? `全量 Pull (↓${metrics.behindRepos})`
                        : '全量 Pull'}
                  </span>
                </button>
              )}
              {onPushAll && (
                <button
                  type="button"
                  className="pm-btn"
                  disabled={pushingAll || pullingAll}
                  onClick={onPushAll}
                  title="并发安全推送全部有待推提交或未发布分支的监控仓库（绝不 --force）"
                >
                  <IconPush size={12} />
                  <span>
                    {pushingAll
                      ? '全量 Push 中...'
                      : metrics.aheadRepos > 0
                        ? `全量 Push (↑${metrics.aheadRepos})`
                        : '全量 Push'}
                  </span>
                </button>
              )}
              <button
                type="button"
                className="pm-btn"
                disabled={refreshing}
                onClick={onRefreshAll}
              >
                <IconRefresh size={12} className={refreshing ? 'pm-spin' : undefined} />
                <span>刷新全部</span>
              </button>
              {onOpenCloneModal && (
                <button
                  type="button"
                  className="pm-btn"
                  onClick={onOpenCloneModal}
                  title="从远程 Git 地址克隆仓库到本地并自动加入监控"
                >
                  <IconGitClone size={12} />
                  <span>克隆仓库</span>
                </button>
              )}
              <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
                <IconPlus size={12} />
                <span>添加项目</span>
              </button>
            </div>
          </div>

          <div className="pm-ov-kpis">
            <div className="pm-ov-kpi">
              <span className="pm-ov-kpi-val">{metrics.total}</span>
              <span className="pm-ov-kpi-label">监控项目总数</span>
            </div>
            <div className="pm-ov-kpi">
              <span className={`pm-ov-kpi-val ${metrics.dirtyRepos > 0 ? 'is-warn' : ''}`}>
                {metrics.dirtyRepos}
              </span>
              <span className="pm-ov-kpi-label">有未提交变更</span>
            </div>
            <div className="pm-ov-kpi">
              <span className="pm-ov-kpi-val">{metrics.needSync}</span>
              <span className="pm-ov-kpi-label">待同步分支</span>
            </div>
            <div className="pm-ov-kpi">
              <span className="pm-ov-kpi-val is-accent">{metrics.activeSteps}</span>
              <span className="pm-ov-kpi-label">施工中步骤项目</span>
            </div>
            <div className="pm-ov-kpi">
              <span className={`pm-ov-kpi-val ${metrics.openFixesTotal > 0 ? 'is-danger' : ''}`}>
                {metrics.openFixesTotal}
              </span>
              <span className="pm-ov-kpi-label">未修复条目总计</span>
            </div>
          </div>
        </header>

        <div className="pm-ov-controls">
          <div className="pm-ov-filters">
            {(
              [
                ['all', '全部', metrics.total],
                ['active', '施工中', metrics.activeSteps],
                ['dirty', '有变更', metrics.dirtyRepos],
                ['sync', '待同步', metrics.needSync],
                ['fixes', '有修复', metrics.openFixesTotal],
                ['steps', '有步骤', metrics.withSteps],
              ] as const
            ).map(([k, label, cnt]) => (
              <button
                key={k}
                type="button"
                className={`pm-ov-pill ${filter === k ? 'is-active' : ''}`}
                onClick={() => setFilter(k)}
              >
                <span>{label}</span>
                <span className="pm-ov-pill-num">{cnt}</span>
              </button>
            ))}
          </div>

          <div className="pm-ov-filters">
            {(
              [
                ['recent_opened', '最近打开'],
                ['latest_git_commit', '最新 Git 提交'],
                ['name_asc', '名称 A-Z'],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                className={`pm-ov-pill ${sortMode === k ? 'is-active' : ''}`}
                onClick={() => setSortMode(k)}
                title={`按${label}排序（置顶项目始终最前）`}
              >
                <span>{label}</span>
              </button>
            ))}
          </div>

          <input
            type="text"
            className="pm-ov-search"
            placeholder="按项目名、路径、分支或备注筛选..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>

        {projects.length === 0 ? (
          <div className="pm-ov-empty">
            <p>还没有加入任何本地监控项目。</p>
            <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
              添加第一个项目
            </button>
          </div>
        ) : filtered.length === 0 ? (
          <div className="pm-ov-empty">当前筛选条件下没有匹配的项目。</div>
        ) : (
          <div className="pm-ov-grid">
            {filtered.map((proj) => {
              const key = pathCompareKey(proj.path);
              const s = summaries[key];
              const hint = parentHints[key];
              const dirty = dirtyCountOf(s);
              const hasSteps = Boolean(s?.steps.has_steps_dir);
              const totalSeg = s?.steps.total_segments ?? 0;
              const doneSeg = s?.steps.completed_segments ?? 0;
              const activeSeg = s?.steps.in_progress_segments ?? 0;
              const totalStep = s?.steps.total_steps ?? 0;
              const doneStep = s?.steps.completed_steps ?? 0;
              const activeStep = s?.steps.in_progress_steps ?? 0;
              const doneRatio =
                totalSeg > 0
                  ? Math.min(100, (doneSeg / totalSeg) * 100)
                  : totalStep > 0
                    ? Math.min(100, (doneStep / totalStep) * 100)
                    : 0;
              const activeRatio =
                totalSeg > 0
                  ? Math.min(100 - doneRatio, (activeSeg / totalSeg) * 100)
                  : totalStep > 0
                    ? Math.min(100 - doneRatio, (activeStep / totalStep) * 100)
                    : 0;
              const pct = Math.round(doneRatio);

              return (
                <article
                  key={proj.path}
                  className="pm-ov-card"
                  onContextMenu={(e) => {
                    const items = buildProjectContextMenuItems(proj, s, {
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
                >
                  <div className="pm-ov-card-head">
                    <div className="pm-ov-card-title-row">
                      {proj.pinned && <IconPin size={12} className="pm-ov-pin" />}
                      <h3 className="pm-ov-card-name" title={proj.path}>
                        {proj.name}
                      </h3>
                      {hint && <span className="pm-ov-hint">{hint}</span>}
                    </div>
                    {s?.git.is_repo && s.git.branch && (
                      <span className="pm-pill pm-mono">
                        <IconBranch size={11} />
                        {s.git.branch}
                      </span>
                    )}
                  </div>

                  <div className="pm-ov-card-path pm-mono" title={proj.path}>
                    {proj.path}
                  </div>

                  <div className="pm-ov-badges">
                    {s?.git.is_repo ? (
                      <>
                        {s.git.conflicts > 0 && (
                          <span className="pm-pill is-danger pm-mono">冲突 {s.git.conflicts}</span>
                        )}
                        {dirty > 0 ? (
                          <span className="pm-pill is-dirty pm-mono">未提交 {dirty}</span>
                        ) : s.git.upstream && s.git.ahead === 0 && s.git.behind === 0 ? (
                          <span className="pm-pill is-success">✓ 已与远端最新</span>
                        ) : !isUnpublishedOf(s) && s.git.ahead === 0 && s.git.behind === 0 ? (
                          <span className="pm-pill">{s.git.has_remote ? '工作区干净' : '纯本地'}</span>
                        ) : null}
                        {s.git.ahead > 0 && (
                          <span className="pm-pill is-accent pm-mono">未推 ↑{s.git.ahead}</span>
                        )}
                        {s.git.behind > 0 && (
                          <span className="pm-pill is-accent pm-mono">待拉 ↓{s.git.behind}</span>
                        )}
                        {isUnpublishedOf(s) && (
                          <span className="pm-pill is-accent">分支未发布 ↑</span>
                        )}
                      </>
                    ) : (
                      <span className="pm-pill">非 Git 目录</span>
                    )}
                    {hasSteps && s && s.steps.open_fixes > 0 && (
                      <span className="pm-pill is-danger pm-mono">
                        {s.steps.open_fixes} 待修复
                      </span>
                    )}
                  </div>

                  {hasSteps && s ? (
                    <div className="pm-ov-steps-box">
                      <div className="pm-ov-steps-meta">
                        <span>
                          步骤进度 {doneSeg}/{totalSeg} 段（{pct}%）
                        </span>
                        {s.steps.next_segment && (
                          <span className="pm-ov-next pm-mono">→ {s.steps.next_segment}</span>
                        )}
                      </div>
                      <div className="pm-ov-bar">
                        {doneRatio > 0 && (
                          <div className="pm-ov-bar-fill" style={{ width: `${doneRatio}%` }} />
                        )}
                        {activeRatio > 0 && (
                          <div className="pm-ov-bar-active" style={{ width: `${activeRatio}%` }} />
                        )}
                      </div>
                    </div>
                  ) : (
                    <div className="pm-ov-no-steps">未启用 .agents/steps</div>
                  )}

                  <div className="pm-ov-card-foot">
                    <button
                      type="button"
                      className="pm-ov-jump-btn"
                      onClick={() => onOpenProjectTopic(proj.path, 'steps')}
                    >
                      <IconSteps size={12} />
                      <span>开发步骤</span>
                    </button>
                    <button
                      type="button"
                      className="pm-ov-jump-btn"
                      onClick={() => onOpenProjectTopic(proj.path, 'git')}
                    >
                      <IconBranch size={12} />
                      <span>Git 管理</span>
                    </button>
                    <button
                      type="button"
                      className="pm-ov-jump-btn"
                      onClick={() => onOpenProjectTopic(proj.path, 'files')}
                    >
                      <IconFiles size={12} />
                      <span>文件预览</span>
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
