import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import './styles/fonts.css';
import './styles/theme.css';
import './styles/shell.css';
import './styles/ai.css';
import './styles/motion.css';
import { AddProjectModal, type AddProjectModalMode } from './components/AddProjectModal';
import { AiChatDrawer } from './components/AiChatDrawer';
import {
  AiWorkflowDrawer,
  type ActiveWorkflowRunState,
} from './components/AiWorkflowDrawer';
import {
  ContextMenuProvider,
  copyTextToClipboard,
  type ContextMenuEntry,
} from './components/ContextMenu';
import {
  IconArrowLeft,
  IconArrowRight,
  IconCopy,
  IconFolderOpen,
  IconRefresh,
  IconSearch,
  IconSettings,
  IconTerminal,
} from './components/Icons';
import { OverviewPane } from './components/OverviewPane';
import { PaletteModal, type PaletteMode } from './components/PaletteModal';
import { ProjectSidebar } from './components/ProjectSidebar';
import {
  SettingsModal,
  type SettingsModalTab,
} from './components/SettingsModal';
import { ShortcutsModal } from './components/ShortcutsModal';
import { StatusBar } from './components/StatusBar';
import { ToastBar, type ToastItem } from './components/ToastBar';
import { TopBar } from './components/TopBar';
import { TopicPlaceholder } from './components/TopicPlaceholder';
import { FilesPane, type FileFocusRequest } from './panes/files/FilesPane';
import { GitPane, type GitFocusRequest } from './panes/git/GitPane';
import { StepsPane, type StepsFocusRequest } from './panes/steps/StepsPane';
import type { HostBridge } from './host/types';
import type { ProjectsMgrTransport } from './transport/types';
import type { AiStartWorkflowReq, AiWorkflowKind, ChatContextChipInput } from './types/ai';
import type { NavigationTarget } from './types/files';
import type { NavStateDto, PaletteActionDto } from './types/navigation';
import type { SkillPreflightDto } from './types/skills';
import {
  DEFAULT_UI_ZOOM,
  UI_ZOOM_STEP,
  clampUiZoom,
  normalizeThemeId,
  pathCompareKey,
  type ActiveTopic,
  type GitCloneJobDto,
  type ProjectSummary,
  type ThemeId,
  type UiLayoutState,
  type WorkspaceSnapshotDto,
} from './types/workspace';
import {
  prefersReducedMotion,
  usePresence,
  useRetainedValue,
  useTransientFlag,
} from './utils/usePresence';

export interface ProjectsMgrWorkbenchProps {
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  initialProject?: string | null;
  initialTopic?: ActiveTopic;
  initialOpenFile?: string | null;
  initialOverview?: boolean;
  liveNavNonce?: number;
}

const DEFAULT_UI_STATE: UiLayoutState = {
  window_x: null,
  window_y: null,
  window_width: 1320,
  window_height: 820,
  maximized: false,
  sidebar_collapsed: false,
  sidebar_width: 268,
  last_selected_project: null,
  active_topic: 'steps',
  chat_drawer_open: false,
  chat_drawer_width: 360,
  theme_id: 'light',
  ui_zoom: DEFAULT_UI_ZOOM,
  sidebar_sort: 'default',
};

export const ProjectsMgrWorkbench: React.FC<ProjectsMgrWorkbenchProps> = ({
  transport,
  hostBridge,
  initialProject,
  initialTopic,
  initialOpenFile,
  initialOverview,
  liveNavNonce = 0,
}) => {
  const [loading, setLoading] = useState(true);
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const [fatalError, setFatalError] = useState<string | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceSnapshotDto | null>(null);
  const [uiState, setUiState] = useState<UiLayoutState>(() => {
    const hostMode = hostBridge.getHostThemeMode?.() ?? null;
    const narrowEmbedded =
      hostBridge.hostKind === 'agy' &&
      typeof window !== 'undefined' &&
      window.innerWidth < 760;
    return {
      ...DEFAULT_UI_STATE,
      theme_id: hostMode ?? DEFAULT_UI_STATE.theme_id,
      sidebar_collapsed: narrowEmbedded ? true : DEFAULT_UI_STATE.sidebar_collapsed,
    };
  });
  const [overviewOpen, setOverviewOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [addModalMode, setAddModalMode] = useState<AddProjectModalMode>('local');
  const [lastUpdatedAt, setLastUpdatedAt] = useState<number | null>(null);
  const [gitRefreshNonce, setGitRefreshNonce] = useState(0);
  const [stepsRefreshNonce, setStepsRefreshNonce] = useState(0);
  const [filesRefreshNonce, setFilesRefreshNonce] = useState(0);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [mountedTopics, setMountedTopics] = useState<Record<ActiveTopic, boolean>>({
    steps: false,
    git: false,
    files: false,
  });
  const [hostCssVars, setHostCssVars] = useState<Record<string, string>>(
    () => hostBridge.getHostThemeVariables?.() ?? {},
  );
  const [windowMaximized, setWindowMaximized] = useState(false);

  // 统一导航栈与跨专题定位状态
  const [navState, setNavState] = useState<NavStateDto>({
    canBack: false,
    canForward: false,
    len: 0,
    current: null,
  });
  const [stepsFocus, setStepsFocus] = useState<StepsFocusRequest | null>(null);
  const [gitFocus, setGitFocus] = useState<GitFocusRequest | null>(null);
  const [filesFocus, setFilesFocus] = useState<FileFocusRequest | null>(null);
  const [quickOpenNonce, setQuickOpenNonce] = useState(0);
  const [contentSearchNonce, setContentSearchNonce] = useState(0);

  // 可拖拽左右主副分屏与交互隔离状态
  const [splitOpen, setSplitOpen] = useState(false);
  const [splitRatio, setSplitRatio] = useState(0.54);
  const [splitDragging, setSplitDragging] = useState(false);
  const [sidebarResizing, setSidebarResizing] = useState(false);
  const [chatResizing, setChatResizing] = useState(false);
  const [splitFileFocus, setSplitFileFocus] = useState<FileFocusRequest | null>(null);
  const [themeSwitching, triggerThemeSwitch] = useTransientFlag(260);
  const [recentlyAddedPath, setRecentlyAddedPath] = useState<string | null>(null);
  const recentlyAddedTimerRef = useRef<number | null>(null);
  const [enteringView, setEnteringView] = useState<'steps' | 'git' | 'files' | 'overview' | null>(
    null,
  );
  const prevViewKeyRef = useRef<string | null>(null);

  const markRecentlyAdded = useCallback((projectPath: string) => {
    setRecentlyAddedPath(projectPath);
    if (recentlyAddedTimerRef.current !== null) {
      window.clearTimeout(recentlyAddedTimerRef.current);
    }
    recentlyAddedTimerRef.current = window.setTimeout(() => {
      recentlyAddedTimerRef.current = null;
      setRecentlyAddedPath(null);
    }, 1200);
  }, []);

  useEffect(() => {
    return () => {
      if (recentlyAddedTimerRef.current !== null) {
        window.clearTimeout(recentlyAddedTimerRef.current);
      }
    };
  }, []);

  // 全局命令面板 / 跨专题搜索 + 全量 Fetch / Pull / Push 状态
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteMode, setPaletteMode] = useState<PaletteMode>('commands');
  const [fetchingAll, setFetchingAll] = useState(false);
  const [pullingAll, setPullingAll] = useState(false);
  const [pushingAll, setPushingAll] = useState(false);

  // 统一设置面板、技能中心与流式工作流状态
  const defaultSettingsTab: SettingsModalTab =
    hostBridge.canToggleTheme || hostBridge.canZoomUi ? 'appearance' : 'platform';
  const [appMeta, setAppMeta] = useState<{ version: string; dataDir: string }>({
    version: '0.1.0',
    dataDir: '',
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsModalTab>(defaultSettingsTab);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [primaryDirtyFiles, setPrimaryDirtyFiles] = useState(0);
  const [splitDirtyFiles, setSplitDirtyFiles] = useState(0);
  const [closeGuardOpen, setCloseGuardOpen] = useState(false);
  const closeGuardPresence = usePresence(closeGuardOpen, 150);
  const [activeWorkflowRun, setActiveWorkflowRun] = useState<ActiveWorkflowRunState | null>(null);
  const [lastWorkflowReq, setLastWorkflowReq] = useState<AiStartWorkflowReq | null>(null);
  const [preflightMissing, setPreflightMissing] = useState<{
    req: AiStartWorkflowReq;
    missing: SkillPreflightDto[];
  } | null>(null);
  const preflightPresence = usePresence(Boolean(preflightMissing), 150);
  const activePreflight = useRetainedValue(preflightMissing);
  const [aiCommitDraft, setAiCommitDraft] = useState<{ text: string; nonce: number } | null>(null);
  const [pendingChatChips, setPendingChatChips] = useState<ChatContextChipInput[]>([]);

  const toastIdRef = useRef(1);
  const toastTimersRef = useRef<Map<number, number>>(new Map());
  const focusSeqRef = useRef(1);
  const saveTimerRef = useRef<number | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const splitWrapRef = useRef<HTMLDivElement | null>(null);
  const uiStateRef = useRef<UiLayoutState>(uiState);
  uiStateRef.current = uiState;
  const activeWorkflowRunRef = useRef<ActiveWorkflowRunState | null>(activeWorkflowRun);
  activeWorkflowRunRef.current = activeWorkflowRun;
  const totalDirtyFiles = primaryDirtyFiles + splitDirtyFiles;
  const totalDirtyFilesRef = useRef(totalDirtyFiles);
  totalDirtyFilesRef.current = totalDirtyFiles;

  const dismissToast = useCallback((id: number) => {
    const existingTimer = toastTimersRef.current.get(id);
    if (existingTimer !== undefined) {
      window.clearTimeout(existingTimer);
      toastTimersRef.current.delete(id);
    }
    if (prefersReducedMotion()) {
      setToasts((prev) => prev.filter((t) => t.id !== id));
      return;
    }
    setToasts((prev) => prev.map((t) => (t.id === id ? { ...t, closing: true } : t)));
    const removeTimer = window.setTimeout(() => {
      toastTimersRef.current.delete(id);
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 200);
    toastTimersRef.current.set(id, removeTimer);
  }, []);

  const pushToast = useCallback(
    (
      message: string,
      opts?: { tone?: 'info' | 'error'; actionLabel?: string; onAction?: () => void },
    ) => {
      const id = toastIdRef.current++;
      setToasts((prev) => [...prev.slice(-3), { id, message, ...opts }]);
      const autoTimer = window.setTimeout(() => {
        toastTimersRef.current.delete(id);
        dismissToast(id);
      }, 6000);
      toastTimersRef.current.set(id, autoTimer);
    },
    [dismissToast],
  );

  useEffect(() => {
    const timers = toastTimersRef.current;
    return () => {
      for (const timer of timers.values()) {
        window.clearTimeout(timer);
      }
      timers.clear();
    };
  }, []);

  useEffect(() => {
    if (!closeGuardOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        setCloseGuardOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [closeGuardOpen]);

  const persistUiPatch = useCallback(
    (patch: Partial<UiLayoutState>, immediate = false) => {
      setUiState((prev) => {
        const next = { ...prev, ...patch };
        uiStateRef.current = next;
        if (saveTimerRef.current !== null) {
          window.clearTimeout(saveTimerRef.current);
          saveTimerRef.current = null;
        }
        if (immediate) {
          void transport.saveUiState(next).catch(() => {});
        } else {
          saveTimerRef.current = window.setTimeout(() => {
            saveTimerRef.current = null;
            void transport.saveUiState(uiStateRef.current).catch(() => {});
          }, 180);
        }
        return next;
      });
    },
    [transport],
  );

  // 同步文档 data-theme 与 colorScheme（确保首帧底色与原生滚动条/表单控件和主题一致）
  useEffect(() => {
    if (typeof document === 'undefined') return;
    document.documentElement.dataset.theme = uiState.theme_id;
    document.documentElement.style.colorScheme = uiState.theme_id === 'dark' ? 'dark' : 'light';
  }, [uiState.theme_id]);

  // 桌面原生 WebView 缩放同步（防启动闪烁铁律：必须门控在 prefsLoaded && canZoomUi）
  useEffect(() => {
    if (!prefsLoaded || !hostBridge.canZoomUi || !hostBridge.setUiZoom) return;
    void hostBridge.setUiZoom(clampUiZoom(uiState.ui_zoom)).catch(() => {});
  }, [hostBridge, prefsLoaded, uiState.ui_zoom]);

  // 订阅外部宿主注入的主题 CSS 变量与浅/深色模式切换（为 AGY / DSH 主题接管服务）
  useEffect(() => {
    const unsubVars = hostBridge.subscribeHostTheme?.((vars) => {
      setHostCssVars(vars);
    });
    const unsubMode = hostBridge.subscribeHostThemeMode?.((mode) => {
      setUiState((prev) => (prev.theme_id === mode ? prev : { ...prev, theme_id: mode }));
    });
    return () => {
      unsubVars?.();
      unsubMode?.();
    };
  }, [hostBridge]);

  // 订阅桌面端窗口最大化/还原状态，保持顶栏窗口图标实时同步
  useEffect(() => {
    if (!hostBridge.canControlWindow || !hostBridge.subscribeWindowMaximized) return;
    return hostBridge.subscribeWindowMaximized((maximized) => {
      setWindowMaximized(maximized);
    });
  }, [hostBridge]);

  // 订阅桌面端关窗防误关守卫：干净态直接放行秒退，存在未保存文件改动时弹出应用内确认窗
  useEffect(() => {
    if (!hostBridge.canControlWindow || !hostBridge.subscribeWindowCloseGuard) return;
    return hostBridge.subscribeWindowCloseGuard(
      () => totalDirtyFilesRef.current > 0,
      () => setCloseGuardOpen(true),
    );
  }, [hostBridge]);

  // 首次引导加载 + 订阅后端防抖文件监听推送
  useEffect(() => {
    let active = true;
    void transport
      .getBootstrap()
      .then((boot) => {
        if (!active) return;
        setWorkspace(boot.workspace);
        setAppMeta({ version: boot.version, dataDir: boot.data_dir });
        const resolvedProject =
          initialProject ??
          boot.ui_state.last_selected_project ??
          boot.workspace.last_project ??
          boot.workspace.projects[0]?.path ??
          null;
        const resolvedOpenFile = initialOpenFile ?? boot.startup.open_file ?? null;
        const resolvedTopic: ActiveTopic =
          resolvedOpenFile
            ? 'files'
            : (initialTopic ?? boot.startup.initial_topic ?? boot.ui_state.active_topic ?? 'steps');
        const hostMode = hostBridge.getHostThemeMode?.() ?? null;
        const resolvedTheme =
          !hostBridge.canToggleTheme && hostMode !== null
            ? hostMode
            : (hostMode ?? normalizeThemeId(boot.ui_state.theme_id));
        const narrowEmbedded =
          hostBridge.hostKind === 'agy' &&
          typeof window !== 'undefined' &&
          window.innerWidth < 760;
        const mergedUi: UiLayoutState = {
          ...boot.ui_state,
          last_selected_project: resolvedProject,
          active_topic: resolvedTopic,
          theme_id: resolvedTheme,
          ui_zoom: clampUiZoom(boot.ui_state.ui_zoom),
          sidebar_collapsed: narrowEmbedded ? true : boot.ui_state.sidebar_collapsed,
        };
        setUiState(mergedUi);
        setPrefsLoaded(true);
        const startOverview =
          initialOverview !== undefined ? initialOverview : Boolean(boot.startup.overview);
        setOverviewOpen(startOverview);
        if (resolvedOpenFile && resolvedProject) {
          const openTarget = resolvedOpenFile.replace(/\\/g, '/');
          setFilesFocus({ relPath: openTarget, line: null, nonce: focusSeqRef.current++ });
        }
        if (boot.startup.open_settings) {
          const rawSetting = boot.startup.open_settings.toLowerCase();
          const requestedTab: SettingsModalTab =
            rawSetting === 'cache'
              ? 'cache'
              : rawSetting === 'skills'
                ? 'skills'
                : rawSetting === 'platform' || rawSetting === 'workbench'
                  ? 'platform'
                  : rawSetting === 'ai'
                    ? hostBridge.aiMode === 'builtin'
                      ? 'ai'
                      : 'platform'
                    : rawSetting === 'appearance' || rawSetting === 'general' || rawSetting === 'theme'
                      ? 'appearance'
                      : defaultSettingsTab;
          setSettingsTab(requestedTab);
          setSettingsOpen(true);
        }
        setLastUpdatedAt(Date.now());
        setLoading(false);

        const initTarget: NavigationTarget = startOverview
          ? { kind: 'overview' }
          : resolvedProject
            ? { kind: 'project_topic', project_path: resolvedProject, topic: resolvedTopic }
            : { kind: 'overview' };
        void transport.navPush(initTarget).then(setNavState).catch(() => {});
      })
      .catch((err) => {
        if (!active) return;
        setFatalError(err instanceof Error ? err.message : String(err));
        setLoading(false);
      });

    const unsub = transport.subscribeProjectUpdates((ev) => {
      if (!active) return;
      setWorkspace((prev) => {
        if (!prev) return prev;
        const key = pathCompareKey(ev.path);
        return {
          ...prev,
          summaries: { ...prev.summaries, [key]: ev.summary },
          state_signature: ev.state_signature,
        };
      });
      if (pathCompareKey(ev.path) === pathCompareKey(uiStateRef.current.last_selected_project)) {
        setGitRefreshNonce((n) => n + 1);
        setStepsRefreshNonce((n) => n + 1);
        setFilesRefreshNonce((n) => n + 1);
      }
      setLastUpdatedAt(Date.now());
    });

    const unsubAi = transport.subscribeAiStream((ev) => {
      if (!active) return;
      const cur = activeWorkflowRunRef.current;
      if (!cur || cur.runId !== ev.run_id) return;

      if (ev.stream_kind === 'started') {
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id ? { ...prev, status: 'running' } : prev,
        );
      } else if (ev.stream_kind === 'stage') {
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id ? { ...prev, stage: ev.text } : prev,
        );
      } else if (ev.stream_kind === 'chunk') {
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id
            ? { ...prev, output: prev.output + (ev.text ?? '') }
            : prev,
        );
      } else if (ev.stream_kind === 'finished') {
        const finalText = ev.text ?? cur.output;
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id
            ? { ...prev, status: 'succeeded', output: finalText, elapsedMs: ev.elapsed_ms }
            : prev,
        );
        if (cur.kind === 'git_commit_msg' && finalText.trim()) {
          void transport
            .aiParseCommitMessage(finalText)
            .then((parsed) => {
              if (parsed.fullMessage.trim()) {
                setAiCommitDraft({ text: parsed.fullMessage, nonce: focusSeqRef.current++ });
                pushToast('已将 AI 生成的规范提交语回填到提交输入框（未自动提交）');
              }
            })
            .catch(() => {});
        }
      } else if (ev.stream_kind === 'failed') {
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id
            ? { ...prev, status: 'failed', error: ev.text ?? '执行失败' }
            : prev,
        );
      } else if (ev.stream_kind === 'cancelled') {
        setActiveWorkflowRun((prev) =>
          prev && prev.runId === ev.run_id ? { ...prev, status: 'cancelled' } : prev,
        );
      }
    });

    return () => {
      active = false;
      unsub();
      unsubAi();
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
    };
    // 仅在 transport 首次挂载时引导；后续外部工具重入通过 liveNavNonce 响应
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [transport]);

  const selectedProjectPath =
    uiState.last_selected_project ??
    workspace?.last_project ??
    workspace?.projects[0]?.path ??
    null;

  const activeProject = useMemo(() => {
    if (!workspace || !selectedProjectPath) return null;
    const key = pathCompareKey(selectedProjectPath);
    return workspace.projects.find((p) => pathCompareKey(p.path) === key) ?? null;
  }, [selectedProjectPath, workspace]);

  const activeSummary: ProjectSummary | null = useMemo(() => {
    if (!workspace || !activeProject) return null;
    return workspace.summaries[pathCompareKey(activeProject.path)] ?? null;
  }, [activeProject, workspace]);

  // 同步原生窗体标题（独立桌面模式生效，插件宿主可静默忽略）
  useEffect(() => {
    if (!hostBridge.canControlWindow) return;
    const title = activeProject ? `${activeProject.name} · 开发平台` : '开发平台';
    void hostBridge.setWindowTitle(title);
  }, [activeProject, hostBridge]);

  const switchProjectSilent = useCallback(
    (projectPath: string) => {
      if (pathCompareKey(projectPath) === pathCompareKey(uiStateRef.current.last_selected_project)) {
        return;
      }
      setSplitOpen(false);
      setSplitFileFocus(null);
      setPendingChatChips([]);
      persistUiPatch({ last_selected_project: projectPath }, true);
      void transport
        .selectProject(projectPath)
        .then((snap) => {
          setWorkspace(snap);
          setLastUpdatedAt(Date.now());
        })
        .catch(() => {});
    },
    [persistUiPatch, transport],
  );

  // 集中式跨专题统一导航路由器（所有 6 向双向跳转 + 前进/后退 + 总览/命令面板统一收口于此）
  const applyNavigationTarget = useCallback(
    (target: NavigationTarget, recordHistory = true) => {
      const nonce = focusSeqRef.current++;

      if (recordHistory) {
        void transport.navPush(target).then(setNavState).catch(() => {});
      }

      switch (target.kind) {
        case 'overview':
          setOverviewOpen(true);
          break;
        case 'project_topic':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: target.topic }, true);
          break;
        case 'step_segment':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: 'steps' }, true);
          setStepsFocus({
            subTab: 'roadmap',
            stepId: target.step_id,
            segmentId: target.segment_id,
            nonce,
          });
          break;
        case 'step_doc':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: 'steps' }, true);
          setStepsFocus({ subTab: 'roadmap', docPath: target.rel_path, nonce });
          break;
        case 'step_registry':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: 'steps' }, true);
          setStepsFocus({ subTab: target.sub_tab, nonce });
          break;
        case 'git_commit':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: 'git' }, true);
          setGitFocus({
            tab: 'history',
            oid: target.oid,
            branchFilter: target.branch_filter,
            fileFilter: target.file_filter,
            nonce,
          });
          break;
        case 'git_change_file':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          persistUiPatch({ last_selected_project: target.project_path, active_topic: 'git' }, true);
          setGitFocus({
            tab: 'changes',
            workingFile: target.rel_path,
            nonce,
          });
          break;
        case 'file_location':
          switchProjectSilent(target.project_path);
          setOverviewOpen(false);
          if (target.open_in_split) {
            setSplitOpen(true);
            setSplitFileFocus({ relPath: target.rel_path, line: target.line, nonce });
          } else {
            persistUiPatch(
              { last_selected_project: target.project_path, active_topic: 'files' },
              true,
            );
            setFilesFocus({ relPath: target.rel_path, line: target.line, nonce });
          }
          break;
      }
    },
    [persistUiPatch, switchProjectSilent, transport],
  );

  const handleGoBack = useCallback(() => {
    void transport
      .navBack()
      .then((res) => {
        setNavState(res.state);
        if (res.target) applyNavigationTarget(res.target, false);
      })
      .catch(() => {});
  }, [applyNavigationTarget, transport]);

  const handleGoForward = useCallback(() => {
    void transport
      .navForward()
      .then((res) => {
        setNavState(res.state);
        if (res.target) applyNavigationTarget(res.target, false);
      })
      .catch(() => {});
  }, [applyNavigationTarget, transport]);

  const handleChangeZoom = useCallback(
    (nextZoom: number) => {
      if (!hostBridge.canZoomUi) return;
      const clamped = clampUiZoom(nextZoom);
      if (Math.abs(clamped - clampUiZoom(uiStateRef.current.ui_zoom)) < 0.001) return;
      persistUiPatch({ ui_zoom: clamped }, true);
    },
    [hostBridge.canZoomUi, persistUiPatch],
  );

  const handleStepZoom = useCallback(
    (delta: number) => {
      if (!hostBridge.canZoomUi) return;
      const current = clampUiZoom(uiStateRef.current.ui_zoom);
      handleChangeZoom(clampUiZoom(current + delta));
    },
    [handleChangeZoom, hostBridge.canZoomUi],
  );

  // 桌面端 Ctrl+滚轮 持久化原生缩放（图片预览区自动避让）
  useEffect(() => {
    if (!hostBridge.canZoomUi) return;
    const el = rootRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.deltaY === 0) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('.fv-image-stage')) return;
      e.preventDefault();
      handleStepZoom(e.deltaY < 0 ? UI_ZOOM_STEP : -UI_ZOOM_STEP);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [handleStepZoom, hostBridge.canZoomUi]);

  // 键盘快捷键（尊重 HostBridge.shortcutProfile：embedded_safe 避让宿主冲突键位，desktop_full 启用全量键位）
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.isComposing) return;
      if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
        if (e.key === 'ArrowLeft') {
          e.preventDefault();
          handleGoBack();
          return;
        }
        if (e.key === 'ArrowRight') {
          e.preventDefault();
          handleGoForward();
          return;
        }
      }
      if ((e.ctrlKey || e.metaKey) && !e.altKey) {
        const k = e.key.toLowerCase();
        // 双档通用：Ctrl+K 跨专题聚合检索、Ctrl+/ 快捷键速查表
        if (!e.shiftKey && k === 'k') {
          e.preventDefault();
          setPaletteMode('cross_search');
          setPaletteOpen(true);
          return;
        }
        if (!e.shiftKey && (e.key === '/' || e.code === 'Slash')) {
          e.preventDefault();
          setShortcutsOpen((v) => !v);
          return;
        }
        if (hostBridge.shortcutProfile !== 'desktop_full') return;

        if (e.shiftKey && k === 'p') {
          e.preventDefault();
          setPaletteMode('commands');
          setPaletteOpen(true);
        } else if (!e.shiftKey && (e.key === ',' || e.code === 'Comma')) {
          e.preventDefault();
          setSettingsOpen((openNow) => {
            if (!openNow) {
              setSettingsTab(defaultSettingsTab);
            }
            return !openNow;
          });
        } else if (!e.shiftKey && k === 'b') {
          e.preventDefault();
          persistUiPatch({ sidebar_collapsed: !uiStateRef.current.sidebar_collapsed }, true);
        } else if (!e.shiftKey && k === 'j' && hostBridge.aiMode === 'builtin') {
          e.preventDefault();
          persistUiPatch({ chat_drawer_open: !uiStateRef.current.chat_drawer_open }, true);
        } else if (!e.shiftKey && k === 'r') {
          // 阻止 WebView 默认整页刷新，改为并发刷新全部监控项目
          e.preventDefault();
          if (!refreshing) {
            setRefreshing(true);
            void transport
              .probeAllProjects(true)
              .then((snap) => {
                setWorkspace(snap);
                setLastUpdatedAt(Date.now());
              })
              .catch(() => {})
              .finally(() => setRefreshing(false));
          }
        } else if (
          hostBridge.canZoomUi &&
          !e.shiftKey &&
          (e.key === '=' || e.key === '+' || e.code === 'Equal' || e.code === 'NumpadAdd')
        ) {
          e.preventDefault();
          handleStepZoom(UI_ZOOM_STEP);
        } else if (
          hostBridge.canZoomUi &&
          !e.shiftKey &&
          (e.key === '-' || e.key === '_' || e.code === 'Minus' || e.code === 'NumpadSubtract')
        ) {
          e.preventDefault();
          handleStepZoom(-UI_ZOOM_STEP);
        } else if (
          hostBridge.canZoomUi &&
          !e.shiftKey &&
          (k === '0' || e.code === 'Digit0' || e.code === 'Numpad0')
        ) {
          e.preventDefault();
          handleChangeZoom(DEFAULT_UI_ZOOM);
        } else if (!e.shiftKey && k === '4') {
          e.preventDefault();
          applyNavigationTarget({ kind: 'overview' });
        } else if (!e.shiftKey && k === '1' && activeProject) {
          e.preventDefault();
          applyNavigationTarget({
            kind: 'project_topic',
            project_path: activeProject.path,
            topic: 'steps',
          });
        } else if (!e.shiftKey && k === '2' && activeProject) {
          e.preventDefault();
          applyNavigationTarget({
            kind: 'project_topic',
            project_path: activeProject.path,
            topic: 'git',
          });
        } else if (!e.shiftKey && k === '3' && activeProject) {
          e.preventDefault();
          applyNavigationTarget({
            kind: 'project_topic',
            project_path: activeProject.path,
            topic: 'files',
          });
        } else if (!e.shiftKey && k === 'p' && activeProject) {
          e.preventDefault();
          setOverviewOpen(false);
          persistUiPatch({ active_topic: 'files' }, true);
          setQuickOpenNonce((n) => n + 1);
        } else if (e.shiftKey && k === 'f' && activeProject) {
          e.preventDefault();
          setOverviewOpen(false);
          persistUiPatch({ active_topic: 'files' }, true);
          setContentSearchNonce((n) => n + 1);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    activeProject,
    applyNavigationTarget,
    defaultSettingsTab,
    handleChangeZoom,
    handleGoBack,
    handleGoForward,
    handleStepZoom,
    hostBridge.aiMode,
    hostBridge.canZoomUi,
    hostBridge.shortcutProfile,
    persistUiPatch,
    refreshing,
    transport,
  ]);

  // 左右分屏拖拽调整比例
  const handleStartSplitDrag = (e: React.MouseEvent) => {
    e.preventDefault();
    setSplitDragging(true);
    const onMove = (mv: MouseEvent) => {
      const box = splitWrapRef.current?.getBoundingClientRect();
      if (!box || box.width <= 0) return;
      const ratio = (mv.clientX - box.left) / box.width;
      setSplitRatio(Math.min(0.72, Math.max(0.3, ratio)));
    };
    const onUp = () => {
      setSplitDragging(false);
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  const handleSelectProject = useCallback(
    (path: string) => {
      applyNavigationTarget({
        kind: 'project_topic',
        project_path: path,
        topic: uiStateRef.current.active_topic,
      });
    },
    [applyNavigationTarget],
  );

  const handleRefreshAll = useCallback(() => {
    if (refreshing) return;
    setRefreshing(true);
    void transport
      .probeAllProjects(true)
      .then((snap) => {
        setWorkspace(snap);
        setLastUpdatedAt(Date.now());
      })
      .catch((err) => {
        pushToast(`刷新失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      })
      .finally(() => setRefreshing(false));
  }, [pushToast, refreshing, transport]);

  const handleRefreshOne = useCallback(
    (path: string) => {
      void transport
        .probeOneProject(path, true)
        .then((summary) => {
          setWorkspace((prev) => {
            if (!prev) return prev;
            return {
              ...prev,
              summaries: { ...prev.summaries, [pathCompareKey(summary.path)]: summary },
            };
          });
          setLastUpdatedAt(Date.now());
        })
        .catch((err) => {
          pushToast(`单项目探测失败：${err instanceof Error ? err.message : String(err)}`, {
            tone: 'error',
          });
        });
    },
    [pushToast, transport],
  );

  const handleTogglePin = useCallback(
    (path: string) => {
      void transport
        .togglePinProject(path)
        .then((snap) => setWorkspace(snap))
        .catch((err) => {
          pushToast(`置顶操作失败：${err instanceof Error ? err.message : String(err)}`, {
            tone: 'error',
          });
        });
    },
    [pushToast, transport],
  );

  const handleRemoveProject = useCallback(
    (path: string, name: string) => {
      void transport
        .removeProject(path)
        .then((res) => {
          setWorkspace(res.workspace);
          if (pathCompareKey(uiStateRef.current.last_selected_project) === pathCompareKey(path)) {
            persistUiPatch(
              { last_selected_project: res.workspace.last_project ?? res.workspace.projects[0]?.path ?? null },
              true,
            );
          }
          pushToast(`已将「${name}」移出监控列表（本地文件夹未受影响）`, {
            actionLabel: '撤销',
            onAction: () => {
              void transport.undoRemoveProject().then((restored) => {
                setWorkspace(restored);
                if (restored.last_project) {
                  persistUiPatch({ last_selected_project: restored.last_project }, true);
                }
              });
            },
          });
        })
        .catch((err) => {
          pushToast(`移出失败：${err instanceof Error ? err.message : String(err)}`, {
            tone: 'error',
          });
        });
    },
    [persistUiPatch, pushToast, transport],
  );

  const handleOpenAddModal = useCallback((mode: AddProjectModalMode = 'local') => {
    setAddModalMode(mode);
    setAddModalOpen(true);
  }, []);

  const defaultCloneParentDir = useMemo(() => {
    const counts = new Map<string, { dir: string; count: number }>();
    for (const p of workspace?.projects ?? []) {
      const cleaned = p.path.trim().replace(/[\\/]+$/, '');
      const idx = Math.max(cleaned.lastIndexOf('\\'), cleaned.lastIndexOf('/'));
      if (idx <= 2) continue;
      const dir = cleaned.slice(0, idx);
      const key = dir.toLowerCase();
      const cur = counts.get(key);
      if (cur) {
        cur.count += 1;
      } else {
        counts.set(key, { dir, count: 1 });
      }
    }
    let best = '';
    let bestCount = 0;
    for (const item of counts.values()) {
      if (item.count > bestCount) {
        best = item.dir;
        bestCount = item.count;
      }
    }
    return best;
  }, [workspace?.projects]);

  const handleClonedProject = useCallback(
    async (job: GitCloneJobDto) => {
      if (job.addedProject) {
        const snap = await transport.listProjects();
        setWorkspace(snap);
        setOverviewOpen(false);
        persistUiPatch({ last_selected_project: job.addedProject.path }, true);
        markRecentlyAdded(job.addedProject.path);
        setLastUpdatedAt(Date.now());
        pushToast(`已克隆并加入项目「${job.addedProject.name}」`);
      } else {
        pushToast(`仓库已克隆到：${job.targetPath}`);
      }
    },
    [markRecentlyAdded, persistUiPatch, pushToast, transport],
  );

  const handleAddedSingle = useCallback(
    async (path: string) => {
      const res = await transport.addProject(path);
      setWorkspace(res.workspace);
      setOverviewOpen(false);
      persistUiPatch({ last_selected_project: res.entry.path }, true);
      if (res.is_new) {
        markRecentlyAdded(res.entry.path);
      }
      setLastUpdatedAt(Date.now());
      pushToast(res.is_new ? `已加入项目「${res.entry.name}」` : `已切换到项目「${res.entry.name}」`);
    },
    [markRecentlyAdded, persistUiPatch, pushToast, transport],
  );

  const handleChangeTheme = useCallback(
    (theme: ThemeId) => {
      if (!hostBridge.canToggleTheme) return;
      if (theme !== uiStateRef.current.theme_id) {
        triggerThemeSwitch();
      }
      persistUiPatch({ theme_id: theme }, true);
    },
    [hostBridge.canToggleTheme, persistUiPatch, triggerThemeSwitch],
  );

  const handleFetchAllRepos = useCallback(() => {
    if (fetchingAll) return;
    setFetchingAll(true);
    void transport
      .gitFetchAllRepos()
      .then((res) => {
        pushToast(
          `全量 Git Fetch 完成：成功 ${res.fetched} 个，跳过 ${res.skipped} 个，失败 ${res.failed} 个`,
          { tone: res.failed > 0 ? 'error' : 'info' },
        );
        handleRefreshAll();
        setGitRefreshNonce((n) => n + 1);
      })
      .catch((err) => {
        pushToast(`全量 Fetch 失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      })
      .finally(() => setFetchingAll(false));
  }, [fetchingAll, handleRefreshAll, pushToast, transport]);

  const handlePullAllRepos = useCallback(() => {
    if (pullingAll || pushingAll) return;
    setPullingAll(true);
    void transport
      .gitPullAllRepos()
      .then((res) => {
        const failedNames = res.items
          .filter((i) => i.status === 'failed')
          .map((i) => `${i.repoName}（${i.message}）`)
          .slice(0, 2)
          .join('；');
        const summary = `全量 Git Pull 完成：更新 ${res.synced} 个，跳过/最新 ${res.skipped} 个${
          res.failed > 0 ? `，失败 ${res.failed} 个${failedNames ? `：${failedNames}` : ''}` : ''
        }`;
        pushToast(summary, { tone: res.failed > 0 ? 'error' : 'info' });
        handleRefreshAll();
        setGitRefreshNonce((n) => n + 1);
      })
      .catch((err) => {
        pushToast(`全量 Pull 失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      })
      .finally(() => setPullingAll(false));
  }, [handleRefreshAll, pullingAll, pushToast, pushingAll, transport]);

  const handlePushAllRepos = useCallback(() => {
    if (pushingAll || pullingAll) return;
    setPushingAll(true);
    void transport
      .gitPushAllRepos()
      .then((res) => {
        const failedNames = res.items
          .filter((i) => i.status === 'failed')
          .map((i) => `${i.repoName}（${i.message}）`)
          .slice(0, 2)
          .join('；');
        const summary = `全量 Git Push 完成：推送 ${res.synced} 个，跳过/无需推送 ${res.skipped} 个${
          res.failed > 0 ? `，失败 ${res.failed} 个${failedNames ? `：${failedNames}` : ''}` : ''
        }`;
        pushToast(summary, { tone: res.failed > 0 ? 'error' : 'info' });
        handleRefreshAll();
        setGitRefreshNonce((n) => n + 1);
      })
      .catch((err) => {
        pushToast(`全量 Push 失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      })
      .finally(() => setPushingAll(false));
  }, [handleRefreshAll, pullingAll, pushToast, pushingAll, transport]);

  const handleOpenProjectInExplorer = useCallback(
    (projectPath: string) => {
      void transport.filesOpenInExplorer({ repoPath: projectPath, relPath: '' }).catch((err) => {
        pushToast(`无法在资源管理器中打开：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      });
    },
    [pushToast, transport],
  );

  const handleOpenProjectInTerminal = useCallback(
    (projectPath: string) => {
      void transport.filesOpenInTerminal({ repoPath: projectPath, relPath: '' }).catch((err) => {
        pushToast(`无法打开系统终端：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      });
    },
    [pushToast, transport],
  );

  const handleCopyProjectPath = useCallback(
    (projectPath: string) => {
      void copyTextToClipboard(projectPath).then((ok) => {
        if (ok) {
          pushToast(`已复制项目路径：${projectPath}`);
        } else {
          pushToast('复制路径失败：剪贴板不可用', { tone: 'error' });
        }
      });
    },
    [pushToast],
  );

  const handleGitFetchOne = useCallback(
    (projectPath: string, projectName: string) => {
      pushToast(`正在对「${projectName}」执行 Git Fetch...`);
      void transport
        .gitFetchRepo(projectPath)
        .then((res) => {
          const isFailed = res.status === 'failed';
          pushToast(
            isFailed
              ? `「${projectName}」Fetch 失败：${res.message}`
              : `「${projectName}」Fetch 完成${res.message ? `：${res.message}` : ''}`,
            { tone: isFailed ? 'error' : 'info' },
          );
          handleRefreshOne(projectPath);
          setGitRefreshNonce((n) => n + 1);
        })
        .catch((err) => {
          pushToast(
            `「${projectName}」Fetch 失败：${err instanceof Error ? err.message : String(err)}`,
            { tone: 'error' },
          );
        });
    },
    [handleRefreshOne, pushToast, transport],
  );

  const handleGitPullOne = useCallback(
    (projectPath: string, projectName: string) => {
      pushToast(`正在对「${projectName}」执行 Git Pull...`);
      void transport
        .gitPullBranch(projectPath)
        .then((msg) => {
          pushToast(`「${projectName}」Pull 完成${msg ? `：${msg}` : ''}`);
          handleRefreshOne(projectPath);
          setGitRefreshNonce((n) => n + 1);
        })
        .catch((err) => {
          pushToast(
            `「${projectName}」Pull 失败：${err instanceof Error ? err.message : String(err)}`,
            { tone: 'error' },
          );
        });
    },
    [handleRefreshOne, pushToast, transport],
  );

  const handleGitPushOne = useCallback(
    (projectPath: string, projectName: string) => {
      pushToast(`正在推送「${projectName}」当前分支...`);
      void transport
        .gitPushBranch(projectPath)
        .then((msg) => {
          pushToast(`「${projectName}」Push 完成${msg ? `：${msg}` : ''}`);
          handleRefreshOne(projectPath);
          setGitRefreshNonce((n) => n + 1);
        })
        .catch((err) => {
          pushToast(
            `「${projectName}」Push 失败：${err instanceof Error ? err.message : String(err)}`,
            { tone: 'error' },
          );
        });
    },
    [handleRefreshOne, pushToast, transport],
  );

  const buildFallbackContextMenu = useCallback((): ContextMenuEntry[] => {
    const selectedText =
      typeof window !== 'undefined' ? (window.getSelection()?.toString().trim() ?? '') : '';
    const items: ContextMenuEntry[] = [];

    if (selectedText) {
      items.push(
        {
          kind: 'item',
          id: 'wb-copy-selection',
          label: '复制选中内容',
          icon: <IconCopy size={13} />,
          shortcut: 'Ctrl+C',
          onSelect: () => {
            void copyTextToClipboard(selectedText).then((ok) => {
              if (ok) pushToast('已复制选中内容');
            });
          },
        },
        { kind: 'separator', id: 'wb-sep-sel' },
      );
    }

    if (activeProject) {
      const exists = activeSummary ? activeSummary.exists : true;
      items.push(
        {
          kind: 'header',
          id: 'wb-active-proj-head',
          label: activeProject.name,
          subtitle: activeProject.path,
        },
        {
          kind: 'item',
          id: 'wb-open-explorer',
          label: '在资源管理器中打开当前项目',
          icon: <IconFolderOpen size={13} />,
          disabled: !exists,
          onSelect: () => handleOpenProjectInExplorer(activeProject.path),
        },
        {
          kind: 'item',
          id: 'wb-open-terminal',
          label: '在终端中打开当前项目',
          icon: <IconTerminal size={13} />,
          disabled: !exists,
          onSelect: () => handleOpenProjectInTerminal(activeProject.path),
        },
        {
          kind: 'item',
          id: 'wb-copy-proj-path',
          label: '复制当前项目路径',
          icon: <IconCopy size={13} />,
          onSelect: () => handleCopyProjectPath(activeProject.path),
        },
        { kind: 'separator', id: 'wb-sep-nav' },
      );
    }

    items.push(
      {
        kind: 'item',
        id: 'wb-nav-back',
        label: '后退',
        icon: <IconArrowLeft size={13} />,
        shortcut: 'Alt+←',
        disabled: !navState.canBack,
        onSelect: handleGoBack,
      },
      {
        kind: 'item',
        id: 'wb-nav-forward',
        label: '前进',
        icon: <IconArrowRight size={13} />,
        shortcut: 'Alt+→',
        disabled: !navState.canForward,
        onSelect: handleGoForward,
      },
      {
        kind: 'item',
        id: 'wb-refresh-all',
        label: '刷新全部项目',
        icon: <IconRefresh size={13} />,
        shortcut: hostBridge.shortcutProfile === 'desktop_full' ? 'Ctrl+R' : undefined,
        disabled: refreshing || (workspace?.projects.length ?? 0) === 0,
        onSelect: handleRefreshAll,
      },
      { kind: 'separator', id: 'wb-sep-tools' },
      {
        kind: 'item',
        id: 'wb-cross-search',
        label: '跨专题聚合检索',
        icon: <IconSearch size={13} />,
        shortcut: 'Ctrl+K',
        onSelect: () => {
          setPaletteMode('cross_search');
          setPaletteOpen(true);
        },
      },
      {
        kind: 'item',
        id: 'wb-open-settings',
        label: '打开设置中心',
        icon: <IconSettings size={13} />,
        shortcut: hostBridge.shortcutProfile === 'desktop_full' ? 'Ctrl+,' : undefined,
        onSelect: () => {
          setSettingsTab(defaultSettingsTab);
          setSettingsOpen(true);
        },
      },
    );

    return items;
  }, [
    activeProject,
    activeSummary,
    defaultSettingsTab,
    handleCopyProjectPath,
    handleGoBack,
    handleGoForward,
    handleOpenProjectInExplorer,
    handleOpenProjectInTerminal,
    handleRefreshAll,
    hostBridge.shortcutProfile,
    navState.canBack,
    navState.canForward,
    pushToast,
    refreshing,
    workspace?.projects.length,
  ]);

  const launchBuiltinWorkflow = useCallback(
    async (fullReq: AiStartWorkflowReq) => {
      setLastWorkflowReq(fullReq);
      try {
        const started = await transport.aiStartWorkflow(fullReq);
        setActiveWorkflowRun({
          runId: started.runId,
          kind: started.kind,
          title: started.title,
          profileName: started.profileName,
          status: 'running',
          stage: '准备启动...',
          output: '',
          error: null,
          elapsedMs: null,
        });
      } catch (err) {
        pushToast(
          `启动 AI 工作流失败：${err instanceof Error ? err.message : String(err)}`,
          { tone: 'error' },
        );
      }
    },
    [pushToast, transport],
  );

  const runOrDispatchWorkflow = useCallback(
    (partialReq: Omit<AiStartWorkflowReq, 'repoPath'>) => {
      if (!activeProject) {
        pushToast('请先选择一个项目目录', { tone: 'error' });
        return;
      }
      const fullReq: AiStartWorkflowReq = { ...partialReq, repoPath: activeProject.path };

      if (hostBridge.aiMode === 'host_session' && hostBridge.dispatchHostPrompt) {
        const kindLabelMap: Record<AiWorkflowKind, string> = {
          step_init: `/step-init`,
          step_design: `/step-design ${fullReq.targetId ?? ''} ${fullReq.title ?? ''}`.trim(),
          step_work: `/step-work ${fullReq.targetId ?? ''}`.trim(),
          step_finish: `/step-finish ${fullReq.targetId ?? ''}`.trim(),
          git_auto_commit: `/auto-commit ${fullReq.pushAfter ? '' : 'no-push'}`.trim(),
          git_commit_msg: '请根据当前项目已暂存 Diff 生成规范中文 Git 提交语（不自动提交）',
          git_diff_explain: `请解读文件 ${fullReq.filePath ?? ''} 的变更意图与风险：\n\n${(fullReq.diffText ?? '').slice(0, 6000)}`,
        };
        void hostBridge
          .dispatchHostPrompt({
            title: `项目「${activeProject.name}」工作流`,
            prompt: kindLabelMap[fullReq.kind],
            projectPath: activeProject.path,
            mode: 'message',
          })
          .then(() => pushToast('已派发工作流指令到当前宿主会话'))
          .catch((err) =>
            pushToast(`派发宿主会话失败：${err instanceof Error ? err.message : String(err)}`, {
              tone: 'error',
            }),
          );
        return;
      }

      if (hostBridge.aiMode !== 'builtin') {
        pushToast('当前宿主环境已禁用内置 AI 调度', { tone: 'error' });
        return;
      }

      const requiredSkillMap: Partial<Record<AiWorkflowKind, string>> = {
        step_init: 'step-init',
        step_design: 'step-design',
        step_work: 'step-work',
        step_finish: 'step-finish',
        git_auto_commit: 'auto-commit',
      };
      const reqSkill = requiredSkillMap[fullReq.kind];
      if (!reqSkill) {
        void launchBuiltinWorkflow(fullReq);
        return;
      }

      void transport
        .skillsPreflight({ repoPath: activeProject.path, skillNames: [reqSkill] })
        .then((checks) => {
          const missing = checks.filter((c) => !c.available);
          if (missing.length > 0) {
            setPreflightMissing({ req: fullReq, missing });
          } else {
            void launchBuiltinWorkflow(fullReq);
          }
        })
        .catch(() => {
          void launchBuiltinWorkflow(fullReq);
        });
    },
    [activeProject, hostBridge, launchBuiltinWorkflow, pushToast, transport],
  );

  const handleAttachAiContext = useCallback(
    (chip: ChatContextChipInput) => {
      if (hostBridge.aiMode === 'host_session' && hostBridge.dispatchHostPrompt) {
        void hostBridge
          .dispatchHostPrompt({
            title: `附带上下文：${chip.label}`,
            prompt: `以下是来自「${activeProject?.name ?? '当前项目'}」的上下文（${chip.label} ${chip.detail}）：\n\n${chip.content.slice(0, 12_000)}`,
            projectPath: activeProject?.path,
            mode: 'context',
          })
          .then(() => pushToast(`已将「${chip.label}」附带为宿主对话上下文`))
          .catch((err) =>
            pushToast(`派发宿主上下文失败：${err instanceof Error ? err.message : String(err)}`, {
              tone: 'error',
            }),
          );
        return;
      }
      if (hostBridge.aiMode !== 'builtin') {
        pushToast('当前宿主模式不支持内置 AI 对话', { tone: 'error' });
        return;
      }
      setPendingChatChips((prev) => {
        const exists = prev.some((c) => c.id === chip.id);
        if (exists) {
          return prev.map((c) => (c.id === chip.id ? chip : c));
        }
        return [...prev, chip];
      });
      if (!uiStateRef.current.chat_drawer_open) {
        persistUiPatch({ chat_drawer_open: true }, true);
      }
      pushToast(`已带入 AI 上下文：${chip.label}`);
    },
    [activeProject, hostBridge, persistUiPatch, pushToast],
  );

  const handleExecutePaletteAction = useCallback(
    (action: PaletteActionDto) => {
      switch (action.kind) {
        case 'navigate':
          applyNavigationTarget(action.target);
          break;
        case 'toggle_sidebar':
          persistUiPatch({ sidebar_collapsed: !uiStateRef.current.sidebar_collapsed }, true);
          break;
        case 'toggle_split_files':
          setOverviewOpen(false);
          setSplitOpen((v) => !v);
          break;
        case 'refresh_all':
          handleRefreshAll();
          break;
        case 'fetch_all':
          handleFetchAllRepos();
          break;
        case 'pull_all':
          handlePullAllRepos();
          break;
        case 'push_all':
          handlePushAllRepos();
          break;
        case 'open_add_project':
          handleOpenAddModal('local');
          break;
        case 'open_clone_repo':
          handleOpenAddModal('clone');
          break;
        case 'switch_theme':
          handleChangeTheme(action.theme_id);
          break;
        case 'open_quick_open':
          if (activeProject) {
            setOverviewOpen(false);
            persistUiPatch({ active_topic: 'files' }, true);
            setQuickOpenNonce((n) => n + 1);
          }
          break;
        case 'open_content_search':
          if (activeProject) {
            setOverviewOpen(false);
            persistUiPatch({ active_topic: 'files' }, true);
            setContentSearchNonce((n) => n + 1);
          }
          break;
        case 'open_settings':
          setSettingsTab(defaultSettingsTab);
          setSettingsOpen(true);
          break;
        case 'toggle_chat_drawer':
          if (hostBridge.aiMode === 'builtin') {
            persistUiPatch({ chat_drawer_open: !uiStateRef.current.chat_drawer_open }, true);
          } else {
            pushToast('当前宿主环境使用外部宿主对话流，未挂载右侧抽屉。');
          }
          break;
        case 'open_shortcuts':
          setShortcutsOpen(true);
          break;
        case 'zoom_in':
          handleStepZoom(UI_ZOOM_STEP);
          break;
        case 'zoom_out':
          handleStepZoom(-UI_ZOOM_STEP);
          break;
        case 'zoom_reset':
          handleChangeZoom(DEFAULT_UI_ZOOM);
          break;
      }
    },
    [
      activeProject,
      applyNavigationTarget,
      defaultSettingsTab,
      handleChangeTheme,
      handleChangeZoom,
      handleFetchAllRepos,
      handlePullAllRepos,
      handlePushAllRepos,
      handleRefreshAll,
      handleStepZoom,
      hostBridge.aiMode,
      persistUiPatch,
      pushToast,
    ],
  );

  // 响应嵌入宿主（AGY）后续重复调用 open_projects_mgr 传入的新项目 / 专题 / 文件定位
  useEffect(() => {
    if (liveNavNonce === 0 || loading) return;
    if (initialOverview) {
      applyNavigationTarget({ kind: 'overview' });
      return;
    }
    const targetProject = initialProject ?? uiStateRef.current.last_selected_project;
    if (initialOpenFile && targetProject) {
      applyNavigationTarget({
        kind: 'file_location',
        project_path: targetProject,
        rel_path: initialOpenFile.replace(/\\/g, '/'),
        line: null,
        open_in_split: false,
      });
      return;
    }
    if (targetProject) {
      applyNavigationTarget({
        kind: 'project_topic',
        project_path: targetProject,
        topic: initialTopic ?? uiStateRef.current.active_topic,
      });
    }
  }, [applyNavigationTarget, initialOpenFile, initialOverview, initialProject, initialTopic, liveNavNonce, loading]);

  const handleOpenHostFile = useCallback(
    (relPath: string) => {
      if (!hostBridge.openHostFile || !activeProject) return;
      const root = activeProject.path.replace(/[\\/]+$/, '');
      const cleanRel = relPath.replace(/^[\\/]+/, '');
      const sep = root.includes('\\') ? '\\' : '/';
      const absPath = `${root}${sep}${cleanRel.replace(/[\\/]/g, sep)}`;
      void hostBridge
        .openHostFile(absPath)
        .then((ok) => {
          if (ok) {
            pushToast(`已在宿主侧栏打开 ${cleanRel}`);
          } else {
            pushToast('当前宿主视图不支持侧栏打开文件', { tone: 'error' });
          }
        })
        .catch(() => {
          pushToast('当前宿主视图不支持侧栏打开文件', { tone: 'error' });
        });
    },
    [activeProject, hostBridge, pushToast],
  );

  const aiActionsEnabled = hostBridge.aiMode !== 'disabled';
  const workflowHandler = aiActionsEnabled ? runOrDispatchWorkflow : undefined;
  const attachContextHandler = aiActionsEnabled ? handleAttachAiContext : undefined;
  const openHostFileHandler = hostBridge.openHostFile ? handleOpenHostFile : undefined;

  // 按需挂载已访问专题并在切换后保持挂载（零卸载零白屏）
  useEffect(() => {
    if (!activeProject || overviewOpen) return;
    const topic = uiState.active_topic;
    setMountedTopics((prev) => (prev[topic] ? prev : { ...prev, [topic]: true }));
  }, [activeProject, overviewOpen, uiState.active_topic]);

  // 切换顶部专题或总览时触发轻柔和淡入（保持保活容器零卸载，不丢失草稿与滚动位置）
  useEffect(() => {
    if (loading) return;
    const viewKey: 'steps' | 'git' | 'files' | 'overview' = overviewOpen
      ? 'overview'
      : uiState.active_topic;
    if (prevViewKeyRef.current === null) {
      prevViewKeyRef.current = viewKey;
      return;
    }
    if (prevViewKeyRef.current === viewKey) return;
    prevViewKeyRef.current = viewKey;
    if (prefersReducedMotion()) return;
    setEnteringView(viewKey);
    const timer = window.setTimeout(() => {
      setEnteringView((cur) => (cur === viewKey ? null : cur));
    }, 200);
    return () => window.clearTimeout(timer);
  }, [loading, overviewOpen, uiState.active_topic]);

  const anyResizing = sidebarResizing || splitDragging || chatResizing;

  const renderPrimaryTopicPane = () => {
    if (!activeProject) return null;
    const showSteps = mountedTopics.steps || uiState.active_topic === 'steps';
    const showGit = mountedTopics.git || uiState.active_topic === 'git';
    const showFiles = mountedTopics.files || uiState.active_topic === 'files';
    const stepsVisible = !overviewOpen && uiState.active_topic === 'steps';
    const gitVisible = !overviewOpen && uiState.active_topic === 'git';
    const filesVisible = !overviewOpen && uiState.active_topic === 'files';

    return (
      <>
        {showSteps && (
          <div
            className={`pm-topic-host ${stepsVisible ? '' : 'is-hidden'} ${
              stepsVisible && enteringView === 'steps' ? 'pm-panel-enter' : ''
            }`}
          >
            <StepsPane
              projectPath={activeProject.path}
              transport={transport}
              isActive={stepsVisible}
              projectChangeNonce={stepsRefreshNonce}
              focusRequest={stepsFocus}
              onJumpToGitBranch={(branch) =>
                applyNavigationTarget({
                  kind: 'git_commit',
                  project_path: activeProject.path,
                  oid: null,
                  branch_filter: branch,
                  file_filter: null,
                })
              }
              onJumpToGitCommit={(oid) =>
                applyNavigationTarget({
                  kind: 'git_commit',
                  project_path: activeProject.path,
                  oid,
                  branch_filter: null,
                  file_filter: null,
                })
              }
              onJumpToFile={(relPath, line, openInSplit) =>
                applyNavigationTarget({
                  kind: 'file_location',
                  project_path: activeProject.path,
                  rel_path: relPath,
                  line: line ?? null,
                  open_in_split: Boolean(openInSplit),
                })
              }
              onRunAiWorkflow={workflowHandler}
              onAttachAiContext={attachContextHandler}
              onToast={pushToast}
            />
          </div>
        )}
        {showGit && (
          <div
            className={`pm-topic-host ${gitVisible ? '' : 'is-hidden'} ${
              gitVisible && enteringView === 'git' ? 'pm-panel-enter' : ''
            }`}
          >
            <GitPane
              projectPath={activeProject.path}
              transport={transport}
              isActive={gitVisible}
              projectChangeNonce={gitRefreshNonce}
              focusRequest={gitFocus}
              onGitMutated={() => handleRefreshOne(activeProject.path)}
              onRefreshAllProjects={handleRefreshAll}
              onJumpToStep={(stepId, segmentId, taskId) =>
                applyNavigationTarget({
                  kind: 'step_segment',
                  project_path: activeProject.path,
                  step_id: stepId,
                  segment_id: segmentId ?? null,
                  highlight_task: taskId ?? null,
                })
              }
              onJumpToFile={(relPath, openInSplit) =>
                applyNavigationTarget({
                  kind: 'file_location',
                  project_path: activeProject.path,
                  rel_path: relPath,
                  line: null,
                  open_in_split: Boolean(openInSplit),
                })
              }
              aiCommitDraft={aiCommitDraft}
              onRunAiWorkflow={workflowHandler}
              onAttachAiContext={attachContextHandler}
              canSendHostMessage={Boolean(hostBridge.canSendMessage)}
              onSendHostPrompt={
                hostBridge.canSendMessage && hostBridge.dispatchHostPrompt
                  ? async (title, prompt) => {
                      await hostBridge.dispatchHostPrompt!({
                        title,
                        prompt,
                        projectPath: activeProject.path,
                        mode: 'message',
                      });
                    }
                  : undefined
              }
              onToast={pushToast}
            />
          </div>
        )}
        {showFiles && (
          <div
            className={`pm-topic-host ${filesVisible ? '' : 'is-hidden'} ${
              filesVisible && enteringView === 'files' ? 'pm-panel-enter' : ''
            }`}
          >
            <FilesPane
              projectPath={activeProject.path}
              transport={transport}
              isActive={filesVisible}
              projectChangeNonce={filesRefreshNonce}
              focusRequest={filesFocus}
              quickOpenNonce={quickOpenNonce}
              contentSearchNonce={contentSearchNonce}
              onNavigateSteps={(target) => applyNavigationTarget(target)}
              onNavigateGitFileHistory={(relPath) =>
                applyNavigationTarget({
                  kind: 'git_commit',
                  project_path: activeProject.path,
                  oid: null,
                  branch_filter: null,
                  file_filter: relPath,
                })
              }
              onNavigateGitChangeFile={(relPath) =>
                applyNavigationTarget({
                  kind: 'git_change_file',
                  project_path: activeProject.path,
                  rel_path: relPath,
                })
              }
              onOpenInSplit={(relPath, line) =>
                applyNavigationTarget({
                  kind: 'file_location',
                  project_path: activeProject.path,
                  rel_path: relPath,
                  line: line ?? null,
                  open_in_split: true,
                })
              }
              onOpenHostFile={openHostFileHandler}
              onFileSaved={() => handleRefreshOne(activeProject.path)}
              onDirtyCountChange={setPrimaryDirtyFiles}
              onAttachAiContext={attachContextHandler}
              onToast={pushToast}
            />
          </div>
        )}
      </>
    );
  };

  return (
    <div
      ref={rootRef}
      className={`pm-root ${anyResizing ? 'is-resizing' : ''} ${
        themeSwitching ? 'is-theme-switching' : ''
      }`}
      data-theme={uiState.theme_id}
      style={hostCssVars as React.CSSProperties}
    >
      <ContextMenuProvider onFallbackContextMenu={buildFallbackContextMenu}>
      <TopBar
        sidebarCollapsed={uiState.sidebar_collapsed}
        activeProject={activeProject}
        activeSummary={activeSummary}
        activeTopic={uiState.active_topic}
        overviewOpen={overviewOpen}
        refreshing={refreshing}
        canGoBack={navState.canBack}
        canGoForward={navState.canForward}
        splitOpen={splitOpen}
        onToggleSidebar={() =>
          persistUiPatch({ sidebar_collapsed: !uiState.sidebar_collapsed }, true)
        }
        onGoBack={handleGoBack}
        onGoForward={handleGoForward}
        onToggleSplit={() => setSplitOpen((v) => !v)}
        onSelectTopic={(topic) => {
          if (activeProject) {
            applyNavigationTarget({
              kind: 'project_topic',
              project_path: activeProject.path,
              topic,
            });
          } else {
            setOverviewOpen(false);
            persistUiPatch({ active_topic: topic }, true);
          }
        }}
        onToggleOverview={() => {
          if (overviewOpen) {
            setOverviewOpen(false);
          } else {
            applyNavigationTarget({ kind: 'overview' });
          }
        }}
        onRefreshAll={handleRefreshAll}
        onOpenAddModal={() => handleOpenAddModal('local')}
        onOpenPalette={(mode) => {
          setPaletteMode(mode);
          setPaletteOpen(true);
        }}
        onOpenSettings={() => {
          setSettingsTab(defaultSettingsTab);
          setSettingsOpen(true);
        }}
        showAiChatToggle={hostBridge.aiMode === 'builtin'}
        chatDrawerOpen={uiState.chat_drawer_open}
        onToggleChatDrawer={() =>
          persistUiPatch({ chat_drawer_open: !uiStateRef.current.chat_drawer_open }, true)
        }
        showWindowControls={hostBridge.canControlWindow}
        windowMaximized={windowMaximized}
        onMinimizeWindow={() => {
          void hostBridge.minimizeWindow?.();
        }}
        onToggleMaximizeWindow={() => {
          void hostBridge.toggleMaximizeWindow?.().then((next) => {
            setWindowMaximized(next);
          });
        }}
        onCloseWindow={() => {
          void hostBridge.closeWindow?.();
        }}
      />

      <div className={`pm-body ${!loading ? 'pm-workbench-ready' : ''}`}>
        <div
          className={`pm-sidebar-shell ${uiState.sidebar_collapsed ? 'is-collapsed' : ''}`}
          style={{ width: uiState.sidebar_width }}
          aria-hidden={uiState.sidebar_collapsed || undefined}
        >
          <ProjectSidebar
            width={uiState.sidebar_width}
            projects={workspace?.projects ?? []}
            summaries={workspace?.summaries ?? {}}
            parentHints={workspace?.parent_hints ?? {}}
            selectedProjectPath={activeProject?.path ?? null}
            recentlyAddedPath={recentlyAddedPath}
            sort={uiState.sidebar_sort ?? 'default'}
            refreshing={refreshing}
            fetchingAll={fetchingAll}
            pullingAll={pullingAll}
            pushingAll={pushingAll}
            lastUpdatedAt={lastUpdatedAt}
            onChangeSort={(nextSort) => persistUiPatch({ sidebar_sort: nextSort }, true)}
            onResizeWidth={(w) => setUiState((prev) => ({ ...prev, sidebar_width: w }))}
            onResizeCommit={(w) => persistUiPatch({ sidebar_width: w }, true)}
            onResizingChange={setSidebarResizing}
            onSelectProject={handleSelectProject}
            onSelectProjectToGit={(projectPath) =>
              applyNavigationTarget({
                kind: 'project_topic',
                project_path: projectPath,
                topic: 'git',
              })
            }
            onSelectProjectToFixes={(projectPath) =>
              applyNavigationTarget({
                kind: 'step_registry',
                project_path: projectPath,
                sub_tab: 'fixes',
              })
            }
            onOpenProjectTopic={(projectPath, topic) =>
              applyNavigationTarget({
                kind: 'project_topic',
                project_path: projectPath,
                topic,
              })
            }
            onOpenInExplorer={handleOpenProjectInExplorer}
            onOpenInTerminal={handleOpenProjectInTerminal}
            onCopyPath={handleCopyProjectPath}
            onTogglePin={handleTogglePin}
            onRefreshAll={handleRefreshAll}
            onFetchAll={handleFetchAllRepos}
            onPullAll={handlePullAllRepos}
            onPushAll={handlePushAllRepos}
            onGitFetchOne={handleGitFetchOne}
            onGitPullOne={handleGitPullOne}
            onGitPushOne={handleGitPushOne}
            onRefreshOne={handleRefreshOne}
            onRemoveProject={handleRemoveProject}
            onOpenAddModal={() => handleOpenAddModal('local')}
            onOpenCloneModal={() => handleOpenAddModal('clone')}
          />
        </div>

        <main
          className={`pm-main ${
            !fatalError && !loading && !overviewOpen && activeProject ? 'is-pane' : ''
          }`}
        >
          {fatalError ? (
            <div className="pm-placeholder-wrap">
              <div className="pm-inline-error">工作台初始化失败：{fatalError}</div>
            </div>
          ) : loading ? (
            <div className="pm-placeholder-wrap">
              <div className="pm-slot-note">正在加载本地项目清册与监控摘要...</div>
            </div>
          ) : !overviewOpen && activeProject ? (
            splitOpen ? (
              <div className="pm-split-wrap" ref={splitWrapRef}>
                <div className="pm-split-primary" style={{ width: `${splitRatio * 100}%` }}>
                  {renderPrimaryTopicPane()}
                </div>
                <div
                  className={`pm-split-handle ${splitDragging ? 'is-dragging' : ''}`}
                  onMouseDown={handleStartSplitDrag}
                  title="左右拖拽调整分屏比例"
                />
                <div className="pm-split-secondary">
                  <FilesPane
                    projectPath={activeProject.path}
                    transport={transport}
                    projectChangeNonce={filesRefreshNonce}
                    compactMode
                    focusRequest={splitFileFocus}
                    onCloseSplit={() => setSplitOpen(false)}
                    onNavigateSteps={(target) => applyNavigationTarget(target)}
                    onNavigateGitFileHistory={(relPath) =>
                      applyNavigationTarget({
                        kind: 'git_commit',
                        project_path: activeProject.path,
                        oid: null,
                        branch_filter: null,
                        file_filter: relPath,
                      })
                    }
                    onNavigateGitChangeFile={(relPath) =>
                      applyNavigationTarget({
                        kind: 'git_change_file',
                        project_path: activeProject.path,
                        rel_path: relPath,
                      })
                    }
                    onOpenHostFile={openHostFileHandler}
                    onFileSaved={() => handleRefreshOne(activeProject.path)}
                    onDirtyCountChange={setSplitDirtyFiles}
                    onAttachAiContext={attachContextHandler}
                    onToast={pushToast}
                  />
                </div>
              </div>
            ) : (
              renderPrimaryTopicPane()
            )
          ) : overviewOpen ? (
            <div className={enteringView === 'overview' ? 'pm-panel-enter' : undefined}>
            <OverviewPane
              projects={workspace?.projects ?? []}
              summaries={workspace?.summaries ?? {}}
              parentHints={workspace?.parent_hints ?? {}}
              refreshing={refreshing}
              fetchingAll={fetchingAll}
              pullingAll={pullingAll}
              pushingAll={pushingAll}
              onRefreshAll={handleRefreshAll}
              onFetchAll={handleFetchAllRepos}
              onPullAll={handlePullAllRepos}
              onPushAll={handlePushAllRepos}
              onOpenAddModal={() => handleOpenAddModal('local')}
              onOpenCloneModal={() => handleOpenAddModal('clone')}
              onOpenProjectTopic={(projectPath, topic) =>
                applyNavigationTarget({
                  kind: 'project_topic',
                  project_path: projectPath,
                  topic,
                })
              }
              onOpenInExplorer={handleOpenProjectInExplorer}
              onOpenInTerminal={handleOpenProjectInTerminal}
              onCopyPath={handleCopyProjectPath}
              onTogglePin={handleTogglePin}
              onRefreshOne={handleRefreshOne}
              onGitFetchOne={handleGitFetchOne}
              onGitPullOne={handleGitPullOne}
              onGitPushOne={handleGitPushOne}
              onRemoveProject={handleRemoveProject}
            />
            </div>
          ) : (
            <TopicPlaceholder
              activeTopic={uiState.active_topic}
              overviewOpen={overviewOpen}
              project={activeProject}
              summary={activeSummary}
              totalProjects={workspace?.projects.length ?? 0}
              onOpenAddModal={() => handleOpenAddModal('local')}
            />
          )}
        </main>

        {hostBridge.aiMode === 'builtin' && activeProject && (
          <AiChatDrawer
            open={uiState.chat_drawer_open}
            projectPath={activeProject.path}
            projectName={activeProject.name}
            width={uiState.chat_drawer_width}
            transport={transport}
            pendingChips={pendingChatChips}
            onRemoveChip={(id) =>
              setPendingChatChips((prev) => prev.filter((c) => c.id !== id))
            }
            onClearChips={() => setPendingChatChips([])}
            onResizeWidth={(w) => setUiState((prev) => ({ ...prev, chat_drawer_width: w }))}
            onResizeCommit={(w) => persistUiPatch({ chat_drawer_width: w }, true)}
            onResizingChange={setChatResizing}
            onClose={() => persistUiPatch({ chat_drawer_open: false }, true)}
            onNavigateTarget={(target) => applyNavigationTarget(target)}
            onToast={pushToast}
          />
        )}
      </div>

      <StatusBar
        activeProject={activeProject}
        activeSummary={activeSummary}
        totalProjects={workspace?.projects.length ?? 0}
        themeId={uiState.theme_id}
        uiZoom={clampUiZoom(uiState.ui_zoom)}
        canZoomUi={hostBridge.canZoomUi}
        hostKind={hostBridge.hostKind}
        lastUpdatedAt={lastUpdatedAt}
        onOpenShortcuts={() => setShortcutsOpen(true)}
        onOpenSettings={(tab) => {
          setSettingsTab(tab);
          setSettingsOpen(true);
        }}
        onOpenInExplorer={handleOpenProjectInExplorer}
        onOpenInTerminal={handleOpenProjectInTerminal}
        onCopyPath={handleCopyProjectPath}
      />

      <AddProjectModal
        open={addModalOpen}
        initialMode={addModalMode}
        defaultCloneParentDir={defaultCloneParentDir}
        transport={transport}
        hostBridge={hostBridge}
        onClose={() => setAddModalOpen(false)}
        onAddedSingle={handleAddedSingle}
        onClonedProject={handleClonedProject}
      />

      <PaletteModal
        open={paletteOpen}
        mode={paletteMode}
        activeProjectPath={activeProject?.path ?? null}
        transport={transport}
        onChangeMode={setPaletteMode}
        onClose={() => setPaletteOpen(false)}
        onExecuteAction={handleExecutePaletteAction}
      />

      <SettingsModal
        open={settingsOpen}
        initialTab={settingsTab}
        activeProjectPath={activeProject?.path ?? null}
        transport={transport}
        hostBridge={hostBridge}
        themeId={uiState.theme_id}
        onChangeTheme={handleChangeTheme}
        uiZoom={clampUiZoom(uiState.ui_zoom)}
        onChangeZoom={handleChangeZoom}
        sidebarCollapsed={uiState.sidebar_collapsed}
        onToggleSidebar={() =>
          persistUiPatch({ sidebar_collapsed: !uiStateRef.current.sidebar_collapsed }, true)
        }
        sidebarWidth={uiState.sidebar_width}
        onChangeSidebarWidth={(w) => persistUiPatch({ sidebar_width: w }, true)}
        sidebarSort={uiState.sidebar_sort ?? 'default'}
        onChangeSidebarSort={(nextSort) => persistUiPatch({ sidebar_sort: nextSort }, true)}
        splitOpen={splitOpen}
        onToggleSplit={() => setSplitOpen((v) => !v)}
        chatDrawerOpen={uiState.chat_drawer_open}
        onToggleChatDrawer={() =>
          persistUiPatch({ chat_drawer_open: !uiStateRef.current.chat_drawer_open }, true)
        }
        onOpenShortcuts={() => setShortcutsOpen(true)}
        appVersion={appMeta.version}
        dataDir={appMeta.dataDir}
        onClose={() => setSettingsOpen(false)}
        onToast={pushToast}
      />

      <ShortcutsModal
        open={shortcutsOpen}
        shortcutProfile={hostBridge.shortcutProfile}
        transport={transport}
        onClose={() => setShortcutsOpen(false)}
      />

      {closeGuardPresence.mounted && (
        <div
          className="pm-modal-backdrop"
          data-state={closeGuardPresence.dataState}
          aria-hidden={closeGuardPresence.dataState === 'exit' || undefined}
          role="dialog"
          aria-modal="true"
          aria-label="未保存文件关闭确认"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setCloseGuardOpen(false);
          }}
        >
          <div className="pm-modal pm-confirm-modal" data-state={closeGuardPresence.dataState}>
            <div className="pm-modal-header">
              <span className="pm-modal-title">还有未保存的文件改动</span>
            </div>
            <div className="pm-modal-body">
              <div className="pm-stat-sub">
                当前有 <strong>{totalDirtyFiles}</strong> 个已编辑的文件尚未保存（可在文件专题按{' '}
                <kbd className="pm-kbd">Ctrl+S</kbd> 保存）。确定要放弃未保存的改动并关闭窗口吗？
              </div>
              <div className="pm-modal-footer-row">
                <button
                  type="button"
                  className="pm-btn pm-btn-subtle"
                  onClick={() => setCloseGuardOpen(false)}
                >
                  留下来继续编辑
                </button>
                <button
                  type="button"
                  className="pm-btn pm-btn-danger-outline"
                  onClick={() => {
                    setCloseGuardOpen(false);
                    void hostBridge.forceCloseWindow?.();
                  }}
                >
                  放弃改动并关闭
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {preflightPresence.mounted && activePreflight && (
        <div
          className="pm-preflight-banner"
          data-state={preflightPresence.dataState}
          aria-hidden={preflightPresence.dataState === 'exit' || undefined}
          role="alert"
        >
          <div style={{ fontWeight: 600, fontSize: 13 }}>
            启动工作流前检测到缺失核心技能：
            {activePreflight.missing.map((m) => m.skillName).join('、')}
          </div>
          <div className="pm-ai-muted">
            {activePreflight.missing[0]?.summaryCn}。建议先一键安装到用户全局{' '}
            <code>~/.agents/skills</code> 后再继续执行。
          </div>
          <div className="pm-ai-actions-row">
            <button
              type="button"
              className="pm-btn"
              onClick={() => {
                const { req, missing } = activePreflight;
                setPreflightMissing(null);
                void Promise.all(
                  missing.map((m) =>
                    transport.skillsInstallOne({
                      repoPath: req.repoPath,
                      scope: m.recommendedScope,
                      skillName: m.skillName,
                    }),
                  ),
                )
                  .then(() => {
                    pushToast(
                      `已自动补齐技能 ${missing.map((m) => m.skillName).join('、')}，开始执行工作流`,
                    );
                    void launchBuiltinWorkflow(req);
                  })
                  .catch((err) => {
                    pushToast(`补齐技能失败：${err instanceof Error ? err.message : String(err)}`, {
                      tone: 'error',
                    });
                  });
              }}
            >
              一键补齐并继续
            </button>
            <button
              type="button"
              className="pm-btn pm-btn-subtle"
              onClick={() => {
                setPreflightMissing(null);
                setSettingsTab('skills');
                setSettingsOpen(true);
              }}
            >
              打开技能中心查看
            </button>
            <button
              type="button"
              className="pm-btn pm-btn-subtle"
              onClick={() => {
                const { req } = activePreflight;
                setPreflightMissing(null);
                void launchBuiltinWorkflow(req);
              }}
            >
              跳过检查直接运行
            </button>
            <button
              type="button"
              className="pm-btn pm-btn-subtle"
              onClick={() => setPreflightMissing(null)}
            >
              取消
            </button>
          </div>
        </div>
      )}

      <AiWorkflowDrawer
        run={activeWorkflowRun}
        onCancel={(runId) => {
          void transport.aiCancelRun(runId);
        }}
        onClose={() => setActiveWorkflowRun(null)}
        onRetry={lastWorkflowReq ? () => void launchBuiltinWorkflow(lastWorkflowReq) : undefined}
        onApplyCommitMessage={(raw) => {
          void transport.aiParseCommitMessage(raw).then((parsed) => {
            if (parsed.fullMessage.trim()) {
              setAiCommitDraft({ text: parsed.fullMessage, nonce: focusSeqRef.current++ });
              pushToast('已回填提交语到 Git 提交框（未自动提交）');
            }
          });
        }}
      />

      <ToastBar toasts={toasts} onDismiss={dismissToast} />
      </ContextMenuProvider>
    </div>
  );
};
