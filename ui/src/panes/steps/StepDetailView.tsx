import React, { useMemo, useState } from 'react';
import type { ChatContextChipInput } from '../../types/ai';
import type { StepsSegmentDto, StepsStepDto } from '../../types/steps';
import { renderMarkdownSafe } from './markdown';
import {
  IconBook,
  IconBranch,
  IconChevronDown,
  IconChevronRight,
  IconCommit,
  IconNotes,
} from './StepsIcons';

interface StepDetailViewProps {
  step: StepsStepDto;
  expandedSegId: string | null;
  nextSegmentId: string | null;
  onToggleSegment: (segId: string) => void;
  onOpenDoc: (relPath: string) => void;
  onJumpToGitBranch?: (branchName: string) => void;
  onJumpToGitCommit?: (oid: string) => void;
  onRunStepWorkflow?: (kind: 'step_work' | 'step_finish', targetId: string, title: string) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
}

const CompactMarkdown: React.FC<{ markdown: string; clampable?: boolean }> = ({
  markdown,
  clampable = true,
}) => {
  const [expanded, setExpanded] = useState(false);
  const html = useMemo(() => renderMarkdownSafe(markdown).html, [markdown]);
  const isLong = clampable && markdown.length > 420;

  if (!markdown.trim()) {
    return <div className="md-compact-empty">暂无记录</div>;
  }

  return (
    <>
      <div
        className={`md-body md-compact ${isLong && !expanded ? 'is-clamped' : ''}`}
        dangerouslySetInnerHTML={{ __html: html }}
      />
      {isLong && (
        <button
          type="button"
          className="prose-expand-btn"
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded ? '收起全文' : '展开全部说明'}
        </button>
      )}
    </>
  );
};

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
}) => {
  const defaultTab = seg.status === 'completed' && seg.resultMd.trim() ? 'result' : 'plan';
  const [proseTab, setProseTab] = useState<'plan' | 'result'>(defaultTab);

  return (
    <div className={`seg-card ${isNext ? 'is-highlighted' : ''}`}>
      <button type="button" className="seg-card-head" onClick={onToggle}>
        <span className="seg-expand-icon">
          {expanded ? <IconChevronDown size={13} /> : <IconChevronRight size={13} />}
        </span>
        <span className="seg-id">{seg.id}</span>
        <span className="seg-name" title={seg.title}>
          {seg.title}
        </span>
        {seg.git?.branchName && (
          <span
            role="button"
            tabIndex={0}
            className={`git-readonly-pill is-link ${seg.git.isCurrent ? 'is-current' : ''}`}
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
        {seg.git?.mergedShortOid && (
          <span
            role="button"
            tabIndex={0}
            className="git-readonly-pill is-merged is-link"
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
            title={`点击跳至 Git 提交详情：${seg.git.mergedSubject || seg.git.mergedShortOid}`}
          >
            <IconCommit size={10} />
            <span>{seg.git.mergedShortOid}</span>
          </span>
        )}
        <span className={`seg-badge seg-badge-${seg.status}`}>{seg.statusLabel}</span>
      </button>

      {!expanded && seg.summary && <div className="seg-preview-summary">{seg.summary}</div>}

      {expanded && (
        <div className="seg-body">
          <div className="seg-action-bar">
            {seg.planDocPath && (
              <button
                type="button"
                className="btn-subtle-sm"
                onClick={() => onOpenDoc(seg.planDocPath!)}
              >
                <IconBook size={12} />
                <span>读本段施工计划</span>
              </button>
            )}
            {seg.readmeRelPath && (
              <button
                type="button"
                className="btn-subtle-sm"
                onClick={() => onOpenDoc(seg.readmeRelPath!)}
              >
                <IconNotes size={12} />
                <span>读本段 README</span>
              </button>
            )}
            {seg.docs
              .filter((d) => d.kind !== 'plan')
              .map((d) => (
                <button
                  key={d.relPath}
                  type="button"
                  className={`micro-chip chip-${d.kind}`}
                  onClick={() => onOpenDoc(d.relPath)}
                >
                  {d.kindLabel}：{d.title}
                </button>
              ))}
            {onAttachAiContext && (
              <button
                type="button"
                className="pm-ai-attach-btn"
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
                title="将本分段计划与结果一键带入 AI 上下文对话"
              >
                + AI
              </button>
            )}
            {onRunStepWorkflow && seg.status !== 'completed' && (
              <>
                <button
                  type="button"
                  className="pm-ai-attach-btn"
                  onClick={() => onRunStepWorkflow('step_work', seg.id, seg.title)}
                  title={`通过 AI 启动 /step-work ${seg.id}`}
                >
                  AI 施工 {seg.id}
                </button>
                <button
                  type="button"
                  className="pm-ai-attach-btn"
                  onClick={() => onRunStepWorkflow('step_finish', seg.id, seg.title)}
                  title={`通过 AI 收官合并 /step-finish ${seg.id}`}
                >
                  AI 收官
                </button>
              </>
            )}
          </div>

          {(seg.planMd.trim() || seg.resultMd.trim()) && (
            <div className="prose-switch-card">
              <div className="prose-switch-head">
                <button
                  type="button"
                  className={`prose-tab ${proseTab === 'plan' ? 'is-active' : ''}`}
                  onClick={() => setProseTab('plan')}
                >
                  计划要做什么
                </button>
                <button
                  type="button"
                  className={`prose-tab ${proseTab === 'result' ? 'is-active' : ''}`}
                  onClick={() => setProseTab('result')}
                >
                  实际落地结果
                </button>
              </div>
              <CompactMarkdown
                markdown={proseTab === 'plan' ? seg.planMd : seg.resultMd}
                clampable={false}
              />
            </div>
          )}

          {seg.tasks.length > 0 && (
            <div className="task-table-wrap">
              <table className="task-table">
                <thead>
                  <tr>
                    <th style={{ width: 62 }}>小步</th>
                    <th>计划怎么做</th>
                    <th>实际结果</th>
                    <th style={{ width: 148 }}>提交记录</th>
                  </tr>
                </thead>
                <tbody>
                  {seg.tasks.map((task) => (
                    <tr key={task.id}>
                      <td className="task-id-cell">{task.id}</td>
                      <td>{task.plan || '—'}</td>
                      <td>{task.result || '—'}</td>
                      <td>
                        <div className="task-record-cell">
                          {task.commits.length > 0 ? (
                            <div className="task-commit-pills">
                              {task.commits.map((c) => (
                                <button
                                  key={c.oid}
                                  type="button"
                                  className="commit-readonly-pill is-link"
                                  onClick={() => onJumpToGitCommit?.(c.oid)}
                                  title={`点击跳至 Git 提交详情：${c.shortOid} (${c.dateShort}) ${c.subject}`}
                                >
                                  <IconCommit size={10} />
                                  <span>{c.shortOid}</span>
                                </button>
                              ))}
                            </div>
                          ) : null}
                          {task.record && (
                            <span className="task-record-text" title={task.record}>
                              {task.record}
                            </span>
                          )}
                          {task.commits.length === 0 && !task.record && (
                            <span className="muted-tiny">待提交</span>
                          )}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
};

export const StepDetailView: React.FC<StepDetailViewProps> = ({
  step,
  expandedSegId,
  nextSegmentId,
  onToggleSegment,
  onOpenDoc,
  onJumpToGitBranch,
  onJumpToGitCommit,
  onRunStepWorkflow,
  onAttachAiContext,
}) => {
  const [subTab, setSubTab] = useState<'overview' | 'docs'>('overview');
  const [proseTab, setProseTab] = useState<'plan' | 'result'>(
    step.status === 'completed' && step.resultMd.trim() ? 'result' : 'plan',
  );

  // 收集本步骤及各分段下的所有附属文档
  const allDocs = useMemo(() => {
    const out = [...step.docs];
    for (const seg of step.segments) {
      for (const d of seg.docs) {
        if (!out.some((x) => x.relPath === d.relPath)) {
          out.push(d);
        }
      }
    }
    return out;
  }, [step]);

  return (
    <div className="step-detail">
      <header className="detail-header">
        <div className="detail-header-top">
          <span className="step-num-lg">步 {step.id}</span>
          <div className="detail-title-wrap">
            <div className="detail-title-line">
              <h3 className="detail-title">{step.title}</h3>
              {step.milestone && <span className="milestone-badge">{step.milestone}</span>}
              <span className={`status-badge badge-${step.status}`}>{step.statusLabel}</span>
            </div>
            <div className="detail-meta-line">
              <span className="muted-tiny">
                分段进度 {step.completedSegments}/{step.totalSegments}
              </span>
              {step.git?.branchName && (
                <button
                  type="button"
                  className={`git-readonly-pill is-link ${step.git.isCurrent ? 'is-current' : ''}`}
                  onClick={() => onJumpToGitBranch?.(step.git!.branchName!)}
                  title={`点击跳至 Git 历史筛选分支：${step.git.branchName}`}
                >
                  <IconBranch size={11} />
                  <span>{step.git.branchName}</span>
                  {(step.git.ahead > 0 || step.git.behind > 0) && (
                    <span>
                      ↑{step.git.ahead} ↓{step.git.behind}
                    </span>
                  )}
                </button>
              )}
              {step.git?.mergedShortOid && (
                <button
                  type="button"
                  className="git-readonly-pill is-merged is-link"
                  onClick={() => onJumpToGitCommit?.(step.git!.mergedShortOid!)}
                  title={`点击跳至 Git 提交详情：${step.git.mergedSubject || step.git.mergedShortOid}`}
                >
                  <IconCommit size={11} />
                  <span>合入 {step.git.mergedShortOid}</span>
                </button>
              )}
            </div>
          </div>

          <div className="detail-header-actions">
            {step.planDocPath && (
              <button
                type="button"
                className="btn-subtle-sm"
                onClick={() => onOpenDoc(step.planDocPath!)}
              >
                <IconBook size={12} />
                <span>施工计划</span>
              </button>
            )}
            {step.readmeRelPath && (
              <button
                type="button"
                className="btn-subtle-sm"
                onClick={() => onOpenDoc(step.readmeRelPath!)}
              >
                <IconNotes size={12} />
                <span>README</span>
              </button>
            )}
            {onAttachAiContext && (
              <button
                type="button"
                className="pm-ai-attach-btn"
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
                title="将当前步骤摘要一键带入 AI 上下文对话"
              >
                + AI
              </button>
            )}
            {onRunStepWorkflow && step.status !== 'completed' && (
              <>
                <button
                  type="button"
                  className="pm-ai-attach-btn"
                  onClick={() => onRunStepWorkflow('step_work', String(step.id), step.title)}
                  title={`调用 AI 推进 /step-work ${step.id}`}
                >
                  /step-work {step.id}
                </button>
                <button
                  type="button"
                  className="pm-ai-attach-btn"
                  onClick={() => onRunStepWorkflow('step_finish', String(step.id), step.title)}
                  title={`调用 AI 执行 /step-finish ${step.id}`}
                >
                  /step-finish {step.id}
                </button>
              </>
            )}
          </div>
        </div>

        <div className="subtab-bar">
          <button
            type="button"
            className={`subtab-btn ${subTab === 'overview' ? 'is-active' : ''}`}
            onClick={() => setSubTab('overview')}
          >
            概览与分段 ({step.segments.length})
          </button>
          <button
            type="button"
            className={`subtab-btn ${subTab === 'docs' ? 'is-active' : ''}`}
            onClick={() => setSubTab('docs')}
          >
            附属文档 ({allDocs.length})
          </button>
        </div>
      </header>

      <div className="detail-scroll">
        {subTab === 'overview' ? (
          <>
            {(step.planMd.trim() || step.resultMd.trim()) && (
              <div className="prose-switch-card">
                <div className="prose-switch-head">
                  <button
                    type="button"
                    className={`prose-tab ${proseTab === 'plan' ? 'is-active' : ''}`}
                    onClick={() => setProseTab('plan')}
                  >
                    本步计划目标
                  </button>
                  <button
                    type="button"
                    className={`prose-tab ${proseTab === 'result' ? 'is-active' : ''}`}
                    onClick={() => setProseTab('result')}
                  >
                    实际达成结果
                  </button>
                </div>
                <CompactMarkdown
                  markdown={proseTab === 'plan' ? step.planMd : step.resultMd}
                />
              </div>
            )}

            <section className="detail-section">
              <div className="section-head-row">
                <h4 className="section-heading">中步骤 / 分段清单</h4>
                <span className="muted-tiny">点击任意分段展开计划对照与小步任务表</span>
              </div>
              <div className="seg-list">
                {step.segments.map((seg) => (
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
                  />
                ))}
                {step.segments.length === 0 && (
                  <div className="steps-muted-box">该大步骤尚未拆分子分段。</div>
                )}
              </div>
            </section>
          </>
        ) : (
          <section className="detail-section">
            <div className="section-head-row">
              <h4 className="section-heading">步骤与分段下的全部文档</h4>
              <span className="muted-tiny">点击直接打开内置只读阅读器</span>
            </div>
            {allDocs.length === 0 ? (
              <div className="steps-muted-box">本步骤目录下暂无额外 Markdown 文档。</div>
            ) : (
              <div className="card-stack">
                {allDocs.map((d) => (
                  <button
                    key={d.relPath}
                    type="button"
                    className="doc-list-row"
                    onClick={() => onOpenDoc(d.relPath)}
                  >
                    <span className={`micro-chip chip-${d.kind}`}>{d.kindLabel}</span>
                    <div className="doc-row-main">
                      <div className="doc-row-title">{d.title}</div>
                      <div className="doc-row-path">{d.relPath}</div>
                    </div>
                    {d.segmentId && <span className="seg-id">{d.segmentId}</span>}
                  </button>
                ))}
              </div>
            )}
          </section>
        )}
      </div>
    </div>
  );
};
