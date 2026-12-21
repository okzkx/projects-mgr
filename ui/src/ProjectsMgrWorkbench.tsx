import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import './styles/theme.css';
import './styles/shell.css';
import { AddProjectModal } from './components/AddProjectModal';
import { ProjectSidebar } from './components/ProjectSidebar';
import { StatusBar } from './components/StatusBar';
import { ToastBar, type ToastItem } from './components/ToastBar';
import { TopBar } from './components/TopBar';
import { TopicPlaceholder } from './components/TopicPlaceholder';
import { FilesPane } from './panes/files/FilesPane';
import { GitPane } from './panes/git/GitPane';
import { StepsPane } from './panes/steps/StepsPane';
import type { HostBridge } from './host/types';
import type { ProjectsMgrTransport } from './transport/types';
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

  const toastIdRef = useRef(1);
  const saveTimerRef = useRef<number | null>(null);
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
        setOverviewOpen(Boolean(boot.startup.overview));
        setLastUpdatedAt(Date.now());
        setLoading(false);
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

  // 桌面全量档基础快捷键（Ctrl+B 折叠侧栏）
  useEffect(() => {
    if (hostBridge.shortcutProfile !== 'desktop_full') return;
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
        e.preventDefault();
        persistUiPatch({ sidebar_collapsed: !uiStateRef.current.sidebar_collapsed }, true);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [hostBridge.shortcutProfile, persistUiPatch]);

  const handleSelectProject = useCallback(
    (path: string) => {
      setOverviewOpen(false);
      persistUiPatch({ last_selected_project: path }, true);
      void transport
        .selectProject(path)
        .then((snap) => {
          setWorkspace(snap);
          setLastUpdatedAt(Date.now());
        })
        .catch((err) => {
          pushToast(`切换项目失败：${err instanceof Error ? err.message : String(err)}`, {
            tone: 'error',
          });
        });
    },
    [persistUiPatch, pushToast, transport],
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
        onToggleSidebar={() =>
          persistUiPatch({ sidebar_collapsed: !uiState.sidebar_collapsed }, true)
        }
        onSelectTopic={(topic) => {
          setOverviewOpen(false);
          persistUiPatch({ active_topic: topic }, true);
        }}
        onToggleOverview={() => setOverviewOpen((v) => !v)}
        onChangeTheme={handleChangeTheme}
        onRefreshAll={handleRefreshAll}
        onOpenAddModal={() => setAddModalOpen(true)}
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
            !fatalError &&
            !loading &&
            !overviewOpen &&
            activeProject &&
            (uiState.active_topic === 'git' ||
              uiState.active_topic === 'steps' ||
              uiState.active_topic === 'files')
              ? 'is-pane'
              : ''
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
          ) : !overviewOpen && activeProject && uiState.active_topic === 'steps' ? (
            <StepsPane
              projectPath={activeProject.path}
              transport={transport}
              projectChangeNonce={stepsRefreshNonce}
              onToast={pushToast}
            />
          ) : !overviewOpen && activeProject && uiState.active_topic === 'git' ? (
            <GitPane
              projectPath={activeProject.path}
              transport={transport}
              projectChangeNonce={gitRefreshNonce}
              onGitMutated={() => handleRefreshOne(activeProject.path)}
              onRefreshAllProjects={handleRefreshAll}
              onToast={pushToast}
            />
          ) : !overviewOpen && activeProject && uiState.active_topic === 'files' ? (
            <FilesPane
              projectPath={activeProject.path}
              transport={transport}
              projectChangeNonce={filesRefreshNonce}
              onFileSaved={() => handleRefreshOne(activeProject.path)}
              onToast={pushToast}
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

      <ToastBar toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
};
