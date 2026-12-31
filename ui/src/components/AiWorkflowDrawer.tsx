import React, { useEffect, useRef } from 'react';
import type { AiWorkflowKind } from '../types/ai';
import { usePresence, useRetainedValue } from '../utils/usePresence';

export interface ActiveWorkflowRunState {
  runId: string;
  kind: AiWorkflowKind | string;
  title: string;
  profileName: string;
  status: 'running' | 'succeeded' | 'failed' | 'cancelled';
  stage: string | null;
  output: string;
  error: string | null;
  elapsedMs: number | null;
}

interface AiWorkflowDrawerProps {
  run: ActiveWorkflowRunState | null;
  onCancel: (runId: string) => void;
  onClose: () => void;
  onRetry?: () => void;
  onApplyCommitMessage?: (rawText: string) => void;
}

export const AiWorkflowDrawer: React.FC<AiWorkflowDrawerProps> = ({
  run,
  onCancel,
  onClose,
  onRetry,
  onApplyCommitMessage,
}) => {
  const { mounted, dataState } = usePresence(Boolean(run), 165);
  const displayRun = useRetainedValue(run);
  const logRef = useRef<HTMLPreElement | null>(null);

  useEffect(() => {
    if (logRef.current) {
      logRef.current.scrollTop = logRef.current.scrollHeight;
    }
  }, [displayRun?.output, displayRun?.stage]);

  if (!mounted || !displayRun) return null;

  const statusBadge =
    displayRun.status === 'running'
      ? { cls: 'is-updatable', label: displayRun.stage || '执行中...' }
      : displayRun.status === 'succeeded'
        ? {
            cls: 'is-ready',
            label: displayRun.elapsedMs
              ? `已完成 (${(displayRun.elapsedMs / 1000).toFixed(1)}s)`
              : '已完成',
          }
        : displayRun.status === 'cancelled'
          ? { cls: 'is-customized', label: '已中止' }
          : { cls: 'is-missing', label: '失败' };

  return (
    <aside
      className="pm-wf-drawer"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      aria-label="AI 工作流执行面板"
    >
      <div className="pm-wf-head">
        <div className="pm-wf-title">
          <span>{displayRun.title}</span>
          <span className={`pm-ai-badge ${statusBadge.cls}`}>{statusBadge.label}</span>
        </div>
        <div className="pm-ai-actions-row">
          <span className="pm-ai-muted">{displayRun.profileName}</span>
          {displayRun.status === 'running' ? (
            <button
              type="button"
              className="pm-btn pm-btn-subtle"
              onClick={() => onCancel(displayRun.runId)}
            >
              中止执行
            </button>
          ) : (
            <button type="button" className="pm-btn pm-btn-subtle" onClick={onClose}>
              收起
            </button>
          )}
        </div>
      </div>

      <pre className="pm-wf-log" ref={logRef}>
        {displayRun.output ||
          (displayRun.error
            ? `执行失败：${displayRun.error}`
            : displayRun.status === 'running'
              ? '正在等待大模型流式返回...'
              : displayRun.status === 'cancelled'
                ? '已按指令中止进程树 / 断开流式连接。'
                : '（无输出正文）')}
      </pre>

      <div className="pm-wf-foot">
        <span className="pm-ai-muted">
          {displayRun.kind === 'git_commit_msg'
            ? '仅生成并回填提交框，绝不自动执行 git commit'
            : '安全隔离执行，输出与日志已自动脱敏'}
        </span>
        <div className="pm-ai-actions-row">
          {displayRun.kind === 'git_commit_msg' &&
            displayRun.status === 'succeeded' &&
            displayRun.output.trim() &&
            onApplyCommitMessage && (
              <button
                type="button"
                className="pm-btn"
                onClick={() => onApplyCommitMessage(displayRun.output)}
              >
                回填到提交框
              </button>
            )}
          {displayRun.status !== 'running' && displayRun.output.trim() && (
            <button
              type="button"
              className="pm-btn pm-btn-subtle"
              onClick={() => void navigator.clipboard?.writeText(displayRun.output)}
            >
              复制输出
            </button>
          )}
          {displayRun.status !== 'running' && onRetry && (
            <button type="button" className="pm-btn pm-btn-subtle" onClick={onRetry}>
              重试
            </button>
          )}
        </div>
      </div>
    </aside>
  );
};
