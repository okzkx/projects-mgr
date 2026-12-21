import React, { useMemo, useState } from 'react';
import type { StepStatusKey, StepsStepDto, StepsWorkspaceDto } from '../../types/steps';
import {
  IconBook,
  IconBranch,
  IconCheck,
  IconChevronDown,
  IconChevronRight,
  IconCommit,
} from './StepsIcons';

interface RoadmapViewProps {
  workspace: StepsWorkspaceDto;
  selectedStepId: number | null;
  completedFoldExpanded: boolean;
  onToggleCompletedFold: () => void;
  onSelectStep: (stepId: number, segmentId?: string | null) => void;
  onOpenDoc: (relPath: string) => void;
  onJumpToGitBranch?: (branchName: string) => void;
  onJumpToGitCommit?: (oid: string) => void;
}

type StatusFilter = 'all' | 'in_progress' | 'planned' | 'completed';

function statusBadgeClass(status: StepStatusKey): string {
  if (status === 'completed') return 'badge-completed';
  if (status === 'in_progress') return 'badge-in_progress';
  return 'badge-planned';
}

function pipClass(status: StepStatusKey): string {
  if (status === 'completed') return 'pip-completed';
  if (status === 'in_progress') return 'pip-in_progress';
  if (status === 'skipped') return 'pip-deferred';
  return 'pip-planned';
}

export const RoadmapView: React.FC<RoadmapViewProps> = ({
  workspace,
  selectedStepId,
  completedFoldExpanded,
  onToggleCompletedFold,
  onSelectStep,
  onOpenDoc,
  onJumpToGitBranch,
  onJumpToGitCommit,
}) => {
  const [filter, setFilter] = useState<StatusFilter>('all');
  const { stats, steps } = workspace;

  const doneRatio =
    stats.totalSegments > 0 ? (stats.completedSegments / stats.totalSegments) * 100 : 0;
  const activeRatio =
    stats.totalSegments > 0 ? (stats.inProgressSegments / stats.totalSegments) * 100 : 0;

  const filteredSteps = useMemo(() => {
    if (filter === 'all') return steps;
    return steps.filter((s) => s.status === filter);
  }, [filter, steps]);

  const { completedLeading, remainingSteps } = useMemo(() => {
    if (filter !== 'all') {
      return { completedLeading: [] as StepsStepDto[], remainingSteps: filteredSteps };
    }
    const leading: StepsStepDto[] = [];
    let idx = 0;
    while (idx < filteredSteps.length && filteredSteps[idx].status === 'completed') {
      leading.push(filteredSteps[idx]);
      idx += 1;
    }
    // 只有连续 2 个及以上已收官大步骤时折叠收纳
    if (leading.length >= 2) {
      return { completedLeading: leading, remainingSteps: filteredSteps.slice(idx) };
    }
    return { completedLeading: [] as StepsStepDto[], remainingSteps: filteredSteps };
  }, [filter, filteredSteps]);

  const selectedInFold =
    completedLeading.length > 0 && completedLeading.some((s) => s.id === selectedStepId);

  const renderStepRow = (step: StepsStepDto, isLast: boolean) => {
    const isSelected = step.id === selectedStepId;
    const isCurrent = step.id === workspace.currentStep || step.status === 'in_progress';
    const docChip = step.planDocPath
      ? { label: '施工计划', path: step.planDocPath, cls: 'chip-plan' }
      : null;
    const extraDocs = step.docs.filter((d) => d.kind !== 'plan').slice(0, 2);

    return (
      <div
        key={step.id}
        className={`spine-row status-${step.status} ${isSelected ? 'is-selected' : ''} ${
          isCurrent ? 'is-current' : ''
        }`}
      >
        <div className="spine-rail">
          <span className={`spine-node node-${step.status}`}>
            {step.status === 'completed' ? (
              <IconCheck size={10} />
            ) : step.status === 'in_progress' ? (
              <span className="node-inner-dot" />
            ) : (
              <span className="node-hollow" />
            )}
          </span>
          {!isLast && <span className="spine-line" />}
        </div>

        <div
          className="step-card"
          role="button"
          tabIndex={0}
          onClick={() => onSelectStep(step.id, null)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              onSelectStep(step.id, null);
            }
          }}
        >
          <div className="step-card-head">
            <div className="step-card-title-row">
              <span className="step-num">步 {step.id}</span>
              <h4 className="step-title" title={step.title}>
                {step.title}
              </h4>
              {step.milestone && <span className="milestone-badge">{step.milestone}</span>}
            </div>
            <span className={`status-badge ${statusBadgeClass(step.status)}`}>
              {step.statusLabel}
            </span>
          </div>

          {step.summary && <p className="step-summary">{step.summary}</p>}

          {step.segments.length > 0 && (
            <div className="seg-pips-row">
              <div className="seg-pips">
                {step.segments.map((seg) => {
                  const isNext = seg.id === workspace.nextSegment;
                  return (
                    <button
                      key={seg.id}
                      type="button"
                      className={`seg-pip ${pipClass(seg.status)} ${isNext ? 'is-next' : ''}`}
                      title={`${seg.id} ${seg.title}（${seg.statusLabel}）`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onSelectStep(step.id, seg.id);
                      }}
                    />
                  );
                })}
              </div>
              <span className="seg-count">
                {step.completedSegments}/{step.totalSegments} 段
              </span>
            </div>
          )}

          <div className="step-card-foot">
            <div className="step-doc-chips">
              {step.git?.branchName && (
                <button
                  type="button"
                  className={`git-readonly-pill is-link ${step.git.isCurrent ? 'is-current' : ''}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onJumpToGitBranch?.(step.git!.branchName!);
                  }}
                  title={`点击跳至 Git 历史筛选分支：${step.git.branchName}${
                    step.git.ahead || step.git.behind
                      ? `（领先 ${step.git.ahead} / 落后 ${step.git.behind}）`
                      : ''
                  }`}
                >
                  <IconBranch size={11} />
                  <span>{step.git.branchName}</span>
                </button>
              )}
              {step.git?.mergedShortOid && (
                <button
                  type="button"
                  className="git-readonly-pill is-merged is-link"
                  onClick={(e) => {
                    e.stopPropagation();
                    onJumpToGitCommit?.(step.git!.mergedShortOid!);
                  }}
                  title={`点击跳至 Git 提交详情：${step.git.mergedSubject || step.git.mergedShortOid}`}
                >
                  <IconCommit size={11} />
                  <span>合入 {step.git.mergedShortOid}</span>
                </button>
              )}
              {docChip && (
                <button
                  type="button"
                  className={`micro-chip ${docChip.cls}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenDoc(docChip.path);
                  }}
                >
                  {docChip.label}
                </button>
              )}
              {extraDocs.map((d) => (
                <button
                  key={d.relPath}
                  type="button"
                  className={`micro-chip chip-${d.kind}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenDoc(d.relPath);
                  }}
                >
                  {d.kindLabel}
                </button>
              ))}
            </div>
            <IconChevronRight size={13} className="step-chevron" />
          </div>
        </div>
      </div>
    );
  };

  const foldFirst = completedLeading[0]?.id;
  const foldLast = completedLeading[completedLeading.length - 1]?.id;
  const foldSegCount = completedLeading.reduce((acc, s) => acc + s.totalSegments, 0);

  return (
    <div className="roadmap-view">
      {/* 路线图总览 Hero 卡 */}
      <section className="roadmap-hero">
        <div className="hero-top-row">
          <div className="hero-title-wrap">
            <h2 className="hero-title">{workspace.title || '开发步骤路线图'}</h2>
            {workspace.subtitle && <p className="hero-subtitle">{workspace.subtitle}</p>}
          </div>
          {workspace.roadmapRelPath && (
            <button
              type="button"
              className="btn-subtle-sm"
              onClick={() => onOpenDoc(workspace.roadmapRelPath!)}
              title="阅读路线图原始文档"
            >
              <IconBook size={12} />
              <span>路线图全文</span>
            </button>
          )}
        </div>

        <div className="hero-progress-head">
          <span className="hero-pct">{stats.progressPct}%</span>
          <span className="hero-ratio">
            已完成 {stats.completedSegments}/{stats.totalSegments} 段 · 共 {stats.totalSteps} 大步 ·{' '}
            {stats.totalSubtasks} 小步
          </span>
          {workspace.updatedAt && <span className="hero-date">更新 {workspace.updatedAt}</span>}
        </div>

        <div className="hero-bar-track" aria-label={`总体进度 ${stats.progressPct}%`}>
          <div className="hero-bar-done" style={{ width: `${doneRatio}%` }} />
          <div className="hero-bar-active" style={{ width: `${activeRatio}%` }} />
        </div>
      </section>

      {/* 暖色「下一步推进」聚焦卡 */}
      {stats.nextFocus && (
        <section className="focus-card">
          <div className="focus-head">
            <span className="focus-tag">
              <span className="pulse-dot" />
              <span>下一步推进</span>
            </span>
            <span className="focus-step-ref">
              步骤 {stats.nextFocus.stepId} · {stats.nextFocus.stepTitle}
            </span>
          </div>
          <div className="focus-main">
            <span className="focus-seg-id">{stats.nextFocus.segmentId}</span>
            <span className="focus-seg-title">{stats.nextFocus.segmentTitle}</span>
          </div>
          {stats.nextFocus.summary && <p className="focus-summary">{stats.nextFocus.summary}</p>}
          <div className="focus-actions">
            <button
              type="button"
              className="btn-primary-sm"
              onClick={() =>
                onSelectStep(stats.nextFocus!.stepId, stats.nextFocus!.segmentId)
              }
            >
              定位到该分段
            </button>
            {stats.nextFocus.planDocPath && (
              <button
                type="button"
                className="btn-subtle-sm"
                onClick={() => onOpenDoc(stats.nextFocus!.planDocPath!)}
              >
                阅读施工计划
              </button>
            )}
          </div>
        </section>
      )}

      {/* 状态筛选胶囊 */}
      <div className="filter-bar">
        <button
          type="button"
          className={`filter-pill ${filter === 'all' ? 'is-active' : ''}`}
          onClick={() => setFilter('all')}
        >
          <span>全部</span>
          <span className="pill-num">{stats.totalSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'in_progress' ? 'is-active' : ''}`}
          onClick={() => setFilter('in_progress')}
        >
          <span>施工中</span>
          <span className="pill-num">{stats.inProgressSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'planned' ? 'is-active' : ''}`}
          onClick={() => setFilter('planned')}
        >
          <span>待开工</span>
          <span className="pill-num">{stats.plannedSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'completed' ? 'is-active' : ''}`}
          onClick={() => setFilter('completed')}
        >
          <span>已收官</span>
          <span className="pill-num">{stats.completedSteps}</span>
        </button>
      </div>

      {/* 纵向工程脊线 */}
      <div className="step-spine">
        {completedLeading.length > 0 && (
          <>
            <div
              className={`spine-row is-fold-row status-completed ${
                selectedInFold ? 'has-selected-inside' : ''
              }`}
            >
              <div className="spine-rail">
                <span className="spine-node node-completed node-fold">
                  <IconCheck size={10} />
                </span>
                {(completedFoldExpanded || remainingSteps.length > 0) && (
                  <span className="spine-line" />
                )}
              </div>
              <button
                type="button"
                className={`completed-fold-bar ${completedFoldExpanded ? 'is-expanded' : ''}`}
                onClick={onToggleCompletedFold}
              >
                <div className="fold-main">
                  <span className="fold-chevron">
                    {completedFoldExpanded ? (
                      <IconChevronDown size={13} />
                    ) : (
                      <IconChevronRight size={13} />
                    )}
                  </span>
                  <span className="fold-label">已收官步骤</span>
                  <span className="fold-range">
                    步 {foldFirst}～{foldLast}
                  </span>
                  <span className="fold-meta">
                    {completedLeading.length} 大步 · {foldSegCount} 段
                  </span>
                  {selectedInFold && !completedFoldExpanded && (
                    <span className="fold-selected-pill">当前查看 步 {selectedStepId}</span>
                  )}
                </div>
                <span className="fold-action">{completedFoldExpanded ? '收起' : '展开'}</span>
              </button>
            </div>
            {completedFoldExpanded &&
              completedLeading.map((step, idx) =>
                renderStepRow(step, remainingSteps.length === 0 && idx === completedLeading.length - 1),
              )}
          </>
        )}

        {remainingSteps.map((step, idx) =>
          renderStepRow(step, idx === remainingSteps.length - 1),
        )}

        {filteredSteps.length === 0 && (
          <div className="steps-muted-box">当前筛选条件下没有对应的开发步骤。</div>
        )}
      </div>
    </div>
  );
};
