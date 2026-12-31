import React, { useRef } from 'react';
import type { ActiveTopic, ProjectEntry, ProjectSummary } from '../types/workspace';
import { useSlidingIndicator } from '../utils/usePresence';
import {
  IconBranch,
  IconFiles,
  IconOverview,
  IconPlus,
  IconRefresh,
  IconSettings,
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
  onRefreshAll: () => void;
  onOpenAddModal: () => void;
  onOpenPalette?: (mode: 'commands' | 'cross_search') => void;
  onOpenSettings?: () => void;
  showAiChatToggle?: boolean;
  chatDrawerOpen?: boolean;
  onToggleChatDrawer?: () => void;
  showWindowControls?: boolean;
  windowMaximized?: boolean;
  onMinimizeWindow?: () => void;
  onToggleMaximizeWindow?: () => void;
  onCloseWindow?: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  sidebarCollapsed,
  activeProject,
  activeSummary,
  activeTopic,
  overviewOpen,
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
  const dirtyCount = activeSummary
    ? activeSummary.git.staged +
      activeSummary.git.unstaged +
      activeSummary.git.untracked +
      activeSummary.git.conflicts
    : 0;

  const dragRegionOff = showWindowControls ? 'false' : undefined;
  const tabsRef = useRef<HTMLDivElement | null>(null);
  const tabIndicator = useSlidingIndicator(tabsRef, '.pm-topic-tab.is-active', [
    activeTopic,
    overviewOpen,
  ]);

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
          <span>开发平台</span>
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
          ref={tabsRef}
          className={`pm-topic-tabs ${tabIndicator.visible ? 'has-indicator' : ''}`}
          role="tablist"
          data-tauri-drag-region={dragRegionOff}
        >
          {tabIndicator.visible && (
            <span
              className={`pm-tab-indicator ${tabIndicator.animated ? 'is-animated' : ''}`}
              style={{
                width: tabIndicator.width,
                transform: `translateX(${tabIndicator.left}px)`,
              }}
              aria-hidden="true"
            />
          )}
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

        <button
          type="button"
          className="pm-icon-btn"
          onClick={onRefreshAll}
          disabled={refreshing}
          title="立即并发刷新全部项目状态"
          aria-label="刷新全部项目"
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

        <button
          type="button"
          className="pm-btn"
          onClick={onOpenAddModal}
          title="添加本地项目或克隆 Git 仓库"
        >
          <IconPlus size={12} />
          <span>添加项目</span>
        </button>

        {onOpenSettings && (
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            onClick={onOpenSettings}
            title="打开设置中心：外观主题、原生缩放、平台设置、模型与技能 (Ctrl+,)"
            aria-label="打开设置中心"
          >
            <IconSettings size={13} />
            <span>设置</span>
          </button>
        )}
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
