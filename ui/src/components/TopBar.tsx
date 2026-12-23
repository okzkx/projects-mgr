import React, { useEffect, useRef, useState } from 'react';
import {
  DEFAULT_UI_ZOOM,
  MAX_UI_ZOOM,
  MIN_UI_ZOOM,
  UI_ZOOM_PRESETS,
  UI_ZOOM_STEP,
  clampUiZoom,
  type ActiveTopic,
  type ProjectEntry,
  type ProjectSummary,
  type ThemeId,
} from '../types/workspace';
import {
  IconBranch,
  IconFiles,
  IconOverview,
  IconPlus,
  IconRefresh,
  IconSidebar,
  IconSteps,
  IconWinClose,
  IconWinMaximize,
  IconWinMinimize,
  IconWinRestore,
} from './Icons';

interface TopBarProps {
  sidebarCollapsed: boolean;
  activeProject: ProjectEntry | null;
  activeSummary: ProjectSummary | null;
  activeTopic: ActiveTopic;
  overviewOpen: boolean;
  themeId: ThemeId;
  refreshing: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
  splitOpen: boolean;
  onToggleSidebar: () => void;
  onGoBack: () => void;
  onGoForward: () => void;
  onToggleSplit: () => void;
  onSelectTopic: (topic: ActiveTopic) => void;
  onToggleOverview: () => void;
  showThemeSwitch?: boolean;
  onChangeTheme: (theme: ThemeId) => void;
  showZoomControl?: boolean;
  uiZoom?: number;
  onChangeZoom?: (zoom: number) => void;
  onRefreshAll: () => void;
  onOpenAddModal: () => void;
  onOpenPalette?: (mode: 'commands' | 'cross_search') => void;
  onOpenSettings?: (tab: 'ai' | 'skills') => void;
  showAiChatToggle?: boolean;
  chatDrawerOpen?: boolean;
  onToggleChatDrawer?: () => void;
  showWindowControls?: boolean;
  windowMaximized?: boolean;
  onMinimizeWindow?: () => void;
  onToggleMaximizeWindow?: () => void;
  onCloseWindow?: () => void;
}

const THEME_OPTIONS: { id: ThemeId; label: string }[] = [
  { id: 'light', label: '暖纸' },
  { id: 'dark', label: '深色' },
  { id: 'warm_beige', label: '羊皮纸' },
];

export const TopBar: React.FC<TopBarProps> = ({
  sidebarCollapsed,
  activeProject,
  activeSummary,
  activeTopic,
  overviewOpen,
  themeId,
  refreshing,
  canGoBack,
  canGoForward,
  splitOpen,
  onToggleSidebar,
  onGoBack,
  onGoForward,
  onToggleSplit,
  onSelectTopic,
  onToggleOverview,
  showThemeSwitch = true,
  onChangeTheme,
  showZoomControl = false,
  uiZoom = DEFAULT_UI_ZOOM,
  onChangeZoom,
  onRefreshAll,
  onOpenAddModal,
  onOpenPalette,
  onOpenSettings,
  showAiChatToggle = false,
  chatDrawerOpen = false,
  onToggleChatDrawer,
  showWindowControls = false,
  windowMaximized = false,
  onMinimizeWindow,
  onToggleMaximizeWindow,
  onCloseWindow,
}) => {
  const [zoomMenuOpen, setZoomMenuOpen] = useState(false);
  const zoomWrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!zoomMenuOpen) return;
    const onDown = (e: MouseEvent) => {
      if (zoomWrapRef.current && !zoomWrapRef.current.contains(e.target as Node)) {
        setZoomMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setZoomMenuOpen(false);
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [zoomMenuOpen]);

  const safeZoom = clampUiZoom(uiZoom);
  const zoomPercent = Math.round(safeZoom * 100);

  const dirtyCount = activeSummary
    ? activeSummary.git.staged +
      activeSummary.git.unstaged +
      activeSummary.git.untracked +
      activeSummary.git.conflicts
    : 0;

  const dragRegionOff = showWindowControls ? 'false' : undefined;

  return (
    <header
      className={`pm-topbar ${showWindowControls ? 'has-win-controls' : ''} ${
        activeProject ? 'has-active-project' : ''
      }`}
      data-tauri-drag-region={showWindowControls ? 'deep' : undefined}
    >
      <div className="pm-topbar-left">
        <button
          type="button"
          className={`pm-icon-btn ${!sidebarCollapsed ? 'is-active' : ''}`}
          onClick={onToggleSidebar}
          title={sidebarCollapsed ? '展开左侧项目栏 (Ctrl+B)' : '收起左侧项目栏 (Ctrl+B)'}
        >
          <IconSidebar size={14} />
        </button>

        <div className="pm-nav-btns">
          <button
            type="button"
            className="pm-icon-btn"
            disabled={!canGoBack}
            onClick={onGoBack}
            title="后退到上一个跨专题位置 (Alt+←)"
            aria-label="后退"
          >
            ←
          </button>
          <button
            type="button"
            className="pm-icon-btn"
            disabled={!canGoForward}
            onClick={onGoForward}
            title="前进到下一个跨专题位置 (Alt+→)"
            aria-label="前进"
          >
            →
          </button>
        </div>

        <span className="pm-brand">
          <span className="pm-brand-dot" />
          <span>projects-mgr</span>
        </span>

        {activeProject && (
          <>
            <span className="pm-crumb-sep">/</span>
            <div className="pm-active-crumb">
              <span className="pm-active-name" title={activeProject.path}>
                {activeProject.name}
              </span>
              {activeSummary?.git.is_repo && activeSummary.git.branch && (
                <span
                  className="pm-pill pm-mono pm-topbar-pill pm-topbar-pill-branch"
                  title="当前 Git 分支"
                >
                  <IconBranch size={11} />
                  {activeSummary.git.branch}
                </span>
              )}
              {dirtyCount > 0 && (
                <span
                  className="pm-pill is-dirty pm-mono pm-topbar-pill pm-topbar-pill-dirty"
                  title="未提交变更文件数"
                >
                  {dirtyCount} 改
                </span>
              )}
              {activeSummary?.steps.has_steps_dir && (
                <span
                  className="pm-pill is-accent pm-mono pm-topbar-pill pm-topbar-pill-steps"
                  title="开发步骤已完成段 / 总段数"
                >
                  {activeSummary.steps.completed_segments}/{activeSummary.steps.total_segments}段
                </span>
              )}
            </div>
          </>
        )}
      </div>

      <nav className="pm-topbar-center" aria-label="工作台专题切换">
        <div
          className="pm-topic-tabs"
          role="tablist"
          data-tauri-drag-region={dragRegionOff}
        >
          <button
            type="button"
            role="tab"
            aria-selected={!overviewOpen && activeTopic === 'steps'}
            className={`pm-topic-tab ${!overviewOpen && activeTopic === 'steps' ? 'is-active' : ''}`}
            onClick={() => onSelectTopic('steps')}
          >
            <IconSteps size={13} />
            <span className="pm-topic-tab-label" data-label="开发步骤">
              开发步骤
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={!overviewOpen && activeTopic === 'git'}
            className={`pm-topic-tab ${!overviewOpen && activeTopic === 'git' ? 'is-active' : ''}`}
            onClick={() => onSelectTopic('git')}
          >
            <IconBranch size={13} />
            <span className="pm-topic-tab-label" data-label="Git 管理">
              Git 管理
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={!overviewOpen && activeTopic === 'files'}
            className={`pm-topic-tab ${!overviewOpen && activeTopic === 'files' ? 'is-active' : ''}`}
            onClick={() => onSelectTopic('files')}
          >
            <IconFiles size={13} />
            <span className="pm-topic-tab-label" data-label="文件与预览">
              文件与预览
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={overviewOpen}
            className={`pm-topic-tab ${overviewOpen ? 'is-active' : ''}`}
            onClick={onToggleOverview}
          >
            <IconOverview size={13} />
            <span className="pm-topic-tab-label" data-label="总览">
              总览
            </span>
          </button>
        </div>
      </nav>

      <div className="pm-topbar-right">
        {onOpenPalette && (
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            onClick={() => onOpenPalette('cross_search')}
            title="跨专题聚合检索 (Ctrl+K) / 命令面板 (Ctrl+Shift+P)"
          >
            <span>检索 Ctrl+K</span>
          </button>
        )}

        <button
          type="button"
          className={`pm-btn pm-btn-subtle ${!overviewOpen && splitOpen ? 'is-active-pill' : ''}`}
          disabled={!activeProject || overviewOpen}
          onClick={onToggleSplit}
          title={
            !activeProject
              ? '请先选择一个项目后再开启分屏对照'
              : overviewOpen
                ? '总览视图下不可开启分屏对照，请先切换到项目专题'
                : '开启或关闭右侧文件分屏对照'
          }
        >
          <span>{!overviewOpen && splitOpen ? '关闭分屏' : '分屏对照'}</span>
        </button>

        {showZoomControl && onChangeZoom && (
          <div
            className="pm-zoom-wrap"
            ref={zoomWrapRef}
            data-tauri-drag-region={dragRegionOff}
          >
            <div className="pm-zoom-capsule" role="group" aria-label="界面缩放比例">
              <button
                type="button"
                className="pm-zoom-btn"
                disabled={safeZoom <= MIN_UI_ZOOM}
                onClick={() => onChangeZoom(clampUiZoom(safeZoom - UI_ZOOM_STEP))}
                title="缩小界面 (Ctrl+-)"
                aria-label="缩小界面"
              >
                −
              </button>
              <button
                type="button"
                className={`pm-zoom-val pm-mono ${zoomPercent !== 100 ? 'is-custom' : ''}`}
                onClick={() => setZoomMenuOpen((v) => !v)}
                onDoubleClick={() => {
                  onChangeZoom(DEFAULT_UI_ZOOM);
                  setZoomMenuOpen(false);
                }}
                title="点击选择缩放预设，双击或按 Ctrl+0 重置为 100%"
                aria-expanded={zoomMenuOpen}
                aria-haspopup="menu"
              >
                {zoomPercent}%
              </button>
              <button
                type="button"
                className="pm-zoom-btn"
                disabled={safeZoom >= MAX_UI_ZOOM}
                onClick={() => onChangeZoom(clampUiZoom(safeZoom + UI_ZOOM_STEP))}
                title="放大界面 (Ctrl+=)"
                aria-label="放大界面"
              >
                +
              </button>
            </div>

            {zoomMenuOpen && (
              <div className="pm-zoom-menu" role="menu" aria-label="界面缩放预设">
                <div className="pm-zoom-menu-head">原生缩放比例</div>
                {UI_ZOOM_PRESETS.map((preset) => {
                  const pct = Math.round(preset * 100);
                  const active = pct === zoomPercent;
                  return (
                    <button
                      key={pct}
                      type="button"
                      role="menuitemradio"
                      aria-checked={active}
                      className={`pm-zoom-opt pm-mono ${active ? 'is-active' : ''}`}
                      onClick={() => {
                        onChangeZoom(preset);
                        setZoomMenuOpen(false);
                      }}
                    >
                      <span>{pct}%{pct === 100 ? ' (默认)' : ''}</span>
                      {active && <span>✓</span>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {showThemeSwitch && (
          <div
            className="pm-theme-switch"
            role="radiogroup"
            aria-label="切换主题"
            data-tauri-drag-region={dragRegionOff}
          >
            {THEME_OPTIONS.map((opt) => (
              <button
                key={opt.id}
                type="button"
                role="radio"
                aria-checked={themeId === opt.id}
                className={`pm-theme-opt ${themeId === opt.id ? 'is-active' : ''}`}
                onClick={() => onChangeTheme(opt.id)}
              >
                {opt.label}
              </button>
            ))}
          </div>
        )}

        <button
          type="button"
          className="pm-icon-btn"
          onClick={onRefreshAll}
          disabled={refreshing}
          title="立即并发刷新全部项目状态"
        >
          <IconRefresh size={13} className={refreshing ? 'pm-spin' : undefined} />
        </button>

        {showAiChatToggle && onToggleChatDrawer && (
          <button
            type="button"
            className={`pm-btn pm-btn-subtle ${chatDrawerOpen ? 'is-active-pill' : ''}`}
            onClick={onToggleChatDrawer}
            title="展开或收起右侧上下文 AI 对话抽屉 (Ctrl+J)"
          >
            <span>AI 对话</span>
          </button>
        )}

        {onOpenSettings && (
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            onClick={() => onOpenSettings('skills')}
            title="打开模型 API 设置与 .agents 技能中心"
          >
            <span>技能 / 设置</span>
          </button>
        )}

        <button
          type="button"
          className="pm-btn"
          onClick={onOpenAddModal}
          title="添加本地项目"
        >
          <IconPlus size={12} />
          <span>添加项目</span>
        </button>
      </div>

      {showWindowControls && (
        <div
          className="pm-win-controls"
          role="group"
          aria-label="窗口控制"
          data-tauri-drag-region="false"
        >
          <button
            type="button"
            className="pm-win-btn"
            onClick={onMinimizeWindow}
            title="最小化"
            aria-label="最小化窗口"
          >
            <IconWinMinimize size={12} />
          </button>
          <button
            type="button"
            className="pm-win-btn"
            onClick={onToggleMaximizeWindow}
            title={windowMaximized ? '向下还原' : '最大化'}
            aria-label={windowMaximized ? '向下还原窗口' : '最大化窗口'}
          >
            {windowMaximized ? <IconWinRestore size={12} /> : <IconWinMaximize size={12} />}
          </button>
          <button
            type="button"
            className="pm-win-btn is-close"
            onClick={onCloseWindow}
            title="关闭"
            aria-label="关闭窗口"
          >
            <IconWinClose size={12} />
          </button>
        </div>
      )}
    </header>
  );
};
