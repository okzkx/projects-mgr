import React from 'react';
import type { ProjectEntry, ProjectSummary, ThemeId } from '../types/workspace';

interface StatusBarProps {
  activeProject: ProjectEntry | null;
  activeSummary: ProjectSummary | null;
  totalProjects: number;
  themeId: ThemeId;
  hostKind: string;
  lastUpdatedAt: number | null;
  onOpenShortcuts?: () => void;
}

const THEME_LABELS: Record<ThemeId, string> = {
  light: '暖纸浅色',
  dark: '深色',
  warm_beige: '米黄羊皮纸',
};

function formatClock(tsMs: number | null): string {
  if (!tsMs) return '--:--:--';
  const d = new Date(tsMs);
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  const ss = String(d.getSeconds()).padStart(2, '0');
  return `${hh}:${mm}:${ss}`;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  activeProject,
  activeSummary,
  totalProjects,
  themeId,
  hostKind,
  lastUpdatedAt,
  onOpenShortcuts,
}) => {
  const dirty = activeSummary
    ? activeSummary.git.staged +
      activeSummary.git.unstaged +
      activeSummary.git.untracked +
      activeSummary.git.conflicts
    : 0;

  return (
    <footer className="pm-statusbar">
      <div className="pm-sb-left">
        <span className="pm-status-path pm-mono" title={activeProject?.path ?? ''}>
          {activeProject ? activeProject.path : '未选择项目'}
        </span>
        {activeSummary?.git.is_repo && (
          <span className="pm-mono">
            Git: {activeSummary.git.branch || 'HEAD'}
            {dirty > 0 ? ` · ${dirty} 处变更` : ' · 干净'}
          </span>
        )}
        {activeSummary?.steps.has_steps_dir && (
          <span className="pm-mono">
            步骤: {activeSummary.steps.completed_steps}/{activeSummary.steps.total_steps} 步 (
            {activeSummary.steps.completed_segments}/{activeSummary.steps.total_segments} 段)
          </span>
        )}
      </div>

      <div className="pm-sb-right pm-mono">
        {onOpenShortcuts && (
          <button
            type="button"
            className="pm-ai-attach-btn"
            style={{ padding: '0 6px', fontSize: 11, height: 18 }}
            onClick={onOpenShortcuts}
            title="打开全局快捷键速查表 (Ctrl+/)"
          >
            快捷键 Ctrl+/
          </button>
        )}
        <span className="pm-status-secondary">监控 {totalProjects} 项</span>
        <span className="pm-status-secondary">主题: {THEME_LABELS[themeId]}</span>
        <span>宿主: {hostKind}</span>
        <span className="pm-status-secondary">更新: {formatClock(lastUpdatedAt)}</span>
      </div>
    </footer>
  );
};
