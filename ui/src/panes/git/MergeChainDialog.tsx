import React, { useCallback, useEffect, useRef, useState } from 'react';
import type {
  GitMergeChainExecuteReq,
  GitMergeChainPreviewDto,
  GitRepoOverviewDto,
} from '../../types/git';
import { usePresence, useRetainedValue } from '../../utils/usePresence';
import { IconBranch, IconMerge, IconX } from './GitIcons';

export interface MergeChainCutoff {
  hash?: string;
  shortHash: string;
  subject: string;
}

interface MergeChainDialogProps {
  open: boolean;
  repoPath: string;
  overview: GitRepoOverviewDto | null;
  initialCutoff: MergeChainCutoff | null;
  onClose: () => void;
  onPreview: (params: {
    source?: string;
    target?: string;
    cutoffCommit?: string;
  }) => Promise<GitMergeChainPreviewDto>;
  onExecute: (req: GitMergeChainExecuteReq) => Promise<void>;
}

export const MergeChainDialog: React.FC<MergeChainDialogProps> = ({
  open,
  repoPath,
  overview,
  initialCutoff,
  onClose,
  onPreview,
  onExecute,
}) => {
  const [target, setTarget] = useState('');
  const [useCutoff, setUseCutoff] = useState(Boolean(initialCutoff));
  const [mergeMode, setMergeMode] = useState<'no_ff' | 'ff'>('no_ff');
  const [deleteSource, setDeleteSource] = useState(true);
  const [pushTarget, setPushTarget] = useState(false);
  const [autoStashDirty, setAutoStashDirty] = useState(false);
  const [customTitle, setCustomTitle] = useState('');
  const [titleDirty, setTitleDirty] = useState(false);

  const [preview, setPreview] = useState<GitMergeChainPreviewDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const reqSeqRef = useRef(0);
  const activeCutoff = useCutoff ? initialCutoff : null;

  useEffect(() => {
    if (!open) return;
    setTarget('');
    setUseCutoff(Boolean(initialCutoff));
    setMergeMode('no_ff');
    setDeleteSource(true);
    setPushTarget(false);
    setAutoStashDirty(false);
    setCustomTitle('');
    setTitleDirty(false);
    setPreview(null);
    setError(null);
  }, [open, initialCutoff]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !running) onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose, running]);

  const fetchPreview = useCallback(async () => {
    if (!open || !overview) return;
    const seq = ++reqSeqRef.current;
    setLoading(true);
    setError(null);
    try {
      const data = await onPreview({
        source: overview.branch,
        target: target || undefined,
        cutoffCommit: activeCutoff?.hash || activeCutoff?.shortHash || undefined,
      });
      if (seq !== reqSeqRef.current) return;
      setPreview(data);
      if (!target && data.detectedBase) {
        setTarget(data.detectedBase);
      }
      if (!titleDirty) {
        setCustomTitle(data.defaultMergeTitle || '');
      }
    } catch (err) {
      if (seq !== reqSeqRef.current) return;
      setPreview(null);
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      if (seq === reqSeqRef.current) {
        setLoading(false);
      }
    }
  }, [activeCutoff?.hash, activeCutoff?.shortHash, onPreview, open, overview, target, titleDirty]);

  useEffect(() => {
    if (!open) return;
    void fetchPreview();
  }, [fetchPreview, open]);

  const { mounted, dataState } = usePresence(open && Boolean(overview), 155);
  const displayOverview = useRetainedValue(overview);
  if (!mounted || !displayOverview) return null;

  const effectiveSource = preview?.sourceBranch || displayOverview.branch;
  const effectiveTarget = target || preview?.detectedBase || '';
  const effectiveDeleteSource = Boolean(preview?.canDeleteSource && deleteSource);
  const effectivePushTarget = Boolean(preview?.pushRemote && pushTarget);
  const blockedByDirty = Boolean(preview?.hasDirtyWorktree && !autoStashDirty);

  const handleRunExecute = async () => {
    if (!preview || !preview.canExecute || !effectiveTarget || blockedByDirty || running) return;
    setRunning(true);
    setError(null);
    try {
      await onExecute({
        repoPath,
        sourceBranch: effectiveSource,
        targetBase: effectiveTarget,
        cutoffCommit: activeCutoff?.hash || activeCutoff?.shortHash || null,
        mergeMode,
        mergeMessage: customTitle.trim() || preview.defaultMergeTitle,
        deleteSourceBranch: effectiveDeleteSource,
        pushTarget: effectivePushTarget,
        autoStashDirty,
      });
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div
      className="mc-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      role="dialog"
      aria-modal="true"
      aria-label="Merge Chain 分支合并"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !running) onClose();
      }}
    >
      <div className="mc-card" data-state={dataState}>
        <div className="mc-header">
          <div className="mc-title-wrap">
            <IconMerge size={14} className="mc-title-icon" />
            <span className="mc-title">Merge Chain 合并分支</span>
            <span className="mc-subtitle">灯笼合并 (--no-ff) 与截止提交部分合入</span>
          </div>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            disabled={running}
            title="关闭 (Esc)"
          >
            <IconX size={13} />
          </button>
        </div>

        <div className="mc-body">
          <div className="mc-flow-row">
            <div className="mc-branch-box">
              <span className="mc-field-label">源分支</span>
              <div className="mc-branch-pill mono" title={effectiveSource}>
                <IconBranch size={11} />
                <span>{effectiveSource}</span>
              </div>
            </div>
            <span className="mc-arrow" aria-hidden="true">
              →
            </span>
            <div className="mc-branch-box">
              <span className="mc-field-label">目标基分支</span>
              {preview && preview.candidateBases.length > 0 ? (
                <select
                  className="mc-select mono"
                  value={effectiveTarget}
                  disabled={running}
                  onChange={(e) => {
                    setTarget(e.target.value);
                    setTitleDirty(false);
                  }}
                >
                  {preview.candidateBases.map((b) => (
                    <option key={b} value={b}>
                      {b}
                    </option>
                  ))}
                </select>
              ) : (
                <div className="mc-branch-pill is-empty mono">无可用目标分支</div>
              )}
            </div>
          </div>

          <div className="mc-cutoff-row">
            <span className="mc-field-label">截止提交</span>
            <div className="mc-cutoff-val">
              <span className="mc-sha-chip mono">
                {preview?.cutoffShort || activeCutoff?.shortHash || displayOverview.headHash}
              </span>
              <span
                className="mc-cutoff-subj"
                title={preview?.cutoffSubject || activeCutoff?.subject}
              >
                {preview?.cutoffSubject || activeCutoff?.subject || '当前分支 HEAD'}
              </span>
              {activeCutoff && (
                <button
                  type="button"
                  className="mini-btn"
                  disabled={running}
                  onClick={() => {
                    setUseCutoff(false);
                    setTitleDirty(false);
                  }}
                  title="改为合入当前分支 HEAD 为止的全部提交"
                >
                  改用 HEAD
                </button>
              )}
            </div>
          </div>

          {loading && !preview ? (
            <div className="mc-status-box is-muted">正在检测提交链与模拟冲突...</div>
          ) : preview ? (
            <>
              <div
                className={`mc-status-box ${
                  preview.potentialConflictFiles.length > 0
                    ? 'is-danger'
                    : preview.canExecute
                      ? 'is-ok'
                      : 'is-warn'
                }`}
              >
                {preview.canExecute ? (
                  <>
                    <strong>
                      {preview.potentialConflictFiles.length > 0
                        ? `检测到 ${preview.potentialConflictFiles.length} 个潜在冲突文件`
                        : preview.needsRebase
                          ? '需先变基对齐后合入'
                          : '同链就绪，可直接合并'}
                    </strong>
                    <span>
                      将合入 {preview.commitsToMerge.length} 笔提交到 {preview.detectedBase}
                      {preview.remainingCommits.length > 0
                        ? `；源分支剩余 ${preview.remainingCommits.length} 笔提交将自动变基到合并端点`
                        : effectiveDeleteSource
                          ? '；完成后安全删除源分支 (-d)'
                          : ''}
                      {effectivePushTarget
                        ? `，并安全推送至 ${preview.pushRemote}/${preview.detectedBase}`
                        : ''}
                    </span>
                  </>
                ) : (
                  <span>当前范围没有可合入的新提交</span>
                )}
              </div>

              {preview.warnings.length > 0 && (
                <div className="mc-status-box is-warn">
                  {preview.warnings.map((w, idx) => (
                    <span key={idx}>• {w}</span>
                  ))}
                </div>
              )}

              {preview.commitsToMerge.length > 0 && (
                <div className="mc-commits-box">
                  <div className="mc-commits-head">
                    <span>待合入提交 ({preview.commitsToMerge.length})</span>
                    <span className="mono muted">
                      {preview.detectedBase}..{preview.cutoffShort}
                    </span>
                  </div>
                  <div className="mc-commits-list">
                    {preview.commitsToMerge.map((c) => (
                      <div
                        key={c.hash}
                        className="mc-commit-item"
                        title={`${c.shortHash} ${c.subject}`}
                      >
                        <span className="mc-commit-sha mono">{c.shortHash}</span>
                        <span className="mc-commit-subj">{c.subject}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {preview.remainingCommits.length > 0 && (
                <div className="mc-commits-box">
                  <div className="mc-commits-head">
                    <span>保留在源分支的剩余提交 ({preview.remainingCommits.length})</span>
                    <span className="mono muted">将自动变基</span>
                  </div>
                  <div className="mc-commits-list">
                    {preview.remainingCommits.map((c) => (
                      <div
                        key={c.hash}
                        className="mc-commit-item"
                        title={`${c.shortHash} ${c.subject}`}
                      >
                        <span className="mc-commit-sha mono">{c.shortHash}</span>
                        <span className="mc-commit-subj">{c.subject}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {mergeMode === 'no_ff' && preview.commitsToMerge.length > 0 && (
                <div className="mc-field-col">
                  <label className="mc-field-label" htmlFor="mc-title-input">
                    合并提交标题
                  </label>
                  <input
                    id="mc-title-input"
                    type="text"
                    className="text-input"
                    value={customTitle}
                    disabled={running}
                    onChange={(e) => {
                      setTitleDirty(true);
                      setCustomTitle(e.target.value);
                    }}
                    placeholder={preview.defaultMergeTitle}
                  />
                </div>
              )}

              <div className="mc-options">
                <div className="mc-mode-row">
                  <span className="mc-field-label">合并方式</span>
                  <div className="mini-segment" role="group" aria-label="合并方式">
                    <button
                      type="button"
                      className={mergeMode === 'no_ff' ? 'is-active' : ''}
                      disabled={running}
                      onClick={() => setMergeMode('no_ff')}
                    >
                      灯笼合并 (--no-ff)
                    </button>
                    <button
                      type="button"
                      className={mergeMode === 'ff' ? 'is-active' : ''}
                      disabled={running}
                      onClick={() => setMergeMode('ff')}
                    >
                      快进合并 (--ff)
                    </button>
                  </div>
                </div>

                {preview.hasDirtyWorktree && (
                  <label className="mc-check-row">
                    <input
                      type="checkbox"
                      checked={autoStashDirty}
                      disabled={running}
                      onChange={(e) => setAutoStashDirty(e.target.checked)}
                    />
                    <span>自动暂存当前未提交改动并在合并完成后恢复</span>
                  </label>
                )}

                {preview.canDeleteSource && (
                  <label className="mc-check-row">
                    <input
                      type="checkbox"
                      checked={deleteSource}
                      disabled={running}
                      onChange={(e) => setDeleteSource(e.target.checked)}
                    />
                    <span>
                      合并后安全删除源分支 (-d)
                      <code className="mc-inline-code">{preview.sourceBranch}</code>
                    </span>
                  </label>
                )}

                <label className="mc-check-row">
                  <input
                    type="checkbox"
                    checked={effectivePushTarget}
                    disabled={running || !preview.pushRemote}
                    onChange={(e) => setPushTarget(e.target.checked)}
                  />
                  <span>
                    合并后安全推送目标分支
                    {preview.pushRemote ? (
                      <code className="mc-inline-code">
                        {preview.pushRemote}/{preview.detectedBase}
                      </code>
                    ) : (
                      <span className="muted">（当前仓库无远端）</span>
                    )}
                  </span>
                </label>
              </div>
            </>
          ) : null}

          {error && <div className="mc-error-box">{error}</div>}
        </div>

        <div className="mc-footer">
          <button type="button" className="btn" disabled={running} onClick={onClose}>
            取消
          </button>
          <button
            type="button"
            className="btn mc-exec-btn"
            disabled={running || loading || !preview?.canExecute || blockedByDirty}
            onClick={() => void handleRunExecute()}
          >
            <IconMerge size={12} />
            <span>{running ? '正在执行合并...' : '执行合并'}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
