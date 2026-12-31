import React, { useEffect, useMemo, useRef, useState } from 'react';
import { copyTextToClipboard } from '../../components/ContextMenu';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { ChatContextChipInput } from '../../types/ai';
import type {
  StepsDocKindKey,
  StepsDocRefDto,
  StepsSegmentDto,
  StepsStepDto,
} from '../../types/steps';
import { DocReader } from './DocReader';
import { renderInlineMarkdownSafe, renderMarkdownSafe } from './markdown';
import {
  IconBook,
  IconBranch,
  IconCheck,
  IconChevronRight,
  IconCommit,
  IconCopy,
  IconExternal,
  IconFile,
  IconMerge,
  IconPlay,
  IconSparkle,
} from './StepsIcons';

interface StepDetailViewProps {
  repoPath: string;
  transport: ProjectsMgrTransport;
  docRefreshNonce: number;
  step: StepsStepDto;
  expandedSegId: string | null;
  nextSegmentId: string | null;
  onToggleSegment: (segId: string) => void;
  onOpenDoc: (relPath: string) => void;
  onOpenInFiles?: (relPath: string, openInSplit: boolean) => void;
  onJumpToGitBranch?: (branchName: string) => void;
  onJumpToGitCommit?: (oid: string) => void;
  onRunStepWorkflow?: (kind: 'step_work' | 'step_finish', targetId: string, title: string) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  onToast?: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

const DOC_GROUP_META: Array<{ key: StepsDocKindKey; label: string; badge: string }> = [
  { key: 'plan', label: '施工计划与拆解', badge: '计划' },
  { key: 'research', label: '技术调研与诊断审计', badge: '调研' },
  { key: 'design', label: '原理与架构说明', badge: '原理' },
  { key: 'report', label: '验收复核与压测报告', badge: '复盘' },
];

function stripCommitScopePrefix(subject: string): string {
  return subject.replace(/^[a-zA-Z][a-zA-Z0-9_-]*(?:\([^)]+\))?!?\s*[:：]\s*/, '').trim();
}

function cleanRecordText(raw: string): string {
  return raw.trim().replace(/^`+|`+$/g, '').trim();
}

function isRedundantCommitRecord(record: string, commitShas: string[]): boolean {
  const cleaned = cleanRecordText(record);
  if (!cleaned) return true;
  if (/^(?:待施工|待提交|见提交|见\s*commit|[-—–]+)$/i.test(cleaned)) return true;
  const lower = cleaned.toLowerCase();
  if (commitShas.some((sha) => lower === sha.toLowerCase() || lower.includes(sha.slice(0, 7).toLowerCase()))) {
    return true;
  }
  return false;
}

const SegmentCard: React.FC<{
  seg: StepsSegmentDto;
  expanded: boolean;
  isNext: boolean;
  onToggle: () => void;
  onOpenDoc: (relPath: string) => void;
  onJumpToGitBranch?: (branchName: string) => void;
  onJumpToGitCommit?: (oid: string) => void;
  onRunStepWorkflow?: (kind: 'step_work' | 'step_finish', targetId: string, title: string) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  copiedSha: string | null;
  onCopySha: (sha: string) => void;
}> = ({
  seg,
  expanded,
  isNext,
  onToggle,
  onOpenDoc,
  onJumpToGitBranch,
  onJumpToGitCommit,
  onRunStepWorkflow,
  onAttachAiContext,
  copiedSha,
  onCopySha,
}) => {
  const [expandedTaskCommits, setExpandedTaskCommits] = useState<Record<string, boolean>>({});
  const [extraPlanOpen, setExtraPlanOpen] = useState(false);

  const toggleTaskCommit = (taskKey: string) => {
    setExpandedTaskCommits((prev) => ({ ...prev, [taskKey]: !prev[taskKey] }));
  };

  const summaryHtml = useMemo(
    () => (seg.summary ? renderInlineMarkdownSafe(seg.summary) : ''),
    [seg.summary],
  );
  const planMdHtml = useMemo(
    () => (seg.planMd.trim() ? renderMarkdownSafe(seg.planMd).html : ''),
    [seg.planMd],
  );
  const resultSummaryText = (seg.resultSummary || '').trim();
  const resultMdTrimmed = seg.resultMd.trim();
  const resultDisplayHtml = useMemo(() => {
    if (resultSummaryText) return renderInlineMarkdownSafe(resultSummaryText);
    if (resultMdTrimmed) return renderMarkdownSafe(resultMdTrimmed).html;
    return '';
  }, [resultSummaryText, resultMdTrimmed]);

  const hasExtraPlanDetail =
    Boolean(seg.planMd.trim()) &&
    seg.planMd.trim().replace(/\s+/g, '') !== seg.summary.trim().replace(/\s+/g, '');

  const extraDocs = useMemo(
    () => seg.docs.filter((d) => d.relPath !== seg.planDocPath && d.relPath !== seg.readmeRelPath),
    [seg.docs, seg.planDocPath, seg.readmeRelPath],
  );

  const showGitBar = Boolean(seg.git?.branchName || seg.git?.mergedShortOid);

  return (
    <div
      className={`seg-card seg-status-${seg.status} ${expanded ? 'is-expanded' : ''} ${
        isNext ? 'is-highlighted' : ''
      }`}
    >
      <button type="button" className="seg-card-head" onClick={onToggle}>
        <span className={`seg-expand-icon pm-rotate-chevron ${expanded ? 'is-open' : ''}`}>
          <IconChevronRight size={13} />
        </span>
        <span className="seg-id mono">{seg.id}</span>
        <span className="seg-name" title={seg.title}>
          {seg.title}
        </span>

        {seg.git?.branchName && (
          <span
            role="button"
            tabIndex={0}
            className={`seg-git-mini mono ${seg.git.isCurrent ? 'is-current' : ''}`}
            onClick={(e) => {
              e.stopPropagation();
              onJumpToGitBranch?.(seg.git!.branchName!);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.stopPropagation();
                onJumpToGitBranch?.(seg.git!.branchName!);
              }
            }}
            title={`点击跳至 Git 历史筛选分支：${seg.git.branchName}`}
          >
            <IconBranch size={10} />
            <span>{seg.git.branchName}</span>
          </span>
        )}
        {!seg.git?.branchName && seg.git?.mergedShortOid && (
          <span
            role="button"
            tabIndex={0}
            className="seg-git-mini is-merge mono"
            onClick={(e) => {
              e.stopPropagation();
              onJumpToGitCommit?.(seg.git!.mergedShortOid!);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.stopPropagation();
                onJumpToGitCommit?.(seg.git!.mergedShortOid!);
              }
            }}
            title={`已合入：${seg.git.mergedSubject || seg.git.mergedShortOid}`}
          >
            <IconMerge size={10} />
            <span>{seg.git.mergedShortOid.slice(0, 7)}</span>
          </span>
        )}

        <span className={`seg-badge seg-badge-${seg.status}`}>{seg.statusLabel}</span>
      </button>

      {seg.summary && (
        <div
          className="pm-grid-collapse"
          data-open={!expanded ? 'true' : 'false'}
          aria-hidden={expanded || undefined}
        >
          <div className="pm-grid-collapse-inner">
            <div
              className="seg-preview-summary"
              dangerouslySetInnerHTML={{ __html: summaryHtml }}
            />
          </div>
        </div>
      )}

      <div
        className="pm-grid-collapse"
        data-open={expanded ? 'true' : 'false'}
        aria-hidden={!expanded || undefined}
      >
        <div className="pm-grid-collapse-inner">
          <div className="seg-body">
          {/* Optional Git Trace Bar */}
          {showGitBar && seg.git && (
            <div
              className={`seg-git-bar ${
                seg.git.isCurrent
                  ? 'is-current-branch'
                  : seg.git.mergedShortOid
                    ? 'is-merged-chain'
                    : ''
              }`}
            >
              <div className="seg-git-row">
                <div className="seg-git-left">
                  {seg.git.branchName && (
                    <button
                      type="button"
                      className={`git-branch-pill is-clickable mono ${
                        seg.git.isCurrent ? 'is-current' : 'is-active'
                      }`}
                      onClick={() => onJumpToGitBranch?.(seg.git!.branchName!)}
                      title={`在 Git 管理中查看分支 ${seg.git.branchName}`}
                    >
                      <IconBranch size={11} />
                      <span>{seg.git.branchName}</span>
                    </button>
                  )}
                  {seg.git.isCurrent && <span className="git-state-tag is-current">当前分支</span>}
                  {seg.git.ahead > 0 && (
                    <span className="git-ahead-tag mono">+{seg.git.ahead} 提交</span>
                  )}
                  {seg.git.mergedShortOid && (
                    <>
                      <button
                        type="button"
                        className="git-merge-pill mono"
                        onClick={() => onJumpToGitCommit?.(seg.git!.mergedShortOid!)}
                        title={`点击跳至 Git 查看合入提交 ${seg.git.mergedShortOid}`}
                      >
                        <IconMerge size={11} />
                        <span>已合入 · {seg.git.mergedShortOid.slice(0, 7)}</span>
                      </button>
                      <button
                        type="button"
                        className={`git-copy-mini-btn ${
                          copiedSha === seg.git.mergedShortOid ? 'pm-action-succeeded' : ''
                        }`}
                        title={
                          copiedSha === seg.git.mergedShortOid
                            ? '已复制提交号'
                            : `复制合入提交 SHA：${seg.git.mergedShortOid}`
                        }
                        onClick={() => onCopySha(seg.git!.mergedShortOid!)}
                      >
                        {copiedSha === seg.git.mergedShortOid ? (
                          <IconCheck size={10} />
                        ) : (
                          <IconCopy size={10} />
                        )}
                      </button>
                    </>
                  )}
                </div>
              </div>
              {seg.git.mergedSubject && (
                <div className="seg-merge-subject" title={seg.git.mergedSubject}>
                  {seg.git.mergedSubject}
                </div>
              )}
            </div>
          )}

          {/* Plan Summary (NEVER blank!) */}
          {(seg.summary || seg.planMd.trim()) && (
            <div className="seg-kv">
              <span className="seg-kv-label">计划</span>
              {seg.summary ? (
                <p
                  className="seg-kv-text inline-md"
                  dangerouslySetInnerHTML={{ __html: summaryHtml }}
                />
              ) : (
                <div
                  className="seg-kv-md md-body md-compact"
                  dangerouslySetInnerHTML={{ __html: planMdHtml }}
                />
              )}
              {hasExtraPlanDetail && (
                <>
                  <div
                    className="pm-grid-collapse"
                    data-open={extraPlanOpen ? 'true' : 'false'}
                    aria-hidden={!extraPlanOpen || undefined}
                  >
                    <div className="pm-grid-collapse-inner">
                      <div
                        className="seg-kv-extra md-body md-compact"
                        dangerouslySetInnerHTML={{ __html: planMdHtml }}
                      />
                    </div>
                  </div>
                  <button
                    type="button"
                    className="seg-kv-more-btn"
                    onClick={() => setExtraPlanOpen((v) => !v)}
                  >
                    {extraPlanOpen ? '收起详细计划' : '展开完整计划正文'}
                  </button>
                </>
              )}
            </div>
          )}

          {/* Result Summary (Always visible; fallback to 尚未开工 so inline segments are NEVER blank) */}
          <div className="seg-kv">
            <span className="seg-kv-label">结果</span>
            {resultSummaryText ? (
              <p
                className="seg-kv-text inline-md"
                dangerouslySetInnerHTML={{ __html: resultDisplayHtml }}
              />
            ) : resultMdTrimmed ? (
              <div
                className="seg-kv-md md-body md-compact"
                dangerouslySetInnerHTML={{ __html: resultDisplayHtml }}
              />
            ) : (
              <p className="seg-kv-text is-muted">尚未开工</p>
            )}
          </div>

          {/* Quick Actions Row */}
          <div className="seg-actions">
            {seg.planDocPath && (
              <button
                type="button"
                className="chip-action chip-plan"
                onClick={() => onOpenDoc(seg.planDocPath!)}
              >
                <IconBook size={12} />
                <span>施工计划</span>
              </button>
            )}
            {seg.readmeRelPath && (
              <button
                type="button"
                className="chip-action"
                onClick={() => onOpenDoc(seg.readmeRelPath!)}
              >
                <IconFile size={12} />
                <span>段 README</span>
              </button>
            )}
            {onAttachAiContext && (
              <button
                type="button"
                className="chip-action"
                onClick={() =>
                  onAttachAiContext({
                    id: `step:${seg.id}`,
                    kind: 'step_segment',
                    label: `${seg.id} ${seg.title}`,
                    detail: seg.statusLabel,
                    content: [
                      `分段 ${seg.id}：${seg.title}（${seg.statusLabel}）`,
                      seg.summary ? `概要：${seg.summary}` : '',
                      seg.planMd ? `\n计划：\n${seg.planMd}` : '',
                      seg.resultMd ? `\n结果：\n${seg.resultMd}` : '',
                    ]
                      .filter(Boolean)
                      .join('\n'),
                  })
                }
                title="将本分段计划与结果带入 AI 上下文对话"
              >
                <IconSparkle size={11} />
                <span>+ AI</span>
              </button>
            )}
            {onRunStepWorkflow && seg.status !== 'completed' && (
              <>
                <button
                  type="button"
                  className="chip-action chip-run"
                  onClick={() => onRunStepWorkflow('step_work', seg.id, seg.title)}
                  title={`通过 AI 启动 /step-work ${seg.id}`}
                >
                  <IconPlay size={10} />
                  <span>AI 施工</span>
                </button>
                <button
                  type="button"
                  className="chip-action"
                  onClick={() => onRunStepWorkflow('step_finish', seg.id, seg.title)}
                  title={`通过 AI 收官合并 /step-finish ${seg.id}`}
                >
                  <IconMerge size={11} />
                  <span>AI 收官</span>
                </button>
              </>
            )}
          </div>

          {/* Full-width N.M.K Task Rows (1:1 agy-steps, zero raw backticks, zero duplicate SHAs) */}
          {seg.tasks.length > 0 && (
            <div className="seg-tasks">
              <div className="seg-sub-label">任务与提交记录（{seg.tasks.length}）</div>
              <div className="task-list">
                {seg.tasks.map((t) => {
                  const commits = t.commits || [];
                  const primaryCommit = commits.length > 0 ? commits[commits.length - 1] : null;
                  const extraCommits = commits.length > 1 ? commits.length - 1 : 0;
                  const taskKey = `${seg.id}:${t.id}`;
                  const isCommitOpen = Boolean(expandedTaskCommits[taskKey]);
                  const hasDocResult = Boolean(
                    t.result && t.result.trim() && t.result.trim() !== '尚未开工',
                  );
                  const commitResultFallback =
                    !hasDocResult && primaryCommit
                      ? stripCommitScopePrefix(primaryCommit.subject)
                      : '';
                  const commitShas = commits.map((c) => c.shortOid);
                  const showRecordTag =
                    Boolean(t.record.trim()) &&
                    !isRedundantCommitRecord(t.record, commitShas);
                  const showPendingTag =
                    !primaryCommit && !showRecordTag && !hasDocResult && seg.status !== 'completed';
                  const commitTooltip = primaryCommit
                    ? `${commits.map((c) => `${c.shortOid} ${c.subject}`).join('\n')}\n点击展开/收起完整 Git 提交正文`
                    : '';

                  return (
                    <div
                      key={t.id}
                      className={`task-row ${primaryCommit ? 'has-commit' : ''} ${
                        isCommitOpen ? 'is-commit-open' : ''
                      }`}
                    >
                      <div className="task-row-head">
                        <span className="task-id mono">{t.id}</span>
                        <div className="task-content">
                          <div
                            className="task-plan inline-md"
                            dangerouslySetInnerHTML={{
                              __html: renderInlineMarkdownSafe(t.plan || '—'),
                            }}
                          />
                          {hasDocResult ? (
                            <div
                              className="task-result inline-md"
                              dangerouslySetInnerHTML={{
                                __html: renderInlineMarkdownSafe(t.result),
                              }}
                            />
                          ) : commitResultFallback ? (
                            <div className="task-result task-result-commit">
                              {commitResultFallback}
                            </div>
                          ) : null}
                        </div>

                        <div className="task-row-right">
                          {primaryCommit ? (
                            <div className="task-commit-actions">
                              <button
                                type="button"
                                className={`task-commit-chip is-committed is-merged mono ${
                                  isCommitOpen ? 'is-open' : ''
                                }`}
                                title={commitTooltip}
                                onClick={() => toggleTaskCommit(taskKey)}
                              >
                                <IconCommit size={10} />
                                <span>
                                  {primaryCommit.shortOid.slice(0, 7)}
                                  {extraCommits > 0 ? ` +${extraCommits}` : ''}
                                </span>
                                <span
                                  className={`pm-rotate-chevron ${isCommitOpen ? 'is-open' : ''}`}
                                >
                                  <IconChevronRight size={10} />
                                </span>
                              </button>
                              {onJumpToGitCommit && (
                                <button
                                  type="button"
                                  className="task-git-jump-btn"
                                  title={`在 Git 管理中查看 ${t.id} 提交 ${primaryCommit.shortOid.slice(0, 7)} 的 Diff`}
                                  onClick={() => onJumpToGitCommit(primaryCommit.oid)}
                                >
                                  <IconBranch size={10} />
                                </button>
                              )}
                            </div>
                          ) : showRecordTag ? (
                            <span
                              className="task-pending-tag"
                              title={cleanRecordText(t.record)}
                            >
                              {cleanRecordText(t.record)}
                            </span>
                          ) : showPendingTag ? (
                            <span className="task-pending-tag">待施工</span>
                          ) : null}
                        </div>
                      </div>

                      {commits.length > 0 && (
                        <div
                          className="pm-grid-collapse"
                          data-open={isCommitOpen ? 'true' : 'false'}
                          aria-hidden={!isCommitOpen || undefined}
                        >
                          <div className="pm-grid-collapse-inner">
                            <div className="task-commit-drawer">
                              {commits.map((c) => (
                                <div key={c.oid} className="commit-msg-card">
                                  <div className="commit-msg-head">
                                    <button
                                      type="button"
                                      className="commit-msg-sha is-clickable mono"
                                      title={`在 Git 管理中查看提交 ${c.shortOid} 的改动与 Diff`}
                                      onClick={() =>
                                        onJumpToGitCommit
                                          ? onJumpToGitCommit(c.oid)
                                          : onCopySha(c.shortOid)
                                      }
                                    >
                                      {c.shortOid.slice(0, 7)}
                                    </button>
                                    <span className="commit-msg-subject" title={c.subject}>
                                      {c.subject}
                                    </span>
                                    {c.dateShort && (
                                      <span className="commit-msg-time muted-tiny mono">
                                        {c.dateShort}
                                      </span>
                                    )}
                                    {onJumpToGitCommit && (
                                      <button
                                        type="button"
                                        className="commit-msg-git-btn"
                                        onClick={() => onJumpToGitCommit(c.oid)}
                                      >
                                        看 Diff →
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      className={`git-copy-mini-btn ${
                                        copiedSha === c.shortOid ? 'pm-action-succeeded' : ''
                                      }`}
                                      title={
                                        copiedSha === c.shortOid
                                          ? '已复制提交号'
                                          : `复制提交 ${c.shortOid}`
                                      }
                                      onClick={() => onCopySha(c.shortOid)}
                                    >
                                      {copiedSha === c.shortOid ? (
                                        <IconCheck size={10} />
                                      ) : (
                                        <IconCopy size={10} />
                                      )}
                                    </button>
                                  </div>
                                  {c.body && c.body.trim() ? (
                                    <div
                                      className="commit-msg-body md-body md-compact"
                                      dangerouslySetInnerHTML={{
                                        __html: renderMarkdownSafe(c.body).html,
                                      }}
                                    />
                                  ) : (
                                    <div className="commit-msg-empty">仅单行提交标题（无正文说明）</div>
                                  )}
                                </div>
                              ))}
                            </div>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {/* Extra Docs Chips */}
          {extraDocs.length > 0 && (
            <div className="seg-docs">
              <div className="seg-doc-chips">
                {extraDocs.map((d) => (
                  <button
                    key={d.relPath}
                    type="button"
                    className={`doc-chip cat-${d.kind}`}
                    onClick={() => onOpenDoc(d.relPath)}
                    title={d.relPath}
                  >
                    <IconFile size={11} />
                    <span>{d.title}</span>
                  </button>
                ))}
              </div>
            </div>
          )}
          </div>
        </div>
      </div>
    </div>
  );
};

export const StepDetailView: React.FC<StepDetailViewProps> = ({
  repoPath,
  transport,
  docRefreshNonce,
  step,
  expandedSegId,
  nextSegmentId,
  onToggleSegment,
  onOpenDoc,
  onOpenInFiles,
  onJumpToGitBranch,
  onJumpToGitCommit,
  onRunStepWorkflow,
  onAttachAiContext,
  onToast,
}) => {
  const [subTab, setSubTab] = useState<'overview' | 'docs' | 'readme'>('overview');
  const [segFilter, setSegFilter] = useState<'all' | 'pending' | 'done'>('all');
  const [proseTab, setProseTab] = useState<'plan' | 'result'>(
    step.status === 'completed' && step.resultMd.trim() ? 'result' : 'plan',
  );
  const [proseExpanded, setProseExpanded] = useState(false);
  const [copiedSha, setCopiedSha] = useState<string | null>(null);
  const copiedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    setSubTab('overview');
    setSegFilter('all');
    setProseExpanded(false);
    setProseTab(step.status === 'completed' && step.resultMd.trim() ? 'result' : 'plan');
  }, [step.id, step.status, step.resultMd]);

  const allDocs = useMemo(() => {
    const out: StepsDocRefDto[] = [...step.docs];
    for (const seg of step.segments) {
      for (const d of seg.docs) {
        if (!out.some((x) => x.relPath === d.relPath)) {
          out.push(d);
        }
      }
    }
    return out;
  }, [step]);

  const docsByGroup = useMemo(
    () =>
      DOC_GROUP_META.map((meta) => ({
        ...meta,
        items: allDocs.filter((d) => d.kind === meta.key),
      })).filter((g) => g.items.length > 0),
    [allDocs],
  );

  const pendingCount = useMemo(
    () => step.segments.filter((s) => s.status !== 'completed' && s.status !== 'skipped').length,
    [step.segments],
  );

  const filteredSegments = useMemo(() => {
    if (segFilter === 'all') return step.segments;
    if (segFilter === 'pending') {
      return step.segments.filter((s) => s.status !== 'completed' && s.status !== 'skipped');
    }
    return step.segments.filter((s) => s.status === 'completed');
  }, [segFilter, step.segments]);

  const planHtml = useMemo(
    () => (step.planMd.trim() ? renderMarkdownSafe(step.planMd).html : ''),
    [step.planMd],
  );
  const resultHtml = useMemo(
    () => (step.resultMd.trim() ? renderMarkdownSafe(step.resultMd).html : ''),
    [step.resultMd],
  );

  const handleCopySha = (sha: string) => {
    void copyTextToClipboard(sha).then((ok) => {
      if (!ok) return;
      setCopiedSha(sha);
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
      copiedTimerRef.current = window.setTimeout(() => {
        copiedTimerRef.current = null;
        setCopiedSha(null);
      }, 1350);
      onToast?.(`已复制提交号 ${sha}`);
    });
  };

  return (
    <div className="step-detail">
      <header className="detail-header">
        <div className="detail-header-top">
          <span className="step-num-lg mono">{String(step.id).padStart(2, '0')}</span>
          <div className="detail-title-wrap">
            <div className="detail-title-line">
              <h2 className="detail-title">{step.title}</h2>
              {step.milestone && <span className="milestone-badge mono">{step.milestone}</span>}
            </div>
            <div className="detail-meta-line">
              <span className={`status-badge badge-${step.status}`}>{step.statusLabel}</span>
              <span className="mono muted-tiny">
                {step.completedSegments}/{step.totalSegments} 段已完成
              </span>
              {step.updatedAt && <span className="mono muted-tiny">更新 {step.updatedAt}</span>}
            </div>
          </div>

          <div className="detail-header-actions">
            {onAttachAiContext && (
              <button
                type="button"
                className="detail-icon-btn"
                title="附带当前步骤摘要到 AI 对话"
                onClick={() =>
                  onAttachAiContext({
                    id: `step-main:${step.id}`,
                    kind: 'step_segment',
                    label: `步骤 ${step.id} ${step.title}`,
                    detail: `${step.completedSegments}/${step.totalSegments} 段`,
                    content: [
                      `步骤 ${step.id}：${step.title}（${step.statusLabel}）`,
                      step.planMd ? `\n目标：\n${step.planMd}` : '',
                      step.resultMd ? `\n结果：\n${step.resultMd}` : '',
                    ]
                      .filter(Boolean)
                      .join('\n'),
                  })
                }
              >
                <IconSparkle size={13} />
              </button>
            )}
            {step.planDocPath && (
              <button
                type="button"
                className="detail-icon-btn"
                title="阅读本步总纲施工计划"
                onClick={() => onOpenDoc(step.planDocPath!)}
              >
                <IconBook size={13} />
              </button>
            )}
            {step.readmeRelPath && onOpenInFiles && (
              <button
                type="button"
                className="detail-icon-btn"
                title="在文件专题打开步骤 README 源文件（Shift+点击分屏）"
                onClick={(e) => onOpenInFiles(step.readmeRelPath!, e.shiftKey)}
              >
                <IconExternal size={13} />
              </button>
            )}
          </div>
        </div>

        {/* 3 Sub-tabs: 概览与分段 | 计划与笔记 | 完整 README */}
        <div className="subtab-bar">
          <button
            type="button"
            className={`subtab-btn ${subTab === 'overview' ? 'is-active' : ''}`}
            onClick={() => setSubTab('overview')}
          >
            <span>概览与分段</span>
            <span className="pill-num mono">{step.segments.length}</span>
          </button>
          <button
            type="button"
            className={`subtab-btn ${subTab === 'docs' ? 'is-active' : ''}`}
            onClick={() => setSubTab('docs')}
          >
            <span>计划与笔记</span>
            <span className="pill-num mono">{allDocs.length}</span>
          </button>
          {step.readmeRelPath && (
            <button
              type="button"
              className={`subtab-btn ${subTab === 'readme' ? 'is-active' : ''}`}
              onClick={() => setSubTab('readme')}
            >
              <span>完整 README</span>
            </button>
          )}
        </div>
      </header>

      {subTab === 'readme' && step.readmeRelPath ? (
        <div className="step-readme-pane">
          <DocReader
            repoPath={repoPath}
            relPath={step.readmeRelPath}
            transport={transport}
            refreshNonce={docRefreshNonce}
            embedded
            onClose={() => setSubTab('overview')}
            onNavigateDoc={onOpenDoc}
            onOpenInFiles={onOpenInFiles}
          />
        </div>
      ) : (
        <div className="view-scroll detail-scroll">
          {subTab === 'overview' && (
            <>
              {/* Step-level Git Branch Bar */}
              {step.git && (step.git.branchName || step.git.mergedShortOid) && (
                <section
                  className={`seg-git-bar step-git-bar ${
                    step.git.isCurrent
                      ? 'is-current-branch'
                      : step.git.mergedShortOid
                        ? 'is-merged-chain'
                        : ''
                  }`}
                >
                  <div className="seg-git-row">
                    <div className="seg-git-left">
                      <span className="step-git-label">大步骤分支</span>
                      {step.git.branchName && (
                        <>
                          <button
                            type="button"
                            className={`git-branch-pill is-clickable mono ${
                              step.git.isCurrent ? 'is-current' : 'is-active'
                            }`}
                            onClick={() => onJumpToGitBranch?.(step.git!.branchName!)}
                          >
                            <IconBranch size={11} />
                            <span>{step.git.branchName}</span>
                          </button>
                          {step.git.isCurrent && (
                            <span className="git-state-tag is-current">当前分支</span>
                          )}
                          {(step.git.ahead > 0 || step.git.behind > 0) && (
                            <span className="git-ahead-tag mono">
                              ↑{step.git.ahead} ↓{step.git.behind}
                            </span>
                          )}
                        </>
                      )}
                      {step.git.mergedShortOid && (
                        <>
                          <button
                            type="button"
                            className="git-merge-pill mono"
                            onClick={() => onJumpToGitCommit?.(step.git!.mergedShortOid!)}
                          >
                            <IconMerge size={11} />
                            <span>已合入 · {step.git.mergedShortOid.slice(0, 7)}</span>
                          </button>
                          <button
                            type="button"
                            className={`git-copy-mini-btn ${
                              copiedSha === step.git.mergedShortOid ? 'pm-action-succeeded' : ''
                            }`}
                            title={
                              copiedSha === step.git.mergedShortOid
                                ? '已复制提交号'
                                : `复制合并提交 SHA：${step.git.mergedShortOid}`
                            }
                            onClick={() => handleCopySha(step.git!.mergedShortOid!)}
                          >
                            {copiedSha === step.git.mergedShortOid ? (
                              <IconCheck size={10} />
                            ) : (
                              <IconCopy size={10} />
                            )}
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                  {step.git.mergedSubject && (
                    <div className="seg-merge-subject" title={step.git.mergedSubject}>
                      {step.git.mergedSubject}
                    </div>
                  )}
                </section>
              )}

              {/* Plan vs Result Switcher Card (always expandable, never vertically crushed) */}
              {(planHtml || resultHtml) && (
                <section className="prose-switch-card">
                  <div className="prose-switch-head">
                    <button
                      type="button"
                      className={`prose-tab ${proseTab === 'plan' ? 'is-active' : ''}`}
                      onClick={() => setProseTab('plan')}
                    >
                      计划（目标 / 做法 / 红线）
                    </button>
                    <button
                      type="button"
                      className={`prose-tab ${proseTab === 'result' ? 'is-active' : ''}`}
                      onClick={() => setProseTab('result')}
                    >
                      结果（实测与现状）
                    </button>
                  </div>
                  <div
                    className={`md-body md-compact ${proseExpanded ? '' : 'is-clamped'}`}
                    dangerouslySetInnerHTML={{
                      __html: proseTab === 'plan' ? planHtml || '<p>暂无计划说明。</p>' : resultHtml || '<p>尚未开工。</p>',
                    }}
                  />
                  <button
                    type="button"
                    className="prose-expand-btn"
                    onClick={() => setProseExpanded((v) => !v)}
                  >
                    {proseExpanded ? '收起正文' : '展开全部计划 / 结果'}
                  </button>
                </section>
              )}

              {/* Segments Section */}
              <section className="detail-section">
                <div className="section-head-row">
                  <div className="section-head-left">
                    <h3 className="section-heading">施工分段</h3>
                    {step.status !== 'completed' && pendingCount > 0 && onRunStepWorkflow && (
                      <button
                        type="button"
                        className="step-start-btn"
                        title={`通过 AI 启动整步 /step-work ${step.id}`}
                        onClick={() => onRunStepWorkflow('step_work', String(step.id), step.title)}
                      >
                        <IconPlay size={10} />
                        <span>启动整步</span>
                      </button>
                    )}
                  </div>

                  <div className="mini-filter-row">
                    <button
                      type="button"
                      className={`mini-filter ${segFilter === 'all' ? 'is-active' : ''}`}
                      onClick={() => setSegFilter('all')}
                    >
                      全部 {step.segments.length}
                    </button>
                    {pendingCount > 0 && (
                      <button
                        type="button"
                        className={`mini-filter ${segFilter === 'pending' ? 'is-active' : ''}`}
                        onClick={() => setSegFilter('pending')}
                      >
                        未完 {pendingCount}
                      </button>
                    )}
                    <button
                      type="button"
                      className={`mini-filter ${segFilter === 'done' ? 'is-active' : ''}`}
                      onClick={() => setSegFilter('done')}
                    >
                      已收官 {step.completedSegments}
                    </button>
                  </div>
                </div>

                <div className="seg-list">
                  {filteredSegments.length === 0 ? (
                    <div className="steps-muted-box">
                      {step.segments.length === 0 ? '该大步骤尚未拆分子分段。' : '该筛选下无分段。'}
                    </div>
                  ) : (
                    filteredSegments.map((seg) => (
                      <SegmentCard
                        key={seg.id}
                        seg={seg}
                        expanded={expandedSegId === seg.id}
                        isNext={nextSegmentId === seg.id}
                        onToggle={() => onToggleSegment(seg.id)}
                        onOpenDoc={onOpenDoc}
                        onJumpToGitBranch={onJumpToGitBranch}
                        onJumpToGitCommit={onJumpToGitCommit}
                        onRunStepWorkflow={onRunStepWorkflow}
                        onAttachAiContext={onAttachAiContext}
                        copiedSha={copiedSha}
                        onCopySha={handleCopySha}
                      />
                    ))
                  )}
                </div>
              </section>
            </>
          )}

          {subTab === 'docs' && (
            <div className="docs-group-stack">
              {docsByGroup.length === 0 ? (
                <div className="steps-muted-box">本步骤暂无登记的计划或关联笔记。</div>
              ) : (
                docsByGroup.map((grp) => (
                  <section key={grp.key} className="doc-group-section">
                    <div className="doc-group-title">
                      <span className={`cat-dot cat-dot-${grp.key}`} />
                      <span>{grp.label}</span>
                      <span className="pill-num mono">{grp.items.length}</span>
                    </div>
                    <div className="doc-card-list">
                      {grp.items.map((doc) => (
                        <button
                          key={doc.relPath}
                          type="button"
                          className="doc-row-card"
                          onClick={() => onOpenDoc(doc.relPath)}
                        >
                          <span className={`doc-cat-pill cat-${doc.kind}`}>{grp.badge}</span>
                          <div className="doc-row-main">
                            <div className="doc-row-title">{doc.title}</div>
                            <div className="doc-row-path mono">
                              {doc.segmentId ? `[${doc.segmentId}] ` : ''}
                              {doc.relPath}
                            </div>
                          </div>
                          <IconChevronRight size={13} className="doc-row-arrow" />
                        </button>
                      ))}
                    </div>
                  </section>
                ))
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
