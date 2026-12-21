import React, { useCallback, useEffect, useRef, useState } from 'react';
import './git-workbench.css';
import type { ProjectsMgrTransport } from '../../transport/types';
import type {
  GitParsedDiffDto,
  GitRepoOverviewDto,
  GitWorkingFileDto,
  GitWorkingStatusDto,
} from '../../types/git';
import { ChangesView, type SelectedWorkingFile } from './ChangesView';
import { IconBranch, IconChanges, IconCommit, IconRefresh } from './GitIcons';

export interface GitPaneProps {
  projectPath: string;
  transport: ProjectsMgrTransport;
  projectChangeNonce: number;
  onGitMutated: () => void;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

function pickFirstWorkingFile(
  st: GitWorkingStatusDto | null,
  focusFile?: string | null,
): GitWorkingFileDto | null {
  if (!st) return null;
  const all = [...st.conflicted, ...st.staged, ...st.unstaged, ...st.untracked];
  if (focusFile) {
    const matched = all.find((f) => f.path === focusFile);
    if (matched) return matched;
  }
  return all[0] || null;
}

export const GitPane: React.FC<GitPaneProps> = ({
  projectPath,
  transport,
  projectChangeNonce,
  onGitMutated,
  onToast,
}) => {
  const [subTab, setSubTab] = useState<'changes' | 'history'>('changes');
  const [isGitRepo, setIsGitRepo] = useState<boolean | null>(null);
  const [overview, setOverview] = useState<GitRepoOverviewDto | null>(null);
  const [status, setStatus] = useState<GitWorkingStatusDto | null>(null);

  const [selectedWorking, setSelectedWorking] = useState<SelectedWorkingFile | null>(null);
  const [workingDiff, setWorkingDiff] = useState<GitParsedDiffDto | null>(null);
  const [workingDiffLoading, setWorkingDiffLoading] = useState(false);
  const [workingDiffError, setWorkingDiffError] = useState<string | null>(null);

  const [diffMode, setDiffMode] = useState<'unified' | 'split'>('unified');
  const [ignoreWhitespace, setIgnoreWhitespace] = useState(false);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [actionBusy, setActionBusy] = useState(false);

  const pathRef = useRef(projectPath);
  const selectedWorkingRef = useRef(selectedWorking);
  const ignoreWhitespaceRef = useRef(ignoreWhitespace);
  const workingDiffReqIdRef = useRef(0);
  const debounceTimerRef = useRef<number | null>(null);
  const initialMountNonceRef = useRef(projectChangeNonce);

  pathRef.current = projectPath;
  selectedWorkingRef.current = selectedWorking;
  ignoreWhitespaceRef.current = ignoreWhitespace;

  const loadWorkingDiff = useCallback(
    async (
      repoPath: string,
      file: SelectedWorkingFile,
      opts?: { ignoreWhitespace?: boolean; silent?: boolean },
    ) => {
      const reqId = ++workingDiffReqIdRef.current;
      if (!opts?.silent) {
        setWorkingDiffLoading(true);
        setWorkingDiffError(null);
      }
      try {
        const data = await transport.gitGetWorkingDiff({
          repoPath,
          filePath: file.path,
          origPath: file.origPath ?? null,
          staged: file.section === 'staged',
          untracked: file.section === 'untracked',
          ignoreWhitespace: opts?.ignoreWhitespace ?? ignoreWhitespaceRef.current,
        });
        if (reqId !== workingDiffReqIdRef.current || pathRef.current !== repoPath) return;
        setWorkingDiffError(null);
        setWorkingDiff(data);
      } catch (err) {
        if (reqId !== workingDiffReqIdRef.current) return;
        if (!opts?.silent) {
          setWorkingDiff(null);
          setWorkingDiffError(err instanceof Error ? err.message : String(err));
        }
      } finally {
        if (reqId === workingDiffReqIdRef.current && !opts?.silent) {
          setWorkingDiffLoading(false);
        }
      }
    },
    [transport],
  );

  const reconcileWorkingSelection = useCallback(
    (
      repoPath: string,
      nextStatus: GitWorkingStatusDto,
      opts?: { silent?: boolean; resetSelection?: boolean },
    ) => {
      const current = selectedWorkingRef.current;
      const diffOpts = opts?.silent ? { silent: true } : undefined;

      if (!opts?.resetSelection && current) {
        const buckets = {
          staged: nextStatus.staged,
          unstaged: nextStatus.unstaged,
          untracked: nextStatus.untracked,
          conflicted: nextStatus.conflicted,
        };
        const same = buckets[current.section].find((f) => f.path === current.path);
        if (same) {
          const nextSel: SelectedWorkingFile = {
            path: same.path,
            section: same.section,
            origPath: same.origPath,
          };
          setSelectedWorking(nextSel);
          void loadWorkingDiff(repoPath, nextSel, diffOpts);
          return;
        }
        const moved = [
          ...nextStatus.conflicted,
          ...nextStatus.staged,
          ...nextStatus.unstaged,
          ...nextStatus.untracked,
        ].find((f) => f.path === current.path);
        if (moved) {
          const nextSel: SelectedWorkingFile = {
            path: moved.path,
            section: moved.section,
            origPath: moved.origPath,
          };
          setSelectedWorking(nextSel);
          void loadWorkingDiff(repoPath, nextSel, diffOpts);
          return;
        }
      }

      const first = pickFirstWorkingFile(nextStatus);
      if (first) {
        const nextSel: SelectedWorkingFile = {
          path: first.path,
          section: first.section,
          origPath: first.origPath,
        };
        setSelectedWorking(nextSel);
        void loadWorkingDiff(repoPath, nextSel, diffOpts);
      } else {
        setSelectedWorking(null);
        setWorkingDiff(null);
        setWorkingDiffError(null);
      }
    },
    [loadWorkingDiff],
  );

  const loadBundle = useCallback(
    async (repoPath: string, opts?: { initial?: boolean; silent?: boolean }) => {
      if (!repoPath) return;
      if (opts?.initial) {
        setLoading(true);
        setLoadError(null);
      } else if (!opts?.silent) {
        setRefreshing(true);
      }
      try {
        const bundle = await transport.gitLoadBundle({
          repoPath,
          historyLimit: 80,
          watchFilePath: selectedWorkingRef.current?.path ?? null,
        });
        if (pathRef.current !== repoPath) return;
        setIsGitRepo(bundle.isGitRepo);
        setOverview(bundle.overview);
        setStatus(bundle.status);

        if (!bundle.isGitRepo || !bundle.status) {
          setSelectedWorking(null);
          setWorkingDiff(null);
          return;
        }

        reconcileWorkingSelection(repoPath, bundle.status, {
          silent: Boolean(opts?.silent),
          resetSelection: Boolean(opts?.initial),
        });
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (opts?.initial) setLoadError(msg);
        else if (!opts?.silent) onToast(msg, { tone: 'error' });
      } finally {
        if (opts?.initial) setLoading(false);
        if (!opts?.silent) setRefreshing(false);
      }
    },
    [onToast, reconcileWorkingSelection, transport],
  );

  useEffect(() => {
    setSelectedWorking(null);
    setWorkingDiff(null);
    setWorkingDiffError(null);
    void loadBundle(projectPath, { initial: true });
  }, [loadBundle, projectPath]);

  // 响应 Rust 文件监听器推送（300ms 防抖静默刷新）
  useEffect(() => {
    if (projectChangeNonce === initialMountNonceRef.current) return;
    if (debounceTimerRef.current !== null) {
      window.clearTimeout(debounceTimerRef.current);
    }
    debounceTimerRef.current = window.setTimeout(() => {
      debounceTimerRef.current = null;
      void loadBundle(pathRef.current, { silent: true });
    }, 300);
    return () => {
      if (debounceTimerRef.current !== null) {
        window.clearTimeout(debounceTimerRef.current);
      }
    };
  }, [loadBundle, projectChangeNonce]);

  const handleSelectWorkingFile = useCallback(
    (file: GitWorkingFileDto) => {
      const nextSel: SelectedWorkingFile = {
        path: file.path,
        section: file.section,
        origPath: file.origPath,
      };
      setSelectedWorking(nextSel);
      void loadWorkingDiff(projectPath, nextSel);
    },
    [loadWorkingDiff, projectPath],
  );

  const handleStage = useCallback(
    async (paths: string[], all = false) => {
      setActionBusy(true);
      try {
        const nextStatus = await transport.gitStage({ repoPath: projectPath, paths, all });
        setStatus(nextStatus);
        reconcileWorkingSelection(projectPath, nextStatus);
        onGitMutated();
      } catch (err) {
        onToast(`暂存失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
      } finally {
        setActionBusy(false);
      }
    },
    [onGitMutated, onToast, projectPath, reconcileWorkingSelection, transport],
  );

  const handleUnstage = useCallback(
    async (paths: string[], all = false) => {
      setActionBusy(true);
      try {
        const nextStatus = await transport.gitUnstage({ repoPath: projectPath, paths, all });
        setStatus(nextStatus);
        reconcileWorkingSelection(projectPath, nextStatus);
        onGitMutated();
      } catch (err) {
        onToast(`取消暂存失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      } finally {
        setActionBusy(false);
      }
    },
    [onGitMutated, onToast, projectPath, reconcileWorkingSelection, transport],
  );

  const handleDiscard = useCallback(
    async (paths: string[], untracked: boolean) => {
      setActionBusy(true);
      try {
        const nextStatus = await transport.gitDiscard({
          repoPath: projectPath,
          paths,
          untracked,
        });
        setStatus(nextStatus);
        reconcileWorkingSelection(projectPath, nextStatus);
        onGitMutated();
        onToast(untracked ? '已删除未跟踪文件' : '已丢弃本地修改');
      } catch (err) {
        onToast(`丢弃失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
      } finally {
        setActionBusy(false);
      }
    },
    [onGitMutated, onToast, projectPath, reconcileWorkingSelection, transport],
  );

  const handleCommit = useCallback(
    async (message: string, amend: boolean) => {
      setActionBusy(true);
      try {
        await transport.gitCommit({ repoPath: projectPath, message, amend });
        onToast(amend ? '已修改上次提交' : '提交成功');
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleToggleIgnoreWhitespace = useCallback(() => {
    setIgnoreWhitespace((prev) => {
      const next = !prev;
      if (selectedWorkingRef.current) {
        void loadWorkingDiff(projectPath, selectedWorkingRef.current, { ignoreWhitespace: next });
      }
      return next;
    });
  }, [loadWorkingDiff, projectPath]);

  const totalDirty = status?.counts.total || 0;

  return (
    <div className="pane-git">
      <div className="git-wb-bar">
        <div className="git-wb-bar-left">
          {overview && (
            <div className="bar-pill" title={overview.upstream || overview.branch}>
              <IconBranch size={13} />
              <span className="pill-title mono">{overview.branch}</span>
              {(overview.ahead > 0 || overview.behind > 0) && (
                <span className="ab-badge mono">
                  {overview.ahead > 0 ? `↑${overview.ahead}` : ''}
                  {overview.behind > 0 ? `↓${overview.behind}` : ''}
                </span>
              )}
              {overview.activeOperation && <span className="op-tag">{overview.activeOperation}</span>}
            </div>
          )}

          <div className="view-tabs" role="tablist" aria-label="Git 视图">
            <button
              type="button"
              role="tab"
              aria-selected={subTab === 'changes'}
              className={`view-tab ${subTab === 'changes' ? 'is-active' : ''}`}
              onClick={() => setSubTab('changes')}
            >
              <IconChanges size={12} />
              <span>本地变更</span>
              {totalDirty > 0 && <span className="git-tab-count mono">{totalDirty}</span>}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={subTab === 'history'}
              className={`view-tab ${subTab === 'history' ? 'is-active' : ''}`}
              onClick={() => setSubTab('history')}
            >
              <IconCommit size={12} />
              <span>提交历史</span>
            </button>
          </div>
        </div>

        <div className="git-wb-bar-right">
          <button
            type="button"
            className={`icon-btn refresh-btn ${refreshing ? 'is-spinning' : ''}`}
            disabled={refreshing || loading}
            onClick={() => void loadBundle(projectPath)}
            title="刷新 Git 状态"
          >
            <IconRefresh size={13} />
          </button>
        </div>
      </div>

      <div className="workbench-body">
        {loading ? (
          <div className="empty-state">正在读取 Git 仓库状态...</div>
        ) : loadError ? (
          <div className="empty-state is-error">
            <div className="empty-title">读取 Git 状态失败</div>
            <div className="empty-sub">{loadError}</div>
            <button type="button" className="btn" onClick={() => void loadBundle(projectPath, { initial: true })}>
              重试
            </button>
          </div>
        ) : !isGitRepo ? (
          <div className="empty-state">
            <div className="empty-title">当前目录尚未初始化 Git 仓库</div>
            <div className="empty-sub">未在该项目根目录发现 .git 元数据，可切换至其他 Git 仓库查看</div>
          </div>
        ) : subTab === 'changes' ? (
          <ChangesView
            status={status}
            selected={selectedWorking}
            diff={workingDiff}
            diffLoading={workingDiffLoading}
            diffError={workingDiffError}
            diffMode={diffMode}
            ignoreWhitespace={ignoreWhitespace}
            busy={actionBusy}
            onSelectFile={handleSelectWorkingFile}
            onStage={handleStage}
            onUnstage={handleUnstage}
            onDiscard={handleDiscard}
            onCommit={handleCommit}
            onChangeDiffMode={setDiffMode}
            onToggleIgnoreWhitespace={handleToggleIgnoreWhitespace}
            onViewFileHistory={() => setSubTab('history')}
            onSwitchToHistory={() => setSubTab('history')}
          />
        ) : (
          <div className="empty-state">
            <div className="empty-title">提交历史多车道分支图接入中（8.2.3）</div>
            <div className="empty-sub">即将载入 8 色多车道分支图、提交详情与 Merge Chain 弹窗</div>
          </div>
        )}
      </div>
    </div>
  );
};
