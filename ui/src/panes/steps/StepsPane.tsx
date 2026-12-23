import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import './steps-workbench.css';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { AiStartWorkflowReq, ChatContextChipInput } from '../../types/ai';
import type { CacheLoadMode, StepsWorkspaceDto } from '../../types/steps';
import { pathCompareKey } from '../../types/workspace';
import {
  getCachedStepsSnapshot,
  setCachedStepsSnapshot,
} from '../../utils/topicSnapshotCache';
import { DocReader } from './DocReader';
import { DocsHubView } from './DocsHubView';
import { ExtensionsView } from './ExtensionsView';
import { FixesView } from './FixesView';
import { RoadmapView } from './RoadmapView';
import { SearchModal, type SearchHit } from './SearchModal';
import { SinglePathEmptyState } from './SinglePathEmptyState';
import { StepDetailView } from './StepDetailView';
import {
  IconBranch,
  IconExtensions,
  IconFixes,
  IconNotes,
  IconRefresh,
  IconRoadmap,
  IconSearch,
} from './StepsIcons';

export interface StepsFocusRequest {
  subTab?: StepsSubTab;
  stepId?: number | null;
  segmentId?: string | null;
  docPath?: string | null;
  nonce: number;
}

export interface StepsPaneProps {
  projectPath: string;
  transport: ProjectsMgrTransport;
  isActive?: boolean;
  projectChangeNonce: number;
  focusRequest?: StepsFocusRequest | null;
  onJumpToGitCommit?: (oid: string) => void;
  onJumpToGitBranch?: (branchName: string) => void;
  onJumpToFile?: (relPath: string, line?: number | null, openInSplit?: boolean) => void;
  onRunAiWorkflow?: (req: Omit<AiStartWorkflowReq, 'repoPath'>) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

type StepsSubTab = 'roadmap' | 'fixes' | 'extensions' | 'notes';

function pickInitialStepId(ws: StepsWorkspaceDto): number | null {
  if (ws.currentStep !== null && ws.steps.some((s) => s.id === ws.currentStep)) {
    return ws.currentStep;
  }
  const active = ws.steps.find((s) => s.status === 'in_progress');
  if (active) return active.id;
  const planned = ws.steps.find((s) => s.status === 'planned');
  if (planned) return planned.id;
  return ws.steps[0]?.id ?? null;
}

export const StepsPane: React.FC<StepsPaneProps> = ({
  projectPath,
  transport,
  isActive = true,
  projectChangeNonce,
  focusRequest,
  onJumpToGitCommit,
  onJumpToGitBranch,
  onJumpToFile,
  onRunAiWorkflow,
  onAttachAiContext,
  onToast,
}) => {
  const [workspace, setWorkspace] = useState<StepsWorkspaceDto | null>(() =>
    getCachedStepsSnapshot(projectPath) ?? null,
  );
  const [loading, setLoading] = useState(() => !getCachedStepsSnapshot(projectPath));
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // 持久化的面板交互状态（同项目防抖刷新时全部保留）
  const [activeSubTab, setActiveSubTab] = useState<StepsSubTab>('roadmap');
  const [selectedStepId, setSelectedStepId] = useState<number | null>(null);
  const [expandedSegId, setExpandedSegId] = useState<string | null>(null);
  const [completedFoldExpanded, setCompletedFoldExpanded] = useState(false);
  const [openDocPath, setOpenDocPath] = useState<string | null>(null);
  const [docRefreshNonce, setDocRefreshNonce] = useState(0);
  const [focusExtId, setFocusExtId] = useState<number | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);

  const lastProjectKeyRef = useRef<string>('');
  const signatureRef = useRef<string>('');
  const refreshTimerRef = useRef<number | null>(null);
  const loadSeqRef = useRef<number>(0);
  const isActiveRef = useRef<boolean>(isActive);
  isActiveRef.current = isActive;
  const pendingDirtyRef = useRef<boolean>(false);

  const applyWorkspaceData = useCallback((data: StepsWorkspaceDto, targetPath: string) => {
    setWorkspace(data);
    signatureRef.current = data.signature;
    setCachedStepsSnapshot(targetPath, data);

    const key = pathCompareKey(targetPath);
    const switchedProject = key !== lastProjectKeyRef.current;
    if (switchedProject) {
      lastProjectKeyRef.current = key;
      setActiveSubTab('roadmap');
      setCompletedFoldExpanded(false);
      setOpenDocPath(null);
      if (data.found) {
        const initStep = pickInitialStepId(data);
        setSelectedStepId(initStep);
        const focusSeg =
          data.stats.nextFocus && data.stats.nextFocus.stepId === initStep
            ? data.stats.nextFocus.segmentId
            : null;
        setExpandedSegId(focusSeg);
      } else {
        setSelectedStepId(null);
        setExpandedSegId(null);
      }
    } else if (data.found) {
      // 同项目静默刷新：仅当原选中的步骤被删除时回退，绝不丢失当前展开状态
      setSelectedStepId((prev) =>
        prev !== null && data.steps.some((s) => s.id === prev)
          ? prev
          : pickInitialStepId(data),
      );
      setDocRefreshNonce((n) => n + 1);
    }
  }, []);

  const loadFull = useCallback(
    async (
      silent: boolean,
      opts?: { forceRefresh?: boolean; cacheMode?: CacheLoadMode },
    ) => {
      const seq = ++loadSeqRef.current;
      const targetPath = projectPath;
      if (!silent) {
        setLoading(true);
        setError(null);
      } else {
        setRefreshing(true);
      }
      try {
        const data = await transport.stepsLoadWorkspace({
          repoPath: targetPath,
          forceRefresh: opts?.forceRefresh,
          cacheMode: opts?.cacheMode,
        });
        if (seq !== loadSeqRef.current) return;
        applyWorkspaceData(data, targetPath);

        // SWR 静默校准：若 prefer_cache 秒出了过期共享磁盘缓存，立即在后台静默拉取最新指纹数据
        if (opts?.cacheMode === 'prefer_cache' && data.cacheStale) {
          setLoading(false);
          setRefreshing(true);
          try {
            const fresh = await transport.stepsLoadWorkspace({
              repoPath: targetPath,
              cacheMode: 'normal',
            });
            if (seq !== loadSeqRef.current) return;
            applyWorkspaceData(fresh, targetPath);
          } catch {
            // 后台静默校准失败时保留已展示缓存，不打断用户浏览
          }
        }
      } catch (err) {
        if (seq !== loadSeqRef.current) return;
        const msg = err instanceof Error ? err.message : String(err);
        if (!silent) {
          setError(msg);
        } else {
          onToast(`刷新开发步骤失败：${msg}`, { tone: 'error' });
        }
      } finally {
        if (seq === loadSeqRef.current) {
          setLoading(false);
          setRefreshing(false);
        }
      }
    },
    [applyWorkspaceData, onToast, projectPath, transport],
  );

  // 项目切换时 SWR 秒显：先查前端 LRU 内存快照（0ms 秒开），否则走 prefer_cache 秒出共享磁盘缓存并按需静默校准
  useEffect(() => {
    pendingDirtyRef.current = false;
    const memSnap = getCachedStepsSnapshot(projectPath);
    if (memSnap) {
      applyWorkspaceData(memSnap, projectPath);
      setLoading(false);
      setError(null);
      void loadFull(true, { cacheMode: 'normal' });
    } else {
      void loadFull(false, { cacheMode: 'prefer_cache' });
    }
    return () => {
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
    };
  }, [applyWorkspaceData, loadFull, projectPath]);

  const checkSignatureAndRefresh = useCallback(() => {
    void transport
      .stepsGetSignature(projectPath)
      .then((sig) => {
        const prevFound = Boolean(workspace?.found);
        if (sig.found !== prevFound || sig.signature !== signatureRef.current) {
          void loadFull(true, { cacheMode: 'normal' });
        }
      })
      .catch(() => {});
  }, [loadFull, projectPath, transport, workspace?.found]);

  // 文件监听触发防抖静默刷新（隐藏态仅记脏标记防空转，切回前台时再静默校准）
  useEffect(() => {
    if (projectChangeNonce === 0) return;
    if (!isActiveRef.current) {
      pendingDirtyRef.current = true;
      return;
    }
    if (refreshTimerRef.current !== null) {
      window.clearTimeout(refreshTimerRef.current);
    }
    refreshTimerRef.current = window.setTimeout(() => {
      refreshTimerRef.current = null;
      checkSignatureAndRefresh();
    }, 300);
  }, [checkSignatureAndRefresh, projectChangeNonce]);

  // 从隐藏态切回可见时，若有积压变更则静默校验一次指纹
  useEffect(() => {
    if (isActive && pendingDirtyRef.current) {
      pendingDirtyRef.current = false;
      checkSignatureAndRefresh();
    }
  }, [checkSignatureAndRefresh, isActive]);

  const selectedStep = useMemo(() => {
    if (!workspace || !workspace.found) return null;
    return (
      workspace.steps.find((s) => s.id === selectedStepId) ??
      workspace.steps[0] ??
      null
    );
  }, [selectedStepId, workspace]);

  const handleSelectStep = useCallback((stepId: number, segmentId?: string | null) => {
    setActiveSubTab('roadmap');
    setSelectedStepId(stepId);
    setOpenDocPath(null);
    if (segmentId !== undefined) {
      setExpandedSegId(segmentId);
    }
  }, []);

  const handleToggleSegment = useCallback((segId: string) => {
    setExpandedSegId((prev) => (prev === segId ? null : segId));
  }, []);

  const handleOpenDoc = useCallback((relPath: string) => {
    setOpenDocPath(relPath);
  }, []);

  const handleJumpToCodeLocation = useCallback(
    (rawRef: string, openInSplit: boolean) => {
      void transport
        .filesResolveCodeLocation({
          repoPath: projectPath,
          rawRef,
          baseRelPath: workspace?.fixesRelPath ?? null,
        })
        .then((loc) => {
          if (loc) {
            onJumpToFile?.(loc.relPath, loc.line, openInSplit);
          } else {
            onToast(`未在项目中定位到文件：${rawRef}`, { tone: 'error' });
          }
        })
        .catch((err) => {
          onToast(`定位代码位置失败：${err instanceof Error ? err.message : String(err)}`, {
            tone: 'error',
          });
        });
    },
    [onJumpToFile, onToast, projectPath, transport, workspace?.fixesRelPath],
  );

  // 响应外部跨专题跳转请求（Git -> Steps / Files -> Steps / Palette -> Steps）
  useEffect(() => {
    if (!focusRequest) return;
    if (focusRequest.subTab) {
      setActiveSubTab(focusRequest.subTab);
    }
    if (focusRequest.stepId !== undefined && focusRequest.stepId !== null) {
      setActiveSubTab('roadmap');
      setSelectedStepId(focusRequest.stepId);
      setOpenDocPath(null);
      if (focusRequest.segmentId !== undefined) {
        setExpandedSegId(focusRequest.segmentId);
      }
      // 如果目标在已收官步骤里，自动展开折叠条方便一眼看到
      if (workspace?.steps.some((s) => s.id === focusRequest.stepId && s.status === 'completed')) {
        setCompletedFoldExpanded(true);
      }
    }
    if (focusRequest.docPath) {
      setOpenDocPath(focusRequest.docPath);
    }
  }, [focusRequest, workspace?.steps]);

  const handleSearchHit = useCallback(
    (hit: SearchHit) => {
      if (hit.kind === 'step' && hit.stepId !== undefined) {
        handleSelectStep(hit.stepId, null);
      } else if ((hit.kind === 'segment' || hit.kind === 'task') && hit.stepId !== undefined) {
        handleSelectStep(hit.stepId, hit.segmentId ?? null);
      } else if (hit.kind === 'fix') {
        setActiveSubTab('fixes');
        setOpenDocPath(null);
      } else if (hit.kind === 'extension') {
        setActiveSubTab('extensions');
        setOpenDocPath(null);
        setFocusExtId(hit.extId ?? null);
      } else if (hit.kind === 'note' && hit.docPath) {
        setActiveSubTab('notes');
        setOpenDocPath(hit.docPath);
      }
    },
    [handleSelectStep],
  );

  if (loading && !workspace) {
    return (
      <div className="pane-steps">
        <div className="steps-muted-box">正在加载项目开发步骤与只读 Git 提交记录...</div>
      </div>
    );
  }

  if (error) {
    return (
      <div className="pane-steps">
        <div className="steps-error-box">加载开发步骤失败：{error}</div>
      </div>
    );
  }

  if (!workspace || !workspace.found) {
    return (
      <div className="pane-steps">
        <SinglePathEmptyState
          rootPath={projectPath}
          onRunStepInit={
            onRunAiWorkflow
              ? () => onRunAiWorkflow({ kind: 'step_init', normalizeExisting: false })
              : undefined
          }
        />
      </div>
    );
  }

  const openFixesCount = workspace.stats.openFixes + workspace.stats.partialFixes;

  return (
    <div className="pane-steps">
      {/* 顶部专题子导航条 */}
      <div className="pane-steps-bar">
        <div className="steps-subtabs" role="tablist" aria-label="开发步骤子视图">
          <button
            type="button"
            role="tab"
            aria-selected={activeSubTab === 'roadmap'}
            className={`steps-tab-btn ${activeSubTab === 'roadmap' ? 'is-active' : ''}`}
            onClick={() => setActiveSubTab('roadmap')}
          >
            <IconRoadmap size={13} />
            <span>路线图</span>
            <span className="steps-tab-count">{workspace.stats.totalSteps}</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeSubTab === 'fixes'}
            className={`steps-tab-btn ${activeSubTab === 'fixes' ? 'is-active' : ''}`}
            onClick={() => {
              setActiveSubTab('fixes');
              setOpenDocPath(null);
            }}
          >
            <IconFixes size={13} />
            <span>待修复</span>
            <span className={`steps-tab-count ${openFixesCount > 0 ? 'is-warn' : ''}`}>
              {openFixesCount > 0 ? openFixesCount : workspace.fixes.length}
            </span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeSubTab === 'extensions'}
            className={`steps-tab-btn ${activeSubTab === 'extensions' ? 'is-active' : ''}`}
            onClick={() => {
              setActiveSubTab('extensions');
              setOpenDocPath(null);
            }}
          >
            <IconExtensions size={13} />
            <span>外置拓展</span>
            <span className="steps-tab-count">{workspace.stats.totalExtensions}</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeSubTab === 'notes'}
            className={`steps-tab-btn ${activeSubTab === 'notes' ? 'is-active' : ''}`}
            onClick={() => {
              setActiveSubTab('notes');
              setOpenDocPath(null);
            }}
          >
            <IconNotes size={13} />
            <span>项目笔记</span>
            <span className="steps-tab-count">{workspace.stats.totalNotes}</span>
          </button>
        </div>

        <div className="steps-bar-right">
          {workspace.gitContext.isGitRepo && workspace.gitContext.currentBranch && (
            <span
              className="git-readonly-pill is-current"
              title="当前仓库分支（只读展示）"
            >
              <IconBranch size={11} />
              <span>{workspace.gitContext.currentBranch}</span>
            </span>
          )}
          <button
            type="button"
            className="steps-bar-btn"
            onClick={() => setSearchOpen(true)}
            title="在当前项目的步骤、缺陷、拓展与笔记中搜索"
          >
            <IconSearch size={13} />
            <span>搜索</span>
          </button>
          <button
            type="button"
            className={`steps-bar-btn ${refreshing ? 'is-spinning' : ''}`}
            onClick={() => void loadFull(true, { forceRefresh: true, cacheMode: 'force_refresh' })}
            title="穿透缓存重新扫描 .agents/steps 并回写跨宿主共享缓存"
          >
            <IconRefresh size={13} />
            <span>刷新</span>
          </button>
        </div>
      </div>

      {/* 主体区域 */}
      <div className="steps-split-body">
        {activeSubTab === 'roadmap' ? (
          <>
            <div className="steps-left-col">
              <RoadmapView
                workspace={workspace}
                selectedStepId={selectedStep?.id ?? null}
                completedFoldExpanded={completedFoldExpanded}
                onToggleCompletedFold={() => setCompletedFoldExpanded((v) => !v)}
                onSelectStep={handleSelectStep}
                onOpenDoc={handleOpenDoc}
                onJumpToGitBranch={onJumpToGitBranch}
                onJumpToGitCommit={onJumpToGitCommit}
              />
            </div>

            <div className="steps-right-col">
              {openDocPath ? (
                <DocReader
                  repoPath={projectPath}
                  relPath={openDocPath}
                  transport={transport}
                  refreshNonce={docRefreshNonce}
                  backLabel="返回步骤详情"
                  onClose={() => setOpenDocPath(null)}
                  onOpenInFiles={(rel, split) => onJumpToFile?.(rel, null, split)}
                />
              ) : selectedStep ? (
                <StepDetailView
                  repoPath={projectPath}
                  transport={transport}
                  docRefreshNonce={docRefreshNonce}
                  step={selectedStep}
                  expandedSegId={expandedSegId}
                  nextSegmentId={workspace.nextSegment}
                  onToggleSegment={handleToggleSegment}
                  onOpenDoc={handleOpenDoc}
                  onOpenInFiles={(rel, split) => onJumpToFile?.(rel, null, split)}
                  onJumpToGitBranch={onJumpToGitBranch}
                  onJumpToGitCommit={onJumpToGitCommit}
                  onRunStepWorkflow={
                    onRunAiWorkflow
                      ? (kind, targetId, title) => onRunAiWorkflow({ kind, targetId, title })
                      : undefined
                  }
                  onAttachAiContext={onAttachAiContext}
                  onToast={onToast}
                />
              ) : (
                <div className="steps-muted-box">请在左侧选择一个开发步骤查看详情。</div>
              )}
            </div>
          </>
        ) : (
          <>
            <div className={`steps-full-col ${openDocPath ? 'has-reader' : ''}`}>
              {activeSubTab === 'fixes' ? (
                <FixesView
                  workspace={workspace}
                  onOpenDoc={handleOpenDoc}
                  onJumpToCodeLocation={handleJumpToCodeLocation}
                  onAttachAiContext={onAttachAiContext}
                />
              ) : activeSubTab === 'extensions' ? (
                <ExtensionsView
                  workspace={workspace}
                  focusExtId={focusExtId}
                  onConsumeFocusExt={() => setFocusExtId(null)}
                  onJumpToStep={handleSelectStep}
                  onOpenDoc={handleOpenDoc}
                  onRunStepDesign={
                    onRunAiWorkflow
                      ? (extId, title, summary) =>
                          onRunAiWorkflow({ kind: 'step_design', targetId: extId, title, summary })
                      : undefined
                  }
                />
              ) : (
                <DocsHubView workspace={workspace} onOpenDoc={handleOpenDoc} />
              )}
            </div>

            {openDocPath && (
              <div className="steps-right-col">
                <DocReader
                  repoPath={projectPath}
                  relPath={openDocPath}
                  transport={transport}
                  refreshNonce={docRefreshNonce}
                  backLabel="关闭阅读器"
                  onClose={() => setOpenDocPath(null)}
                  onOpenInFiles={(rel, split) => onJumpToFile?.(rel, null, split)}
                />
              </div>
            )}
          </>
        )}
      </div>

      <SearchModal
        open={searchOpen}
        workspace={workspace}
        onClose={() => setSearchOpen(false)}
        onSelectHit={handleSearchHit}
      />
    </div>
  );
};
