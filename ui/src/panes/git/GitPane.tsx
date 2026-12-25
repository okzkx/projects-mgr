import React, { useCallback, useEffect, useRef, useState } from 'react';
import './git-workbench.css';
import { copyTextToClipboard, joinProjectAbsPath } from '../../components/ContextMenu';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { AiStartWorkflowReq, ChatContextChipInput } from '../../types/ai';
import type {
  GitAutoCommitJobDto,
  GitCacheLoadMode,
  GitCommitDetailDto,
  GitCommitFileDto,
  GitCommitSummaryDto,
  GitLoadBundleDto,
  GitMergeChainExecuteReq,
  GitParsedDiffDto,
  GitRepoOverviewDto,
  GitWorkingFileDto,
  GitWorkingStatusDto,
} from '../../types/git';
import {
  getCachedGitBundleSnapshot,
  getCachedStepsSnapshot,
  setCachedGitBundleSnapshot,
  setCachedStepsSnapshot,
} from '../../utils/topicSnapshotCache';
import { BranchStashMenu } from './BranchStashMenu';
import { ChangesView, type SelectedWorkingFile } from './ChangesView';
import {
  IconChanges,
  IconCommit,
  IconFetch,
  IconMerge,
  IconPull,
  IconPush,
  IconRefresh,
  IconSparkle,
} from './GitIcons';
import { HistoryView } from './HistoryView';
import { MergeChainDialog, type MergeChainCutoff } from './MergeChainDialog';

export interface GitFocusRequest {
  tab: 'changes' | 'history';
  oid?: string | null;
  branchFilter?: string | null;
  fileFilter?: string | null;
  workingFile?: string | null;
  nonce: number;
}

export interface GitPaneProps {
  projectPath: string;
  transport: ProjectsMgrTransport;
  isActive?: boolean;
  projectChangeNonce: number;
  focusRequest?: GitFocusRequest | null;
  onGitMutated: () => void;
  onRefreshAllProjects: () => void;
  onJumpToStep?: (stepId: number, segmentId?: string | null, taskId?: string | null) => void;
  onJumpToFile?: (relPath: string, openInSplit?: boolean) => void;
  aiCommitDraft?: { text: string; nonce: number } | null;
  onRunAiWorkflow?: (req: Omit<AiStartWorkflowReq, 'repoPath'>) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  canSendHostMessage?: boolean;
  onSendHostPrompt?: (title: string, prompt: string) => Promise<void>;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

const HISTORY_PAGE_SIZE = 80;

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
  isActive = true,
  projectChangeNonce,
  focusRequest,
  onGitMutated,
  onRefreshAllProjects,
  onJumpToStep,
  onJumpToFile,
  aiCommitDraft,
  onRunAiWorkflow,
  onAttachAiContext,
  canSendHostMessage = false,
  onSendHostPrompt,
  onToast,
}) => {
  const [subTab, setSubTab] = useState<'changes' | 'history'>('history');
  const [isGitRepo, setIsGitRepo] = useState<boolean | null>(null);
  const [overview, setOverview] = useState<GitRepoOverviewDto | null>(null);
  const [status, setStatus] = useState<GitWorkingStatusDto | null>(null);

  // 本地变更 Diff 状态
  const [selectedWorking, setSelectedWorking] = useState<SelectedWorkingFile | null>(null);
  const [workingDiff, setWorkingDiff] = useState<GitParsedDiffDto | null>(null);
  const [workingDiffLoading, setWorkingDiffLoading] = useState(false);
  const [workingDiffError, setWorkingDiffError] = useState<string | null>(null);

  // 提交历史状态
  const [commits, setCommits] = useState<GitCommitSummaryDto[]>([]);
  const [hasMoreCommits, setHasMoreCommits] = useState(false);
  const [loadingHistory, setLoadingHistory] = useState(false);
  const [refFilter, setRefFilter] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [fileFilter, setFileFilter] = useState('');
  const [selectedHash, setSelectedHash] = useState<string | null>(null);
  const [commitDetail, setCommitDetail] = useState<GitCommitDetailDto | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [selectedCommitFile, setSelectedCommitFile] = useState<GitCommitFileDto | null>(null);
  const [commitDiff, setCommitDiff] = useState<GitParsedDiffDto | null>(null);
  const [commitDiffLoading, setCommitDiffLoading] = useState(false);
  const [commitDiffError, setCommitDiffError] = useState<string | null>(null);

  // Diff 偏好
  const [diffMode, setDiffMode] = useState<'unified' | 'split'>('unified');
  const [ignoreWhitespace, setIgnoreWhitespace] = useState(false);

  // 全局加载与操作状态
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [actionBusy, setActionBusy] = useState(false);
  const [fetching, setFetching] = useState(false);
  const [fetchingAll, setFetchingAll] = useState(false);
  const [pulling, setPulling] = useState(false);
  const [pullingAll, setPullingAll] = useState(false);
  const [pushing, setPushing] = useState(false);
  const [pushingAll, setPushingAll] = useState(false);
  const [mergeChainDialog, setMergeChainDialog] = useState<{
    open: boolean;
    cutoff: MergeChainCutoff | null;
  }>({ open: false, cutoff: null });

  // 自动分步提交（1:1 复刻 agy-steps：三档执行 + 1.2s 状态轮询 + 实时横幅）
  const [autoCommitAvailable, setAutoCommitAvailable] = useState<boolean>(true);
  const [autoCommitJob, setAutoCommitJob] = useState<GitAutoCommitJobDto | null>(null);
  const [pushAfterAutoCommit, setPushAfterAutoCommit] = useState<boolean>(false);
  const [acTickNow, setAcTickNow] = useState<number>(() => Date.now());
  const [uncommittedTasks, setUncommittedTasks] = useState<Array<{ id: string; plan: string }>>([]);
  const prevAcStatusRef = useRef<string | null>(null);

  const pathRef = useRef(projectPath);
  const selectedWorkingRef = useRef(selectedWorking);
  const selectedHashRef = useRef(selectedHash);
  const selectedCommitFileRef = useRef(selectedCommitFile);
  const commitsRef = useRef(commits);
  const refFilterRef = useRef(refFilter);
  const searchQueryRef = useRef(searchQuery);
  const fileFilterRef = useRef(fileFilter);
  const ignoreWhitespaceRef = useRef(ignoreWhitespace);
  const workingDiffReqIdRef = useRef(0);
  const commitDetailReqIdRef = useRef(0);
  const commitDiffReqIdRef = useRef(0);
  const debounceTimerRef = useRef<number | null>(null);
  const initialMountNonceRef = useRef(projectChangeNonce);
  const isActiveRef = useRef(isActive);
  isActiveRef.current = isActive;
  const pendingDirtyRef = useRef(false);
  const bundleReqIdRef = useRef(0);

  pathRef.current = projectPath;
  selectedWorkingRef.current = selectedWorking;
  selectedHashRef.current = selectedHash;
  selectedCommitFileRef.current = selectedCommitFile;
  commitsRef.current = commits;
  refFilterRef.current = refFilter;
  searchQueryRef.current = searchQuery;
  fileFilterRef.current = fileFilter;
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

  const loadCommitFileDiff = useCallback(
    async (
      repoPath: string,
      hash: string,
      file: GitCommitFileDto,
      opts?: { ignoreWhitespace?: boolean },
    ) => {
      const reqId = ++commitDiffReqIdRef.current;
      setCommitDiffLoading(true);
      setCommitDiffError(null);
      try {
        const data = await transport.gitGetCommitFileDiff({
          repoPath,
          hash,
          filePath: file.path,
          origPath: file.origPath ?? null,
          ignoreWhitespace: opts?.ignoreWhitespace ?? ignoreWhitespaceRef.current,
        });
        if (reqId !== commitDiffReqIdRef.current || pathRef.current !== repoPath) return;
        setCommitDiff(data);
      } catch (err) {
        if (reqId !== commitDiffReqIdRef.current) return;
        setCommitDiff(null);
        setCommitDiffError(err instanceof Error ? err.message : String(err));
      } finally {
        if (reqId === commitDiffReqIdRef.current) {
          setCommitDiffLoading(false);
        }
      }
    },
    [transport],
  );

  const loadCommitDetail = useCallback(
    async (repoPath: string, hash: string, preferredFilePath?: string | null) => {
      const reqId = ++commitDetailReqIdRef.current;
      setSelectedHash(hash);
      setDetailLoading(true);
      setCommitDiff(null);
      setCommitDiffError(null);
      setSelectedCommitFile(null);
      try {
        const detail = await transport.gitGetCommitDetail({ repoPath, hash });
        if (reqId !== commitDetailReqIdRef.current || pathRef.current !== repoPath) return;
        setSelectedHash(detail.commit.hash);
        setCommitDetail(detail);
        const firstFile =
          (preferredFilePath && detail.files.find((f) => f.path === preferredFilePath)) ||
          detail.files[0] ||
          null;
        setSelectedCommitFile(firstFile);
        if (firstFile) {
          void loadCommitFileDiff(repoPath, detail.commit.hash, firstFile);
        }
      } catch (err) {
        if (reqId !== commitDetailReqIdRef.current) return;
        setCommitDetail(null);
        setCommitDiffError(err instanceof Error ? err.message : String(err));
      } finally {
        if (reqId === commitDetailReqIdRef.current) {
          setDetailLoading(false);
        }
      }
    },
    [loadCommitFileDiff, transport],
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

  const applyBundleSnapshot = useCallback(
    (
      repoPath: string,
      bundle: GitLoadBundleDto,
      opts?: { initial?: boolean; silent?: boolean; isDefaultView?: boolean },
    ) => {
      if (opts?.isDefaultView) {
        setCachedGitBundleSnapshot(repoPath, bundle);
      }
      setIsGitRepo(bundle.isGitRepo);
      setOverview(bundle.overview);
      setStatus(bundle.status);
      const nextCommits = bundle.history?.commits || [];
      commitsRef.current = nextCommits;
      setCommits(nextCommits);
      setHasMoreCommits(Boolean(bundle.history?.hasMore));

      if (!bundle.isGitRepo || !bundle.status) {
        setSelectedWorking(null);
        setWorkingDiff(null);
        setSelectedHash(null);
        setCommitDetail(null);
        setSelectedCommitFile(null);
        setCommitDiff(null);
        return;
      }

      reconcileWorkingSelection(repoPath, bundle.status, {
        silent: Boolean(opts?.silent),
        resetSelection: Boolean(opts?.initial),
      });

      if (opts?.initial) {
        setSubTab(bundle.status.counts.total > 0 ? 'changes' : 'history');
        if (nextCommits[0]) {
          void loadCommitDetail(repoPath, nextCommits[0].hash);
        } else {
          setSelectedHash(null);
          setCommitDetail(null);
        }
      } else if (!selectedHashRef.current && nextCommits[0]) {
        void loadCommitDetail(repoPath, nextCommits[0].hash);
      }
    },
    [loadCommitDetail, reconcileWorkingSelection],
  );

  const loadBundle = useCallback(
    async (
      repoPath: string,
      opts?: {
        initial?: boolean;
        silent?: boolean;
        ref?: string;
        search?: string;
        filePath?: string;
        cacheMode?: GitCacheLoadMode;
        forceRefresh?: boolean;
      },
    ) => {
      if (!repoPath) return;
      const reqId = ++bundleReqIdRef.current;
      if (opts?.initial) {
        setLoading(true);
        setLoadError(null);
      } else {
        setRefreshing(true);
      }
      try {
        const effectiveRef = opts?.ref !== undefined ? opts.ref : refFilterRef.current;
        const effectiveSearch = opts?.search !== undefined ? opts.search : searchQueryRef.current;
        const effectiveFile = opts?.filePath !== undefined ? opts.filePath : fileFilterRef.current;
        const isDefaultView = !effectiveRef && !effectiveSearch && !effectiveFile;

        const bundle = await transport.gitLoadBundle({
          repoPath,
          refName: effectiveRef || null,
          search: effectiveSearch || null,
          filePath: effectiveFile || null,
          historyLimit: Math.max(HISTORY_PAGE_SIZE, commitsRef.current.length),
          watchFilePath: selectedWorkingRef.current?.path ?? null,
          cacheMode: opts?.cacheMode,
          forceRefresh: opts?.forceRefresh,
        });
        if (pathRef.current !== repoPath || reqId !== bundleReqIdRef.current) return;

        applyBundleSnapshot(repoPath, bundle, {
          initial: opts?.initial,
          silent: opts?.silent,
          isDefaultView,
        });

        // SWR 静默校准：若 prefer_cache 返回的是旧缓存，立刻在后台拉取最新数据并保留当前选中项
        if (opts?.cacheMode === 'prefer_cache' && bundle.cacheStale) {
          setLoading(false);
          setRefreshing(true);
          try {
            const fresh = await transport.gitLoadBundle({
              repoPath,
              refName: effectiveRef || null,
              search: effectiveSearch || null,
              filePath: effectiveFile || null,
              historyLimit: Math.max(HISTORY_PAGE_SIZE, commitsRef.current.length),
              watchFilePath: selectedWorkingRef.current?.path ?? null,
              cacheMode: 'normal',
            });
            if (pathRef.current !== repoPath || reqId !== bundleReqIdRef.current) return;
            applyBundleSnapshot(repoPath, fresh, {
              initial: false,
              silent: true,
              isDefaultView,
            });
          } catch {
            // 静默校准失败保留当前已展示快照
          }
        }
      } catch (err) {
        if (pathRef.current !== repoPath || reqId !== bundleReqIdRef.current) return;
        const msg = err instanceof Error ? err.message : String(err);
        if (opts?.initial) setLoadError(msg);
        else if (!opts?.silent) onToast(msg, { tone: 'error' });
      } finally {
        if (reqId === bundleReqIdRef.current) {
          if (opts?.initial) setLoading(false);
          setRefreshing(false);
        }
      }
    },
    [applyBundleSnapshot, onToast, transport],
  );

  useEffect(() => {
    pendingDirtyRef.current = false;
    setRefFilter('');
    setSearchQuery('');
    setFileFilter('');
    setSelectedWorking(null);
    setWorkingDiff(null);
    setWorkingDiffError(null);
    setSelectedHash(null);
    setCommitDetail(null);
    setSelectedCommitFile(null);
    setCommitDiff(null);
    setCommitDiffError(null);
    setAutoCommitJob(null);
    setUncommittedTasks([]);
    prevAcStatusRef.current = null;
    commitsRef.current = [];

    const memSnap = getCachedGitBundleSnapshot(projectPath);
    if (memSnap) {
      applyBundleSnapshot(projectPath, memSnap, {
        initial: true,
        silent: true,
        isDefaultView: true,
      });
      setLoading(false);
      setLoadError(null);
      void loadBundle(projectPath, {
        initial: false,
        silent: true,
        ref: '',
        search: '',
        filePath: '',
        cacheMode: 'normal',
      });
    } else {
      void loadBundle(projectPath, {
        initial: true,
        ref: '',
        search: '',
        filePath: '',
        cacheMode: 'prefer_cache',
      });
    }
    void transport
      .gitAutoCommitStatus(projectPath)
      .then((res) => {
        if (pathRef.current !== projectPath) return;
        setAutoCommitAvailable(res.available);
        setAutoCommitJob(res.job);
        prevAcStatusRef.current = res.job?.status ?? null;
      })
      .catch(() => {});
  }, [applyBundleSnapshot, loadBundle, projectPath, transport]);

  // 运行中每 1.2 秒轮询一次纯 Rust AutoCommitRunner，结束时自动刷新 Git 与项目摘要
  useEffect(() => {
    if (!autoCommitJob || autoCommitJob.status !== 'running') return;
    let disposed = false;
    const pollId = window.setInterval(() => {
      setAcTickNow(Date.now());
      void transport
        .gitAutoCommitStatus(projectPath)
        .then((res) => {
          if (disposed || pathRef.current !== projectPath) return;
          setAutoCommitAvailable(res.available);
          setAutoCommitJob(res.job);
          const prevStatus = prevAcStatusRef.current;
          const nextStatus = res.job?.status ?? null;
          prevAcStatusRef.current = nextStatus;
          if (prevStatus === 'running' && nextStatus && nextStatus !== 'running') {
            void loadBundle(projectPath, { silent: true });
            onGitMutated();
            if (nextStatus === 'succeeded') {
              onToast(res.job?.phase || 'AI 自动分步提交已完成');
            } else if (nextStatus === 'failed') {
              onToast(`自动提交失败：${res.job?.error || '请检查 CLI 状态'}`, { tone: 'error' });
            } else if (nextStatus === 'cancelled') {
              onToast('已取消自动提交任务');
            }
          }
        })
        .catch(() => {});
    }, 1200);
    return () => {
      disposed = true;
      window.clearInterval(pollId);
    };
  }, [autoCommitJob, loadBundle, onGitMutated, onToast, projectPath, transport]);

  // 位于 step/N.M 分支时，优先复用前端/跨宿主共享的步骤快照提取未提交小步任务，不再重复全量扫描
  useEffect(() => {
    const segId = overview?.stepContext?.segmentId;
    if (!segId) {
      setUncommittedTasks([]);
      return;
    }
    const extractTasks = (ws: { found: boolean; steps: Array<{ segments: Array<{ id: string; tasks: Array<{ id: string; plan: string; commits: unknown[] }> }> }> }) => {
      if (!ws.found) return [];
      for (const st of ws.steps) {
        const seg = st.segments.find((s) => s.id === segId);
        if (seg) {
          return seg.tasks
            .filter((t) => t.commits.length === 0)
            .map((t) => ({ id: t.id, plan: t.plan }));
        }
      }
      return [];
    };

    const cachedWs = getCachedStepsSnapshot(projectPath);
    if (cachedWs) {
      setUncommittedTasks(extractTasks(cachedWs));
      return;
    }

    let cancelled = false;
    void transport
      .stepsLoadWorkspace({ repoPath: projectPath, cacheMode: 'prefer_cache' })
      .then((ws) => {
        if (cancelled) return;
        setCachedStepsSnapshot(projectPath, ws);
        setUncommittedTasks(extractTasks(ws));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [overview?.stepContext?.segmentId, projectPath, status?.counts.total, transport]);

  // 响应 Rust 文件监听器推送（隐藏态记脏防空转，切回可见时再静默校准）
  useEffect(() => {
    if (projectChangeNonce === initialMountNonceRef.current) return;
    if (!isActiveRef.current) {
      pendingDirtyRef.current = true;
      return;
    }
    if (debounceTimerRef.current !== null) {
      window.clearTimeout(debounceTimerRef.current);
    }
    debounceTimerRef.current = window.setTimeout(() => {
      debounceTimerRef.current = null;
      void loadBundle(pathRef.current, { silent: true, cacheMode: 'normal' });
    }, 300);
    return () => {
      if (debounceTimerRef.current !== null) {
        window.clearTimeout(debounceTimerRef.current);
      }
    };
  }, [loadBundle, projectChangeNonce]);

  useEffect(() => {
    if (isActive && pendingDirtyRef.current) {
      pendingDirtyRef.current = false;
      void loadBundle(pathRef.current, { silent: true, cacheMode: 'normal' });
    }
  }, [isActive, loadBundle]);

  const handleApplyHistoryFilters = useCallback(
    async (next: { ref?: string; search?: string; filePath?: string }) => {
      const nextRef = next.ref !== undefined ? next.ref : refFilterRef.current;
      const nextSearch = next.search !== undefined ? next.search : searchQueryRef.current;
      const nextFile = next.filePath !== undefined ? next.filePath : fileFilterRef.current;
      setRefFilter(nextRef);
      setSearchQuery(nextSearch);
      setFileFilter(nextFile);
      setLoadingHistory(true);
      try {
        const page = await transport.gitGetHistory({
          repoPath: projectPath,
          refName: nextRef || null,
          search: nextSearch || null,
          filePath: nextFile || null,
          skip: 0,
          limit: HISTORY_PAGE_SIZE,
        });
        if (pathRef.current !== projectPath) return;
        commitsRef.current = page.commits;
        setCommits(page.commits);
        setHasMoreCommits(page.hasMore);
        if (page.commits[0]) {
          void loadCommitDetail(projectPath, page.commits[0].hash, nextFile || null);
        } else {
          setSelectedHash(null);
          setCommitDetail(null);
          setSelectedCommitFile(null);
          setCommitDiff(null);
        }
      } catch (err) {
        onToast(`筛选提交历史失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      } finally {
        setLoadingHistory(false);
      }
    },
    [loadCommitDetail, onToast, projectPath, transport],
  );

  const handleLoadMoreHistory = useCallback(async () => {
    if (loadingHistory || !hasMoreCommits) return;
    setLoadingHistory(true);
    try {
      const page = await transport.gitGetHistory({
        repoPath: projectPath,
        refName: refFilterRef.current || null,
        search: searchQueryRef.current || null,
        filePath: fileFilterRef.current || null,
        skip: commitsRef.current.length,
        limit: HISTORY_PAGE_SIZE,
      });
      if (pathRef.current !== projectPath) return;
      const seen = new Set(commitsRef.current.map((c) => c.hash));
      const merged = [
        ...commitsRef.current,
        ...page.commits.filter((c) => !seen.has(c.hash)),
      ];
      commitsRef.current = merged;
      setCommits(merged);
      setHasMoreCommits(page.hasMore);
    } catch (err) {
      onToast(`加载更多提交失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setLoadingHistory(false);
    }
  }, [hasMoreCommits, loadingHistory, onToast, projectPath, transport]);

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

  const handleCheckoutBranch = useCallback(
    async (name: string, isRemote: boolean) => {
      setActionBusy(true);
      try {
        await transport.gitCheckoutBranch({ repoPath: projectPath, name, isRemote });
        onToast(`已切换到分支 ${name}`);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleCreateBranch = useCallback(
    async (name: string, checkout: boolean) => {
      setActionBusy(true);
      try {
        await transport.gitCreateBranch({ repoPath: projectPath, name, checkout });
        onToast(checkout ? `已新建并切换到分支 ${name}` : `已新建分支 ${name}`);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleDeleteBranch = useCallback(
    async (name: string) => {
      setActionBusy(true);
      try {
        await transport.gitDeleteBranch({ repoPath: projectPath, name });
        onToast(`已安全删除分支 ${name}`);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleStashAction = useCallback(
    async (
      action: 'push' | 'pop' | 'apply' | 'drop',
      opts?: { index?: number; refName?: string; message?: string; includeUntracked?: boolean },
    ) => {
      setActionBusy(true);
      try {
        await transport.gitStashAction({
          repoPath: projectPath,
          action,
          index: opts?.index ?? null,
          refName: opts?.refName ?? null,
          message: opts?.message ?? null,
          includeUntracked: opts?.includeUntracked ?? null,
        });
        const label =
          action === 'push'
            ? '已保存 Stash'
            : action === 'pop'
              ? '已弹出并应用 Stash'
              : action === 'apply'
                ? '已应用 Stash'
                : '已丢弃 Stash';
        onToast(label);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleFetchCurrent = useCallback(async () => {
    if (fetching) return;
    setFetching(true);
    try {
      const res = await transport.gitFetchRepo(projectPath);
      if (res.status === 'failed') {
        onToast(`Fetch 失败：${res.message}`, { tone: 'error' });
      } else {
        onToast(res.message);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      }
    } catch (err) {
      onToast(`Fetch 失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setFetching(false);
    }
  }, [fetching, loadBundle, onGitMutated, onToast, projectPath, transport]);

  const handleFetchAll = useCallback(async () => {
    if (fetchingAll) return;
    setFetchingAll(true);
    try {
      const res = await transport.gitFetchAllRepos();
      const summary = `全仓 Fetch 完成：同步 ${res.fetched} 个，跳过无远端 ${res.skipped} 个${
        res.failed > 0 ? `，失败 ${res.failed} 个` : ''
      }`;
      onToast(summary, { tone: res.failed > 0 ? 'error' : 'info' });
      await loadBundle(projectPath, { silent: true });
      onRefreshAllProjects();
    } catch (err) {
      onToast(`全仓 Fetch 失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setFetchingAll(false);
    }
  }, [fetchingAll, loadBundle, onRefreshAllProjects, onToast, projectPath, transport]);

  const handlePullCurrent = useCallback(async () => {
    if (pulling) return;
    setPulling(true);
    try {
      const msg = await transport.gitPullBranch(projectPath);
      onToast(msg);
      await loadBundle(projectPath, { silent: true });
      onGitMutated();
    } catch (err) {
      const errMsg = err instanceof Error ? err.message : String(err);
      onToast(errMsg.startsWith('拉取失败') ? errMsg : `拉取失败：${errMsg}`, { tone: 'error' });
      // 拉取若因合并冲突中断，立即刷新以便展示冲突文件与 MERGING 状态
      await loadBundle(projectPath, { silent: true });
      onGitMutated();
    } finally {
      setPulling(false);
    }
  }, [loadBundle, onGitMutated, onToast, projectPath, pulling, transport]);

  const handlePullAll = useCallback(async () => {
    if (pullingAll || pushingAll) return;
    setPullingAll(true);
    try {
      const res = await transport.gitPullAllRepos();
      const failedNames = res.items
        .filter((i) => i.status === 'failed')
        .map((i) => `${i.repoName}（${i.message}）`)
        .slice(0, 2)
        .join('；');
      const summary = `全仓 Pull 完成：更新 ${res.synced} 个，跳过/最新 ${res.skipped} 个${
        res.failed > 0 ? `，失败 ${res.failed} 个${failedNames ? `：${failedNames}` : ''}` : ''
      }`;
      onToast(summary, { tone: res.failed > 0 ? 'error' : 'info' });
      await loadBundle(projectPath, { silent: true });
      onRefreshAllProjects();
    } catch (err) {
      onToast(`全仓 Pull 失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setPullingAll(false);
    }
  }, [loadBundle, onRefreshAllProjects, onToast, projectPath, pullingAll, pushingAll, transport]);

  const handlePushAll = useCallback(async () => {
    if (pushingAll || pullingAll) return;
    setPushingAll(true);
    try {
      const res = await transport.gitPushAllRepos();
      const failedNames = res.items
        .filter((i) => i.status === 'failed')
        .map((i) => `${i.repoName}（${i.message}）`)
        .slice(0, 2)
        .join('；');
      const summary = `全仓 Push 完成：推送 ${res.synced} 个，跳过/无需推送 ${res.skipped} 个${
        res.failed > 0 ? `，失败 ${res.failed} 个${failedNames ? `：${failedNames}` : ''}` : ''
      }`;
      onToast(summary, { tone: res.failed > 0 ? 'error' : 'info' });
      await loadBundle(projectPath, { silent: true });
      onRefreshAllProjects();
    } catch (err) {
      onToast(`全仓 Push 失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setPushingAll(false);
    }
  }, [loadBundle, onRefreshAllProjects, onToast, projectPath, pullingAll, pushingAll, transport]);

  const handlePushCurrent = useCallback(async () => {
    if (pushing) return;
    setPushing(true);
    try {
      const msg = await transport.gitPushBranch(projectPath);
      onToast(msg);
      await loadBundle(projectPath, { silent: true });
      onGitMutated();
    } catch (err) {
      onToast(`推送失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setPushing(false);
    }
  }, [loadBundle, onGitMutated, onToast, projectPath, pushing, transport]);

  const handleExecuteMergeChain = useCallback(
    async (req: GitMergeChainExecuteReq) => {
      setActionBusy(true);
      try {
        const res = await transport.gitExecuteMergeChain(req);
        onToast(res.summary);
        await loadBundle(projectPath, { silent: true });
        onGitMutated();
      } finally {
        setActionBusy(false);
      }
    },
    [loadBundle, onGitMutated, onToast, projectPath, transport],
  );

  const handleStartAutoCommit = useCallback(
    async (opts: { split: boolean; push: boolean }) => {
      const branch = overview?.branch || 'HEAD';
      const cmd = `/auto-commit${opts.split ? ' split' : ''}${opts.push ? ' push' : ''}`;
      const prompt = `${cmd} 请对仓库 \`${projectPath}\`（分支 \`${branch}\`）的本地变更按功能分步中文提交${opts.push ? '并推送到远端' : '（仅本地不推送）'}。`;

      // 档位 1：AGY 侧栏具备对话发送能力时直接注入当前会话
      if (canSendHostMessage && onSendHostPrompt) {
        try {
          await onSendHostPrompt(`自动分步提交 (${branch})`, prompt);
          onToast(`已向当前对话发送 ${cmd}`);
          return;
        } catch {
          // 失败时无缝回退至档位 2 本地纯 Rust 执行器
        }
      }

      // 档位 2：桌面端与 AGY 全局视图走纯 Rust AutoCommitRunner 后台执行
      try {
        const job = await transport.gitAutoCommitStart({
          repoPath: projectPath,
          branch,
          split: opts.split,
          push: opts.push,
        });
        setAutoCommitJob(job);
        prevAcStatusRef.current = job.status;
        setAcTickNow(Date.now());
        onToast(opts.push ? '已启动 AI 自动分步提交（完成后推送）' : '已启动 AI 自动分步提交');
      } catch (err) {
        // 档位 3：未检测到本地 CLI 时复制指令到剪贴板兜底
        const msg = err instanceof Error ? err.message : String(err);
        if (navigator.clipboard) {
          void navigator.clipboard.writeText(prompt).catch(() => {});
          onToast(`${msg}；已将 ${cmd} 指令复制到剪贴板`, { tone: 'error' });
        } else {
          onToast(msg, { tone: 'error' });
        }
      }
    },
    [canSendHostMessage, onSendHostPrompt, onToast, overview?.branch, projectPath, transport],
  );

  const handleCancelAutoCommit = useCallback(async () => {
    try {
      const res = await transport.gitAutoCommitCancel(projectPath);
      setAutoCommitJob(res.job);
      prevAcStatusRef.current = res.job?.status ?? null;
      if (res.cancelled) {
        onToast('正在中止自动提交任务...');
      }
    } catch (err) {
      onToast(`取消失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    }
  }, [onToast, projectPath, transport]);

  const handleDismissAutoCommit = useCallback(async () => {
    try {
      await transport.gitAutoCommitDismiss(projectPath);
      setAutoCommitJob(null);
      prevAcStatusRef.current = null;
    } catch {
      setAutoCommitJob(null);
    }
  }, [projectPath, transport]);

  const handleToggleIgnoreWhitespace = useCallback(() => {
    setIgnoreWhitespace((prev) => {
      const next = !prev;
      if (selectedWorkingRef.current) {
        void loadWorkingDiff(projectPath, selectedWorkingRef.current, { ignoreWhitespace: next });
      }
      if (selectedHashRef.current && selectedCommitFileRef.current) {
        void loadCommitFileDiff(
          projectPath,
          selectedHashRef.current,
          selectedCommitFileRef.current,
          { ignoreWhitespace: next },
        );
      }
      return next;
    });
  }, [loadCommitFileDiff, loadWorkingDiff, projectPath]);

  const lastHandledFocusRef = useRef<number>(0);

  // 响应外部跨专题跳转请求（Steps -> Git / Files -> Git / Palette -> Git）
  useEffect(() => {
    if (!focusRequest || focusRequest.nonce === lastHandledFocusRef.current) return;
    lastHandledFocusRef.current = focusRequest.nonce;

    if (focusRequest.tab === 'changes') {
      setSubTab('changes');
      if (focusRequest.workingFile && status) {
        const picked = pickFirstWorkingFile(status, focusRequest.workingFile);
        if (picked) {
          handleSelectWorkingFile(picked);
        }
      }
      return;
    }

    setSubTab('history');
    if (focusRequest.branchFilter !== undefined || focusRequest.fileFilter !== undefined) {
      void handleApplyHistoryFilters({
        ref: focusRequest.branchFilter ?? '',
        search: '',
        filePath: focusRequest.fileFilter ?? '',
      });
    }
    if (focusRequest.oid) {
      void loadCommitDetail(projectPath, focusRequest.oid);
    }
  });

  const totalDirty = status?.counts.total || 0;
  const canPull = Boolean(overview && !overview.isDetached && overview.remotes.length > 0);
  const canPush = Boolean(
    overview && overview.hasCommits && !overview.isDetached && overview.remotes.length > 0,
  );
  const canMergeChain = Boolean(
    overview &&
      overview.hasCommits &&
      !overview.isDetached &&
      overview.localBranches.length > 1,
  );

  return (
    <div className="pane-git">
      <div className="git-wb-bar">
        <div className="git-wb-bar-left">
          {overview && (
            <BranchStashMenu
              overview={overview}
              busy={actionBusy}
              onCheckoutBranch={handleCheckoutBranch}
              onCreateBranch={handleCreateBranch}
              onDeleteBranch={handleDeleteBranch}
              onStashAction={handleStashAction}
            />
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
          {isGitRepo && overview && (
            <>
              <button
                type="button"
                className="tool-btn"
                disabled={fetching || loading || overview.remotes.length === 0}
                onClick={() => void handleFetchCurrent()}
                title={
                  overview.remotes.length === 0
                    ? '当前仓库未配置远端'
                    : '安全同步当前仓库远端分支 (git fetch --all --prune)'
                }
              >
                <IconFetch size={12} />
                <span className="btn-label">{fetching ? 'Fetch中...' : 'Fetch'}</span>
              </button>

              <button
                type="button"
                className={`tool-btn wb-pull-btn ${overview.behind > 0 ? 'has-pending' : ''}`}
                disabled={!canPull || pulling || pushing || fetching || pullingAll || pushingAll || actionBusy}
                onClick={() => void handlePullCurrent()}
                title={
                  canPull
                    ? overview.upstream
                      ? `拉取远端 ${overview.upstream} 的更新到当前分支 (git pull)`
                      : `拉取远端同名分支更新到当前分支 (git pull ${overview.remotes.includes('origin') ? 'origin' : overview.remotes[0]} ${overview.branch})`
                    : '需处于本地分支且配置远端后才能拉取'
                }
              >
                <IconPull size={12} />
                <span className="btn-label">{pulling ? '拉取中...' : 'Pull'}</span>
                {overview.behind > 0 && (
                  <span className="pull-count-pill mono">↓{overview.behind}</span>
                )}
              </button>

              <button
                type="button"
                className={`tool-btn wb-push-btn ${overview.ahead > 0 ? 'has-pending' : ''}`}
                disabled={!canPush || pushing || pulling || fetching || pullingAll || pushingAll || actionBusy}
                onClick={() => void handlePushCurrent()}
                title={
                  canPush
                    ? overview.pushTarget?.hasUpstream
                      ? `安全推送到 ${overview.pushTarget.remote}/${overview.pushTarget.remoteBranch}`
                      : `安全推送并建立上游 ${overview.pushTarget?.remote}/${overview.pushTarget?.remoteBranch}`
                    : '需处于本地分支且配置远端后才能推送'
                }
              >
                <IconPush size={12} />
                <span className="btn-label">{pushing ? '推送中...' : 'Push'}</span>
                {overview.ahead > 0 && (
                  <span className="push-count-pill mono">↑{overview.ahead}</span>
                )}
              </button>

              <span className="git-wb-sep" aria-hidden="true" />

              <button
                type="button"
                className="tool-btn"
                disabled={fetchingAll || loading}
                onClick={() => void handleFetchAll()}
                title="并发 Fetch 左侧所有监控项目（无远端仓库安静跳过）"
              >
                <IconFetch size={12} />
                <span className="btn-label">{fetchingAll ? '全仓同步中...' : '全仓 Fetch'}</span>
              </button>

              <button
                type="button"
                className="tool-btn"
                disabled={pullingAll || pushingAll || loading || actionBusy}
                onClick={() => void handlePullAll()}
                title="并发 Pull 左侧所有有远端的监控项目（已是最新或无远端自动跳过）"
              >
                <IconPull size={12} />
                <span className="btn-label">{pullingAll ? '全仓拉取中...' : '全仓 Pull'}</span>
              </button>

              <button
                type="button"
                className="tool-btn"
                disabled={pushingAll || pullingAll || loading || actionBusy}
                onClick={() => void handlePushAll()}
                title="并发安全 Push 左侧所有有待推提交或未发布分支的监控项目（绝不 --force）"
              >
                <IconPush size={12} />
                <span className="btn-label">{pushingAll ? '全仓推送中...' : '全仓 Push'}</span>
              </button>

              <span className="git-wb-sep" aria-hidden="true" />

              <button
                type="button"
                className={`tool-btn auto-commit-tool-btn ${
                  autoCommitJob?.status === 'running' ? 'is-running' : ''
                }`}
                disabled={
                  actionBusy ||
                  autoCommitJob?.status === 'running' ||
                  totalDirty === 0
                }
                onClick={() =>
                  void handleStartAutoCommit({ split: true, push: pushAfterAutoCommit })
                }
                title={
                  totalDirty === 0
                    ? '当前工作区干净，无需自动提交'
                    : pushAfterAutoCommit
                      ? '按功能拆分暂存并中文分步提交后推送'
                      : '按功能拆分暂存并中文分步提交（仅本地不推送）'
                }
              >
                <IconSparkle size={12} />
                <span className="btn-label">
                  {autoCommitJob?.status === 'running' ? '自动提交中...' : '自动提交'}
                </span>
                {totalDirty > 0 && autoCommitJob?.status !== 'running' && (
                  <span className="auto-commit-count mono">{totalDirty}</span>
                )}
              </button>

              <button
                type="button"
                className="tool-btn merge-tool-btn"
                disabled={!canMergeChain || actionBusy}
                onClick={() => setMergeChainDialog({ open: true, cutoff: null })}
                title={
                  canMergeChain
                    ? '打开 Merge Chain 弹窗将当前分支灯笼合并到基分支'
                    : '至少需要两个本地分支且非游离 HEAD 才可使用 Merge Chain'
                }
              >
                <IconMerge size={12} />
                <span className="btn-label">合并分支</span>
              </button>
            </>
          )}

          <button
            type="button"
            className={`icon-btn refresh-btn ${refreshing ? 'is-spinning' : ''}`}
            disabled={refreshing || loading}
            onClick={() =>
              void loadBundle(projectPath, {
                forceRefresh: true,
                cacheMode: 'force_refresh',
              })
            }
            title="穿透缓存刷新 Git 状态与历史并回写跨宿主共享缓存"
          >
            <IconRefresh size={13} />
          </button>
        </div>
      </div>

      {autoCommitJob && (
        <div className={`wb-auto-commit-banner is-${autoCommitJob.status}`}>
          {autoCommitJob.status === 'running' && <span className="ac-spinner" />}
          <span className="wb-ac-title">
            {autoCommitJob.status === 'running'
              ? 'AI 自动分步提交'
              : autoCommitJob.status === 'succeeded'
                ? '自动提交已完成'
                : autoCommitJob.status === 'cancelled'
                  ? '自动提交已取消'
                  : '自动提交失败'}
          </span>
          <span
            className="wb-ac-phase"
            title={autoCommitJob.error || autoCommitJob.summary || autoCommitJob.phase}
          >
            {autoCommitJob.status === 'failed'
              ? autoCommitJob.error || autoCommitJob.phase
              : autoCommitJob.status === 'succeeded' && autoCommitJob.summary
                ? `${autoCommitJob.phase} · ${autoCommitJob.summary.replace(/\s+/g, ' ')}`
                : autoCommitJob.phase}
          </span>
          {autoCommitJob.status === 'running' ? (
            <>
              <span className="ac-elapsed mono">
                {Math.max(0, Math.floor((acTickNow - autoCommitJob.startedAt) / 1000))}s
              </span>
              <button
                type="button"
                className="btn ac-cancel-btn"
                onClick={() => void handleCancelAutoCommit()}
              >
                取消
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn ac-cancel-btn"
              onClick={() => void handleDismissAutoCommit()}
            >
              关闭
            </button>
          )}
        </div>
      )}

      <div className="workbench-body">
        {loading ? (
          <div className="empty-state">正在读取 Git 仓库状态...</div>
        ) : loadError ? (
          <div className="empty-state is-error">
            <div className="empty-title">读取 Git 状态失败</div>
            <div className="empty-sub">{loadError}</div>
            <button
              type="button"
              className="btn"
              onClick={() => void loadBundle(projectPath, { initial: true })}
            >
              重试
            </button>
          </div>
        ) : !isGitRepo ? (
          <div className="empty-state">
            <div className="empty-title">当前目录尚未初始化 Git 仓库</div>
            <div className="empty-sub">
              未在该项目根目录发现 .git 元数据，可切换至其他 Git 仓库查看
            </div>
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
            onViewFileHistory={(fp) => {
              setSubTab('history');
              void handleApplyHistoryFilters({ filePath: fp });
            }}
            onSwitchToHistory={() => setSubTab('history')}
            stepContext={overview?.stepContext ?? null}
            uncommittedTasks={uncommittedTasks}
            onJumpToStep={onJumpToStep}
            onJumpToFile={onJumpToFile}
            onRevealFileInExplorer={(relPath) => {
              void transport.filesRevealInExplorer({ repoPath: projectPath, relPath }).catch((err) => {
                onToast(`无法定位文件：${err instanceof Error ? err.message : String(err)}`, {
                  tone: 'error',
                });
              });
            }}
            onOpenTerminalForFile={(relPath) => {
              void transport.filesOpenInTerminal({ repoPath: projectPath, relPath }).catch((err) => {
                onToast(`无法打开系统终端：${err instanceof Error ? err.message : String(err)}`, {
                  tone: 'error',
                });
              });
            }}
            onCopyRelPath={(relPath) => {
              void copyTextToClipboard(relPath).then((ok) => {
                if (ok) onToast(`已复制相对路径：${relPath}`);
              });
            }}
            onCopyAbsPath={(relPath) => {
              const absPath = joinProjectAbsPath(projectPath, relPath);
              void copyTextToClipboard(absPath).then((ok) => {
                if (ok) onToast(`已复制绝对路径：${absPath}`);
              });
            }}
            aiCommitDraft={aiCommitDraft}
            onRunAiWorkflow={onRunAiWorkflow}
            onAttachAiContext={onAttachAiContext}
            autoCommitJob={autoCommitJob}
            autoCommitAvailable={autoCommitAvailable}
            pushAfterAutoCommit={pushAfterAutoCommit}
            onTogglePushAfterAutoCommit={setPushAfterAutoCommit}
            onStartAutoCommit={(opts) => void handleStartAutoCommit(opts)}
          />
        ) : (
          <HistoryView
            overview={overview}
            commits={commits}
            hasMore={hasMoreCommits}
            loadingHistory={loadingHistory}
            refFilter={refFilter}
            searchQuery={searchQuery}
            fileFilter={fileFilter}
            selectedHash={selectedHash}
            commitDetail={commitDetail}
            detailLoading={detailLoading}
            selectedFile={selectedCommitFile}
            diff={commitDiff}
            diffLoading={commitDiffLoading}
            diffError={commitDiffError}
            diffMode={diffMode}
            ignoreWhitespace={ignoreWhitespace}
            onApplyFilters={(next) => void handleApplyHistoryFilters(next)}
            onLoadMore={() => void handleLoadMoreHistory()}
            onSelectCommit={(hash) => void loadCommitDetail(projectPath, hash)}
            onSelectCommitFile={(file) => {
              setSelectedCommitFile(file);
              if (commitDetail) {
                void loadCommitFileDiff(projectPath, commitDetail.commit.hash, file);
              }
            }}
            onChangeDiffMode={setDiffMode}
            onToggleIgnoreWhitespace={handleToggleIgnoreWhitespace}
            onOpenMergeChain={(cutoff) =>
              setMergeChainDialog({ open: true, cutoff: cutoff ?? null })
            }
            onJumpToStep={onJumpToStep}
            onJumpToFile={onJumpToFile}
            onRevealFileInExplorer={(relPath) => {
              void transport.filesRevealInExplorer({ repoPath: projectPath, relPath }).catch((err) => {
                onToast(`无法定位文件：${err instanceof Error ? err.message : String(err)}`, {
                  tone: 'error',
                });
              });
            }}
            onOpenTerminalForFile={(relPath) => {
              void transport.filesOpenInTerminal({ repoPath: projectPath, relPath }).catch((err) => {
                onToast(`无法打开系统终端：${err instanceof Error ? err.message : String(err)}`, {
                  tone: 'error',
                });
              });
            }}
            onCopyRelPath={(relPath) => {
              void copyTextToClipboard(relPath).then((ok) => {
                if (ok) onToast(`已复制相对路径：${relPath}`);
              });
            }}
            onCopyAbsPath={(relPath) => {
              const absPath = joinProjectAbsPath(projectPath, relPath);
              void copyTextToClipboard(absPath).then((ok) => {
                if (ok) onToast(`已复制绝对路径：${absPath}`);
              });
            }}
            onCopyText={(text, label) => {
              void copyTextToClipboard(text).then((ok) => {
                if (ok) onToast(`已复制${label}：${text}`);
              });
            }}
            onAttachAiContext={onAttachAiContext}
          />
        )}
      </div>

      <MergeChainDialog
        open={mergeChainDialog.open}
        repoPath={projectPath}
        overview={overview}
        initialCutoff={mergeChainDialog.cutoff}
        onClose={() => setMergeChainDialog({ open: false, cutoff: null })}
        onPreview={(params) =>
          transport.gitPreviewMergeChain({
            repoPath: projectPath,
            source: params.source ?? null,
            target: params.target ?? null,
            cutoffCommit: params.cutoffCommit ?? null,
          })
        }
        onExecute={handleExecuteMergeChain}
      />
    </div>
  );
};
