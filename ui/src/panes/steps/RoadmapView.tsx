import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { StepStatusKey, StepsStepDto, StepsWorkspaceDto } from '../../types/steps';
import { prefersReducedMotion, useTransientFlag } from '../../utils/usePresence';
import {
  IconBook,
  IconBranch,
  IconCheck,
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

function extractProjectEyebrow(rootPath: string): string {
  const name = rootPath.replace(/[\\/]+$/, '').split(/[\\/]/).filter(Boolean).pop();
  return (name || 'ROADMAP').toUpperCase();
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
  const [milestoneJustAchieved, triggerMilestoneAchieved] = useTransientFlag(1200);
  const prevMilestoneRef = useRef<{ rootKey: string; allDone: boolean } | null>(null);
  const { stats, steps } = workspace;

  const isAllSegmentsDone = stats.totalSegments > 0 && stats.progressPct >= 100;

  // 严格边沿触发：仅当同一项目从「未满 100%」实时跃迁到「100%」时触发一次里程碑扫光，绝不在冷启动/切项目/刷新时误触发
  useEffect(() => {
    const rootKey = workspace.rootPath.trim().toLowerCase();
    const prev = prevMilestoneRef.current;
    if (
      prev &&
      prev.rootKey === rootKey &&
      !prev.allDone &&
      isAllSegmentsDone &&
      !prefersReducedMotion()
    ) {
      triggerMilestoneAchieved();
    }
    prevMilestoneRef.current = { rootKey, allDone: isAllSegmentsDone };
  }, [isAllSegmentsDone, triggerMilestoneAchieved, workspace.rootPath]);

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

    // 统计各类型文档数，对齐 agy-steps 的「计划 N / 调研 M / 原理 K / 复盘 J」微芯片
    const docCounts = { plan: 0, research: 0, design: 0, report: 0 };
    const seen = new Set<string>();
    const addDoc = (rel: string, kind: keyof typeof docCounts) => {
      if (seen.has(rel)) return;
      seen.add(rel);
      docCounts[kind] += 1;
    };
    for (const d of step.docs) addDoc(d.relPath, d.kind);
    for (const seg of step.segments) {
      for (const d of seg.docs) addDoc(d.relPath, d.kind);
    }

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
              <span className="step-num mono">{String(step.id).padStart(2, '0')}</span>
              <h4 className="step-title" title={step.title}>
                {step.title}
              </h4>
              {step.milestone && <span className="milestone-badge mono">{step.milestone}</span>}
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
              <span className="seg-count mono">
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
                  title={`点击跳至 Git 历史筛选分支：${step.git.branchName}`}
                >
                  <IconBranch size={10} />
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
                  title={`合入提交：${step.git.mergedSubject || step.git.mergedShortOid}`}
                >
                  <IconCommit size={10} />
                  <span>{step.git.mergedShortOid.slice(0, 7)}</span>
                </button>
              )}
              {docCounts.plan > 0 && (
                <button
                  type="button"
                  className="micro-chip chip-plan"
                  onClick={(e) => {
                    e.stopPropagation();
                    if (step.planDocPath) onOpenDoc(step.planDocPath);
                    else onSelectStep(step.id, null);
                  }}
                >
                  计划 {docCounts.plan}
                </button>
              )}
              {docCounts.research > 0 && (
                <span className="micro-chip chip-research">调研 {docCounts.research}</span>
              )}
              {docCounts.design > 0 && (
                <span className="micro-chip chip-design">原理 {docCounts.design}</span>
              )}
              {docCounts.report > 0 && (
                <span className="micro-chip chip-report">复盘 {docCounts.report}</span>
              )}
            </div>
            <IconChevronRight size={13} className="step-chevron" />
          </div>
        </div>
      </div>
    );
  };

  const foldFirst =
    completedLeading[0] !== undefined ? String(completedLeading[0].id).padStart(2, '0') : '';
  const foldLast =
    completedLeading.length > 0
      ? String(completedLeading[completedLeading.length - 1].id).padStart(2, '0')
      : '';
  const foldSegCount = completedLeading.reduce((acc, s) => acc + s.totalSegments, 0);

  return (
    <div className="roadmap-view">
      {/* Unified Hero Progress Card with Embedded Next-Action Focus Anchor (1:1 agy-steps) */}
      <section className="hero-card">
        <div className="hero-top">
          <div className="hero-title-group">
            <span className="hero-eyebrow mono">{extractProjectEyebrow(workspace.rootPath)}</span>
            <h2 className="hero-title">{workspace.title || '开发目标实现步骤'}</h2>
          </div>
          <div className="hero-ratio">
            <span className={`hero-pct mono ${milestoneJustAchieved ? 'is-just-achieved' : ''}`}>
              {stats.progressPct}%
            </span>
            <span className="hero-ratio-sub mono">
              {stats.completedSteps}/{stats.totalSteps} 步 · {stats.completedSegments}/
              {stats.totalSegments} 段
            </span>
          </div>
        </div>

        <div className="progress-track" aria-label={`总体进度 ${stats.progressPct}%`}>
          <div
            className={`progress-seg progress-done ${
              milestoneJustAchieved ? 'is-milestone-complete' : ''
            }`}
            style={{ width: `${doneRatio}%` }}
          />
          <div className="progress-seg progress-active" style={{ width: `${activeRatio}%` }} />
        </div>

        <div className="hero-legend">
          <span className="legend-item">
            <i className="dot dot-completed" />
            <span>
              已完成 <b>{stats.completedSteps} 步</b>
            </span>
          </span>
          <span className="legend-item">
            <i className="dot dot-in_progress" />
            <span>
              进行中 <b>{stats.inProgressSteps} 步</b>
            </span>
          </span>
          <span className="legend-item">
            <i className="dot dot-planned" />
            <span>
              已计划 <b>{stats.plannedSteps} 步</b>
            </span>
          </span>
          {workspace.roadmapRelPath && (
            <button
              type="button"
              className="legend-doc-btn"
              onClick={() => onOpenDoc(workspace.roadmapRelPath!)}
              title="阅读路线图原始文档"
            >
              <IconBook size={11} />
              <span>路线图原文</span>
            </button>
          )}
        </div>

        {stats.nextFocus && (
          <div className="focus-anchor">
            <div className="focus-anchor-head">
              <span className="focus-tag">
                <span className="pulse-dot" />
                <span>下一步推进</span>
              </span>
              <span className="focus-step-ref">
                步骤 {stats.nextFocus.stepId} · {stats.nextFocus.stepTitle}
              </span>
            </div>
            <div className="focus-main">
              <span className="focus-seg-id mono">{stats.nextFocus.segmentId}</span>
              <span className="focus-seg-title">{stats.nextFocus.segmentTitle}</span>
            </div>
            {stats.nextFocus.summary && (
              <p className="focus-summary">{stats.nextFocus.summary}</p>
            )}
            <div className="focus-actions">
              <button
                type="button"
                className="btn-primary-sm"
                onClick={() =>
                  onSelectStep(stats.nextFocus!.stepId, stats.nextFocus!.segmentId)
                }
              >
                打开本段
              </button>
              {stats.nextFocus.planDocPath && (
                <button
                  type="button"
                  className="btn-subtle-sm"
                  onClick={() => onOpenDoc(stats.nextFocus!.planDocPath!)}
                >
                  <IconBook size={11} />
                  <span>看施工计划</span>
                </button>
              )}
            </div>
          </div>
        )}
      </section>

      {/* Status Filter Pills */}
      <div className="filter-bar">
        <button
          type="button"
          className={`filter-pill ${filter === 'all' ? 'is-active' : ''}`}
          onClick={() => setFilter('all')}
        >
          <span>全部</span>
          <span className="pill-num mono">{stats.totalSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'in_progress' ? 'is-active' : ''}`}
          onClick={() => setFilter('in_progress')}
        >
          <span>进行中</span>
          <span className="pill-num mono">{stats.inProgressSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'planned' ? 'is-active' : ''}`}
          onClick={() => setFilter('planned')}
        >
          <span>已计划</span>
          <span className="pill-num mono">{stats.plannedSteps}</span>
        </button>
        <button
          type="button"
          className={`filter-pill ${filter === 'completed' ? 'is-active' : ''}`}
          onClick={() => setFilter('completed')}
        >
          <span>已完成</span>
          <span className="pill-num mono">{stats.completedSteps}</span>
        </button>
      </div>

      {/* Vertical Engineering Spine */}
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
                  <span
                    className={`fold-chevron pm-rotate-chevron ${
                      completedFoldExpanded ? 'is-open' : ''
                    }`}
                  >
                    <IconChevronRight size={13} />
                  </span>
                  <span className="fold-label">已收官步骤</span>
                  <span className="fold-range mono">
                    {foldFirst}–{foldLast}
                  </span>
                  <span className="fold-meta">
                    共 {completedLeading.length} 步 · {foldSegCount} 段
                  </span>
                  {selectedInFold && !completedFoldExpanded && selectedStepId != null && (
                    <span className="fold-selected-pill mono">
                      当前 {String(selectedStepId).padStart(2, '0')}
                    </span>
                  )}
                </div>
                <span className="fold-action">{completedFoldExpanded ? '收起' : '展开'}</span>
              </button>
            </div>
            <div
              className="pm-grid-collapse"
              data-open={completedFoldExpanded ? 'true' : 'false'}
              aria-hidden={!completedFoldExpanded || undefined}
            >
              <div className="pm-grid-collapse-inner">
                {completedLeading.map((step, idx) =>
                  renderStepRow(
                    step,
                    remainingSteps.length === 0 && idx === completedLeading.length - 1,
                  ),
                )}
              </div>
            </div>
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
