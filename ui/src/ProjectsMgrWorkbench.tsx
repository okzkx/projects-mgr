import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import './styles/theme.css';
import './styles/shell.css';
import { AddProjectModal } from './components/AddProjectModal';
import { OverviewPane } from './components/OverviewPane';
import { PaletteModal, type PaletteMode } from './components/PaletteModal';
import { ProjectSidebar } from './components/ProjectSidebar';
import { StatusBar } from './components/StatusBar';
import { ToastBar, type ToastItem } from './components/ToastBar';
import { TopBar } from './components/TopBar';
import { TopicPlaceholder } from './components/TopicPlaceholder';
import { FilesPane, type FileFocusRequest } from './panes/files/FilesPane';
import { GitPane, type GitFocusRequest } from './panes/git/GitPane';
import { StepsPane, type StepsFocusRequest } from './panes/steps/StepsPane';
import type { HostBridge } from './host/types';
import type { ProjectsMgrTransport } from './transport/types';
import type { NavigationTarget } from './types/files';
import type { NavStateDto, PaletteActionDto } from './types/navigation';
import {
  pathCompareKey,
  type ActiveTopic,
  type LegacyImportPreview,
  type ProjectSummary,
  type ThemeId,
  type UiLayoutState,
  type WorkspaceSnapshotDto,
} from './types/workspace';

export interface ProjectsMgrWorkbenchProps {
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  initialProject?: string | null;
  initialTopic?: ActiveTopic;
}

const DEFAULT_UI_STATE: UiLayoutState = {
  window_x: null,
  window_y: null,
  window_width: 1320,
  window_height: 820,
  maximized: false,
  sidebar_collapsed: false,
  sidebar_width: 296,
  last_selected_project: null,
  active_topic: 'steps',
  chat_drawer_open: false,
  chat_drawer_width: 360,
  theme_id: 'light',
};

export const ProjectsMgrWorkbench: React.FC<ProjectsMgrWorkbenchProps> = ({
  transport,
  hostBridge,
  initialProject,
  initialTopic,
}) => {
  const [loading, setLoading] = useState(true);
  const [fatalError, setFatalError] = useState<string | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceSnapshotDto | null>(null);
  const [uiState, setUiState] = useState<UiLayoutState>(DEFAULT_UI_STATE);
  const [overviewOpen, setOverviewOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [legacyPreview, setLegacyPreview] = useState<LegacyImportPreview | null>(null);
  const [lastUpdatedAt, setLastUpdatedAt] = useState<number | null>(null);
  const [gitRefreshNonce, setGitRefreshNonce] = useState(0);
  const [stepsRefreshNonce, setStepsRefreshNonce] = useState(0);
  const [filesRefreshNonce, setFilesRefreshNonce] = useState(0);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [hostCssVars, setHostCssVars] = useState<Record<string, string>>(
    () => hostBridge.getHostThemeVariables?.() ?? {},
  );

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

  // 可拖拽左右主副分屏状态
  const [splitOpen, setSplitOpen] = useState(false);
  const [splitRatio, setSplitRatio] = useState(0.54);
  const [splitDragging, setSplitDragging] = useState(false);
  const [splitFileFocus, setSplitFileFocus] = useState<FileFocusRequest | null>(null);

  // 全局命令面板 / 跨专题搜索 + 全量 Fetch 状态
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteMode, setPaletteMode] = useState<PaletteMode>('commands');
  const [fetchingAll, setFetchingAll] = useState(false);

  const toastIdRef = useRef(1);
  const focusSeqRef = useRef(1);
  const saveTimerRef = useRef<number | null>(null);
  const splitWrapRef = useRef<HTMLDivElement | null>(null);
  const uiStateRef = useRef<UiLayoutState>(uiState);
  uiStateRef.current = uiState;

  const pushToast = useCallback(
    (
      message: string,
      opts?: { tone?: 'info' | 'error'; actionLabel?: string; onAction?: () => void },
    ) => {
      const id = toastIdRef.current++;
      setToasts((prev) => [...prev.slice(-3), { id, message, ...opts }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 6000);
    },
    [],
  );

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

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

  // 订阅外部宿主注入的主题 CSS 变量（为未来 AGY / DSH 主题接管预留）
  useEffect(() => {
    if (!hostBridge.subscribeHostTheme) return;
    return hostBridge.subscribeHostTheme((vars) => {
      setHostCssVars(vars);
    });
  }, [hostBridge]);

  // 首次引导加载 + 订阅后端防抖文件监听推送
  useEffect(() => {
    let active = true;
    void transport
      .getBootstrap()
      .then((boot) => {
        if (!active) return;
        setWorkspace(boot.workspace);
        setLegacyPreview(boot.legacy_preview);
        const resolvedProject =
          initialProject ??
          boot.ui_state.last_selected_project ??
          boot.workspace.last_project ??
          boot.workspace.projects[0]?.path ??
          null;
        const resolvedTopic =
          initialTopic ?? boot.startup.initial_topic ?? boot.ui_state.active_topic ?? 'steps';
        const mergedUi: UiLayoutState = {
          ...boot.ui_state,
          last_selected_project: resolvedProject,
          active_topic: resolvedTopic,
        };
        setUiState(mergedUi);
        const initialOverview = Boolean(boot.startup.overview);
        setOverviewOpen(initialOverview);
        if (boot.startup.open_file && resolvedProject) {
          const openTarget = boot.startup.open_file.replace(/\\/g, '/');
          setFilesFocus({ relPath: openTarget, line: null, nonce: focusSeqRef.current++ });
        }
        setLastUpdatedAt(Date.now());
        setLoading(false);

        const initTarget: NavigationTarget = initialOverview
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

    return () => {
      active = false;
      unsub();
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
    };
  }, [initialProject, initialTopic, transport]);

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
    const title =
      activeProject && activeProject.name.toLowerCase() !== 'projects-mgr'
        ? `${activeProject.name} · projects-mgr`
        : 'projects-mgr · 项目管理器';
    void hostBridge.setWindowTitle(title);
  }, [activeProject, hostBridge]);

  const switchProjectSilent = useCallback(
    (projectPath: string) => {
      if (pathCompareKey(projectPath) === pathCompareKey(uiStateRef.current.last_selected_project)) {
        return;
      }
      setSplitOpen(false);
      setSplitFileFocus(null);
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

  // 键盘快捷键（尊重 HostBridge.shortcutProfile：embedded_safe 避让宿主冲突键位，desktop_full 启用全量键位）
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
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
        // Ctrl+K 跨专题聚合检索（双档安全可用）
        if (!e.shiftKey && k === 'k') {
          e.preventDefault();
          setPaletteMode('cross_search');
          setPaletteOpen(true);
          return;
        }
        if (hostBridge.shortcutProfile !== 'desktop_full') return;

        if (e.shiftKey && k === 'p') {
          e.preventDefault();
          setPaletteMode('commands');
          setPaletteOpen(true);
        } else if (!e.shiftKey && k === 'b') {
          e.preventDefault();
          persistUiPatch({ sidebar_collapsed: !uiStateRef.current.sidebar_collapsed }, true);
        } else if (!e.shiftKey && k === '0') {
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
    handleGoBack,
    handleGoForward,
    hostBridge.shortcutProfile,
    persistUiPatch,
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

  const handleAddedSingle = useCallback(
    async (path: string) => {
      const res = await transport.addProject(path);
      setWorkspace(res.workspace);
      setOverviewOpen(false);
      persistUiPatch({ last_selected_project: res.entry.path }, true);
      setLastUpdatedAt(Date.now());
      pushToast(res.is_new ? `已加入项目「${res.entry.name}」` : `已切换到项目「${res.entry.name}」`);
    },
    [persistUiPatch, pushToast, transport],
  );

  const handleAddedBatch = useCallback(
    async (paths: string[]) => {
      const res = await transport.addProjectsBatch(paths);
      setWorkspace(res.workspace);
      setLastUpdatedAt(Date.now());
      pushToast(`已批量加入 ${res.added_count} 个本地项目`);
    },
    [pushToast, transport],
  );

  const handleImportedLegacy = useCallback(async () => {
    const res = await transport.importLegacyPlugins();
    setWorkspace(res.workspace);
    setLastUpdatedAt(Date.now());
    pushToast(
      `旧插件导入完成：新增 ${res.report.imported_count} 个，去重跳过 ${res.report.skipped_duplicate} 个`,
    );
  }, [pushToast, transport]);

  const handleChangeTheme = useCallback(
    (theme: ThemeId) => {
      persistUiPatch({ theme_id: theme }, true);
    },
    [persistUiPatch],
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
      })
      .catch((err) => {
        pushToast(`全量 Fetch 失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      })
      .finally(() => setFetchingAll(false));
  }, [fetchingAll, handleRefreshAll, pushToast, transport]);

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
        case 'open_add_project':
          setAddModalOpen(true);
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
        case 'toggle_chat_drawer':
        case 'open_settings':
        case 'open_shortcuts':
          pushToast('大模型设置、快捷键速查与 AI 对话抽屉将在分段 8.5 接入。');
          break;
      }
    },
    [
      activeProject,
      applyNavigationTarget,
      handleChangeTheme,
      handleFetchAllRepos,
      handleRefreshAll,
      persistUiPatch,
      pushToast,
    ],
  );

  const renderPrimaryTopicPane = () => {
    if (!activeProject) return null;
    if (uiState.active_topic === 'steps') {
      return (
        <StepsPane
          projectPath={activeProject.path}
          transport={transport}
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
          onToast={pushToast}
        />
      );
    }
    if (uiState.active_topic === 'git') {
      return (
        <GitPane
          projectPath={activeProject.path}
          transport={transport}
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
          onToast={pushToast}
        />
      );
    }
    return (
      <FilesPane
        projectPath={activeProject.path}
        transport={transport}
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
        onFileSaved={() => handleRefreshOne(activeProject.path)}
        onToast={pushToast}
      />
    );
  };

  return (
    <div
      className="pm-root"
      data-theme={uiState.theme_id}
      style={hostCssVars as React.CSSProperties}
    >
      <TopBar
        sidebarCollapsed={uiState.sidebar_collapsed}
        activeProject={activeProject}
        activeSummary={activeSummary}
        activeTopic={uiState.active_topic}
        overviewOpen={overviewOpen}
        themeId={uiState.theme_id}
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
        onChangeTheme={handleChangeTheme}
        onRefreshAll={handleRefreshAll}
        onOpenAddModal={() => setAddModalOpen(true)}
        onOpenPalette={(mode) => {
          setPaletteMode(mode);
          setPaletteOpen(true);
        }}
      />

      <div className="pm-body">
        {!uiState.sidebar_collapsed && (
          <ProjectSidebar
            width={uiState.sidebar_width}
            projects={workspace?.projects ?? []}
            summaries={workspace?.summaries ?? {}}
            parentHints={workspace?.parent_hints ?? {}}
            selectedProjectPath={activeProject?.path ?? null}
            refreshing={refreshing}
            onResizeWidth={(w) => setUiState((prev) => ({ ...prev, sidebar_width: w }))}
            onResizeCommit={(w) => persistUiPatch({ sidebar_width: w }, true)}
            onSelectProject={handleSelectProject}
            onTogglePin={handleTogglePin}
            onRefreshAll={handleRefreshAll}
            onRefreshOne={handleRefreshOne}
            onRemoveProject={handleRemoveProject}
            onOpenAddModal={() => setAddModalOpen(true)}
          />
        )}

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
                    onFileSaved={() => handleRefreshOne(activeProject.path)}
                    onToast={pushToast}
                  />
                </div>
              </div>
            ) : (
              renderPrimaryTopicPane()
            )
          ) : overviewOpen ? (
            <OverviewPane
              projects={workspace?.projects ?? []}
              summaries={workspace?.summaries ?? {}}
              parentHints={workspace?.parent_hints ?? {}}
              refreshing={refreshing}
              fetchingAll={fetchingAll}
              onRefreshAll={handleRefreshAll}
              onFetchAll={handleFetchAllRepos}
              onOpenAddModal={() => setAddModalOpen(true)}
              onOpenProjectTopic={(projectPath, topic) =>
                applyNavigationTarget({
                  kind: 'project_topic',
                  project_path: projectPath,
                  topic,
                })
              }
            />
          ) : (
            <TopicPlaceholder
              activeTopic={uiState.active_topic}
              overviewOpen={overviewOpen}
              project={activeProject}
              summary={activeSummary}
              totalProjects={workspace?.projects.length ?? 0}
              onOpenAddModal={() => setAddModalOpen(true)}
            />
          )}
        </main>
      </div>

      <StatusBar
        activeProject={activeProject}
        activeSummary={activeSummary}
        totalProjects={workspace?.projects.length ?? 0}
        themeId={uiState.theme_id}
        hostKind={hostBridge.hostKind}
        lastUpdatedAt={lastUpdatedAt}
      />

      <AddProjectModal
        open={addModalOpen}
        transport={transport}
        hostBridge={hostBridge}
        initialLegacyPreview={legacyPreview}
        onClose={() => setAddModalOpen(false)}
        onAddedSingle={handleAddedSingle}
        onAddedBatch={handleAddedBatch}
        onImportedLegacy={handleImportedLegacy}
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

      <ToastBar toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
};
