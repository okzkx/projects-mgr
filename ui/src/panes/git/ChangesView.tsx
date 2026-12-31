import React, { useEffect, useMemo, useState } from 'react';
import { useContextMenu, type ContextMenuEntry } from '../../components/ContextMenu';
import {
  IconBranch,
  IconCopy,
  IconFiles,
  IconLocate,
  IconSplit,
  IconTerminal,
} from '../../components/Icons';
import type { AiStartWorkflowReq, ChatContextChipInput } from '../../types/ai';
import type {
  GitAutoCommitJobDto,
  GitParsedDiffDto,
  GitStepContextDto,
  GitWorkingFileDto,
  GitWorkingSection,
  GitWorkingStatusDto,
} from '../../types/git';
import { DiffViewer } from './DiffViewer';
import { FileChangesTree } from './FileChangesTree';
import { buildFileTree, normalizeSectionFiles } from './fileTree';
import {
  IconCheck,
  IconChevronRight,
  IconList,
  IconMinus,
  IconPlus,
  IconSparkle,
  IconTree,
  IconUndo,
} from './GitIcons';

export interface SelectedWorkingFile {
  path: string;
  section: GitWorkingSection;
  origPath?: string | null;
}

interface ChangesViewProps {
  status: GitWorkingStatusDto | null;
  selected: SelectedWorkingFile | null;
  diff: GitParsedDiffDto | null;
  diffLoading: boolean;
  diffError: string | null;
  diffMode: 'unified' | 'split';
  ignoreWhitespace: boolean;
  busy: boolean;
  onSelectFile: (file: GitWorkingFileDto) => void;
  onStage: (paths: string[], all?: boolean) => Promise<void>;
  onUnstage: (paths: string[], all?: boolean) => Promise<void>;
  onDiscard: (paths: string[], untracked: boolean) => Promise<void>;
  onCommit: (message: string, amend: boolean) => Promise<void>;
  onChangeDiffMode: (mode: 'unified' | 'split') => void;
  onToggleIgnoreWhitespace: () => void;
  onViewFileHistory: (filePath: string) => void;
  onSwitchToHistory: () => void;
  stepContext?: GitStepContextDto | null;
  uncommittedTasks?: Array<{ id: string; plan: string }>;
  onJumpToStep?: (stepId: number, segmentId?: string | null) => void;
  onJumpToFile?: (relPath: string, openInSplit?: boolean) => void;
  onRevealFileInExplorer?: (relPath: string) => void;
  onOpenTerminalForFile?: (relPath: string) => void;
  onCopyRelPath?: (relPath: string) => void;
  onCopyAbsPath?: (relPath: string) => void;
  aiCommitDraft?: { text: string; nonce: number } | null;
  onRunAiWorkflow?: (req: Omit<AiStartWorkflowReq, 'repoPath'>) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  autoCommitJob?: GitAutoCommitJobDto | null;
  autoCommitAvailable?: boolean;
  pushAfterAutoCommit?: boolean;
  onTogglePushAfterAutoCommit?: (checked: boolean) => void;
  onStartAutoCommit?: (opts: { split: boolean; push: boolean }) => void;
}

function serializeParsedDiff(diff: GitParsedDiffDto | null): string {
  if (!diff || diff.isBinary || !diff.hunks.length) return '';
  const lines: string[] = [];
  for (const h of diff.hunks) {
    lines.push(h.header);
    for (const l of h.lines) {
      const prefix = l.type === 'add' ? '+' : l.type === 'del' ? '-' : ' ';
      lines.push(`${prefix}${l.content}`);
    }
  }
  return lines.join('\n');
}

function splitPath(p: string) {
  const idx = p.lastIndexOf('/');
  if (idx === -1) return { dir: '', base: p };
  return { dir: p.slice(0, idx + 1), base: p.slice(idx + 1) };
}

function statusTone(status: string): string {
  const s = status[0];
  if (s === 'A') return 'st-add';
  if (s === 'D') return 'st-del';
  if (s === 'R' || s === 'C') return 'st-rename';
  if (s === 'U' || s === '?') return 'st-untracked';
  return 'st-mod';
}

export const ChangesView: React.FC<ChangesViewProps> = ({
  status,
  selected,
  diff,
  diffLoading,
  diffError,
  diffMode,
  ignoreWhitespace,
  busy,
  onSelectFile,
  onStage,
  onUnstage,
  onDiscard,
  onCommit,
  onChangeDiffMode,
  onToggleIgnoreWhitespace,
  onViewFileHistory,
  onSwitchToHistory,
  stepContext,
  uncommittedTasks,
  onJumpToStep,
  onJumpToFile,
  onRevealFileInExplorer,
  onOpenTerminalForFile,
  onCopyRelPath,
  onCopyAbsPath,
  aiCommitDraft,
  onRunAiWorkflow,
  onAttachAiContext,
  autoCommitJob,
  autoCommitAvailable,
  pushAfterAutoCommit = false,
  onTogglePushAfterAutoCommit,
  onStartAutoCommit,
}) => {
  const { openContextMenu } = useContextMenu();
  const [commitMsg, setCommitMsg] = useState('');
  const [amend, setAmend] = useState(false);

  useEffect(() => {
    if (aiCommitDraft && aiCommitDraft.text.trim()) {
      setCommitMsg(aiCommitDraft.text);
    }
  }, [aiCommitDraft]);
  const [committing, setCommitting] = useState(false);
  const [commitError, setCommitError] = useState<string | null>(null);
  const [confirmDiscardKey, setConfirmDiscardKey] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [viewAsTree, setViewAsTree] = useState(false);
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(() => new Set());

  const staged = status?.staged || [];
  const unstaged = status?.unstaged || [];
  const untracked = status?.untracked || [];
  const conflicted = status?.conflicted || [];
  const totalDirty = status?.counts.total || 0;

  const stagedTree = useMemo(
    () => (viewAsTree ? buildFileTree(normalizeSectionFiles(staged)) : []),
    [staged, viewAsTree],
  );
  const unstagedTree = useMemo(
    () => (viewAsTree ? buildFileTree(normalizeSectionFiles(unstaged)) : []),
    [unstaged, viewAsTree],
  );
  const untrackedTree = useMemo(
    () => (viewAsTree ? buildFileTree(normalizeSectionFiles(untracked)) : []),
    [untracked, viewAsTree],
  );
  const conflictedTree = useMemo(
    () => (viewAsTree ? buildFileTree(normalizeSectionFiles(conflicted)) : []),
    [conflicted, viewAsTree],
  );

  const toggleSection = (key: string) => {
    setCollapsed((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const toggleDir = (dirId: string) => {
    setCollapsedDirs((prev) => {
      const next = new Set(prev);
      if (next.has(dirId)) next.delete(dirId);
      else next.add(dirId);
      return next;
    });
  };

  const handleToggleAmend = (checked: boolean) => {
    setAmend(checked);
    if (checked && !commitMsg.trim() && status?.lastCommitMessage) {
      setCommitMsg(status.lastCommitMessage);
    }
  };

  const handleCommitSubmit = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!commitMsg.trim() || committing) return;
    setCommitError(null);
    setCommitting(true);
    try {
      await onCommit(commitMsg.trim(), amend);
      setCommitMsg('');
      setAmend(false);
    } catch (err) {
      setCommitError(err instanceof Error ? err.message : String(err));
    } finally {
      setCommitting(false);
    }
  };

  const isFileSelected = (f: GitWorkingFileDto) =>
    selected?.path === f.path && selected?.section === f.section;

  const openWorkingFileMenu = (e: React.MouseEvent, f: GitWorkingFileDto) => {
    const { base } = splitPath(f.path);
    const items: ContextMenuEntry[] = [
      { kind: 'header', id: 'git-chg-head', label: base, subtitle: f.path },
    ];
    if (onJumpToFile) {
      items.push(
        {
          kind: 'item',
          id: 'git-chg-open',
          label: '在文件与预览中打开',
          icon: <IconFiles size={13} />,
          onSelect: () => onJumpToFile(f.path, false),
        },
        {
          kind: 'item',
          id: 'git-chg-open-split',
          label: '在右侧分屏打开',
          icon: <IconSplit size={13} />,
          onSelect: () => onJumpToFile(f.path, true),
        },
        { kind: 'separator', id: 'git-chg-sep-os' },
      );
    }
    if (onRevealFileInExplorer) {
      items.push({
        kind: 'item',
        id: 'git-chg-reveal',
        label: '在资源管理器中定位',
        icon: <IconLocate size={13} />,
        onSelect: () => onRevealFileInExplorer(f.path),
      });
    }
    if (onOpenTerminalForFile) {
      items.push({
        kind: 'item',
        id: 'git-chg-terminal',
        label: '在所在目录打开终端',
        icon: <IconTerminal size={13} />,
        onSelect: () => onOpenTerminalForFile(f.path),
      });
    }
    if (onCopyRelPath || onCopyAbsPath) {
      items.push({ kind: 'separator', id: 'git-chg-sep-copy' });
      if (onCopyRelPath) {
        items.push({
          kind: 'item',
          id: 'git-chg-copy-rel',
          label: '复制相对路径',
          icon: <IconCopy size={13} />,
          onSelect: () => onCopyRelPath(f.path),
        });
      }
      if (onCopyAbsPath) {
        items.push({
          kind: 'item',
          id: 'git-chg-copy-abs',
          label: '复制绝对路径',
          icon: <IconCopy size={13} />,
          onSelect: () => onCopyAbsPath(f.path),
        });
      }
    }
    items.push({ kind: 'separator', id: 'git-chg-sep-git' });
    if (f.section === 'staged') {
      items.push({
        kind: 'item',
        id: 'git-chg-unstage',
        label: '取消暂存 (Unstage)',
        icon: <IconMinus size={12} />,
        disabled: busy,
        onSelect: () => void onUnstage([f.path]),
      });
    } else if (f.section !== 'conflicted') {
      items.push({
        kind: 'item',
        id: 'git-chg-stage',
        label: '暂存文件 (Stage)',
        icon: <IconPlus size={12} />,
        disabled: busy,
        onSelect: () => void onStage([f.path]),
      });
    }
    items.push({
      kind: 'item',
      id: 'git-chg-history',
      label: '查看此文件 Git 历史',
      icon: <IconBranch size={13} />,
      onSelect: () => onViewFileHistory(f.path),
    });
    openContextMenu(e, items, { ariaLabel: `${base} Git 变更操作菜单` });
  };

  const renderFileRow = (f: GitWorkingFileDto) => {
    const { dir, base } = splitPath(f.path);
    const key = `${f.section}:${f.path}`;
    const isConfirming = confirmDiscardKey === key;

    return (
      <div
        key={key}
        className={`file-row ${isFileSelected(f) ? 'is-selected' : ''}`}
        onClick={() => onSelectFile(f)}
        onContextMenu={(e) => openWorkingFileMenu(e, f)}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onSelectFile(f);
          }
        }}
      >
        <span className={`status-glyph mono ${statusTone(f.status)}`}>{f.status}</span>
        <span className="file-label" title={f.origPath ? `${f.origPath} → ${f.path}` : f.path}>
          <span className="file-base">{base}</span>
          {dir && <span className="file-dir mono">{dir}</span>}
        </span>

        {(f.additions > 0 || f.deletions > 0) && !isConfirming && (
          <span className="file-stats mono">
            {f.additions > 0 && <span className="stat-add">+{f.additions}</span>}
            {f.deletions > 0 && <span className="stat-del">-{f.deletions}</span>}
          </span>
        )}

        <div className="row-actions" onClick={(e) => e.stopPropagation()}>
          {isConfirming ? (
            <div className="inline-confirm">
              <button
                type="button"
                className="mini-btn danger"
                disabled={busy}
                onClick={async () => {
                  await onDiscard([f.path], f.section === 'untracked');
                  setConfirmDiscardKey(null);
                }}
              >
                确认丢弃
              </button>
              <button
                type="button"
                className="mini-btn"
                onClick={() => setConfirmDiscardKey(null)}
              >
                取消
              </button>
            </div>
          ) : f.section === 'staged' ? (
            <button
              type="button"
              className="icon-btn"
              title="取消暂存 (Unstage)"
              disabled={busy}
              onClick={() => void onUnstage([f.path])}
            >
              <IconMinus size={12} />
            </button>
          ) : f.section === 'conflicted' ? null : (
            <>
              <button
                type="button"
                className="icon-btn"
                title="暂存 (Stage)"
                disabled={busy}
                onClick={() => void onStage([f.path])}
              >
                <IconPlus size={12} />
              </button>
              <button
                type="button"
                className="icon-btn danger-hover"
                title={f.section === 'untracked' ? '删除未跟踪文件' : '丢弃本地修改'}
                disabled={busy}
                onClick={() => setConfirmDiscardKey(key)}
              >
                <IconUndo size={12} />
              </button>
            </>
          )}
        </div>
      </div>
    );
  };

  const renderSectionContent = (
    section: GitWorkingSection,
    files: GitWorkingFileDto[],
    treeNodes: ReturnType<typeof buildFileTree>,
  ) => {
    if (!viewAsTree) {
      return files.map(renderFileRow);
    }
    const byPath = new Map(files.map((f) => [f.path, f]));
    return (
      <FileChangesTree
        nodes={treeNodes}
        collapsedDirs={collapsedDirs}
        selectedPath={selected?.section === section ? selected.path : null}
        busy={busy}
        showWorkingActions
        confirmDiscardKey={confirmDiscardKey}
        sectionKeyPrefix={section}
        onToggleDir={toggleDir}
        onSelectFile={(item) => {
          const match = byPath.get(item.path);
          if (match) onSelectFile(match);
        }}
        onFileContextMenu={(e, item) => {
          const match = byPath.get(item.path);
          if (match) openWorkingFileMenu(e, match);
        }}
        onStageFile={(path) => void onStage([path])}
        onUnstageFile={(path) => void onUnstage([path])}
        onRequestDiscard={(k) => setConfirmDiscardKey(k)}
        onConfirmDiscard={(path, isUntracked) => {
          void onDiscard([path], isUntracked).finally(() => setConfirmDiscardKey(null));
        }}
        onCancelDiscard={() => setConfirmDiscardKey(null)}
      />
    );
  };

  const extraDiffActions = selected ? (
    <>
      {onAttachAiContext && diff && !diff.isBinary && diff.hunks.length > 0 && (
        <button
          type="button"
          className="pm-ai-attach-btn"
          onClick={() =>
            onAttachAiContext({
              id: `diff:${selected.section}:${selected.path}`,
              kind: 'git_diff',
              label: selected.path,
              detail: `${selected.section} (+${diff.additions}/-${diff.deletions})`,
              content: serializeParsedDiff(diff),
            })
          }
          title="将当前文件 Diff 一键带入 AI 上下文对话"
        >
          + AI
        </button>
      )}
      {onRunAiWorkflow && diff && !diff.isBinary && diff.hunks.length > 0 && (
        <button
          type="button"
          className="tool-btn"
          onClick={() =>
            onRunAiWorkflow({
              kind: 'git_diff_explain',
              filePath: selected.path,
              diffText: serializeParsedDiff(diff),
            })
          }
          title="调用 AI 解读当前文件变更意图与潜在风险"
        >
          <span className="btn-label">AI 解读变更</span>
        </button>
      )}
      {onJumpToFile && (
        <button
          type="button"
          className="tool-btn"
          onClick={(e) => onJumpToFile(selected.path, e.shiftKey)}
          title="在文件专题中预览或编辑此文件（Shift+点击在右侧分屏打开）"
        >
          <span className="btn-label">打开文件</span>
        </button>
      )}
      {selected.section !== 'conflicted' &&
        (selected.section === 'staged' ? (
          <button
            type="button"
            className="tool-btn"
            disabled={busy}
            onClick={() => void onUnstage([selected.path])}
            title="取消暂存此文件"
          >
            <IconMinus size={12} />
            <span className="btn-label">取消暂存</span>
          </button>
        ) : (
          <button
            type="button"
            className="tool-btn"
            disabled={busy}
            onClick={() => void onStage([selected.path])}
            title="暂存此文件"
          >
            <IconPlus size={12} />
            <span className="btn-label">暂存</span>
          </button>
        ))}
    </>
  ) : null;

  return (
    <div className="workbench-split changes-layout">
      <aside className="side-list-pane">
        {stepContext && stepContext.stepId !== null && (
          <div className="changes-step-banner">
            <div className="changes-step-head">
              <span className="changes-step-id mono">
                当前施工：{stepContext.segmentId ? `分段 ${stepContext.segmentId}` : `步骤 ${stepContext.stepId}`}
              </span>
              {onJumpToStep && (
                <button
                  type="button"
                  className="step-link-pill"
                  onClick={() => onJumpToStep(stepContext.stepId!, stepContext.segmentId)}
                  title="回到开发步骤看板查看本段计划与任务"
                >
                  回到步骤
                </button>
              )}
            </div>
            {uncommittedTasks && uncommittedTasks.length > 0 && (
              <div className="changes-task-chips">
                <span className="changes-task-label">未提交小步：</span>
                {uncommittedTasks.slice(0, 6).map((t) => {
                  const shortPlan = t.plan.replace(/`/g, '').trim().slice(0, 44);
                  return (
                    <button
                      key={t.id}
                      type="button"
                      className="changes-task-fill-chip mono"
                      title={`点击预填提交语：feat(${t.id}): ${shortPlan}`}
                      onClick={() => setCommitMsg(`feat(${t.id}): ${shortPlan}`)}
                    >
                      {t.id}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        )}
        <form className="commit-box" onSubmit={(e) => void handleCommitSubmit(e)}>
          <textarea
            className="commit-textarea"
            rows={2}
            value={commitMsg}
            onChange={(e) => setCommitMsg(e.target.value)}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                e.preventDefault();
                void handleCommitSubmit();
              }
            }}
            placeholder={
              staged.length > 0
                ? `输入中文提交说明（将提交 ${staged.length} 个已暂存文件，Ctrl+Enter）`
                : '输入提交说明（请先暂存变更，或点击右侧 ✨ 自动提交按功能分组提交）'
            }
          />
          <div className="commit-bar">
            <div className="commit-toggles">
              <label className="amend-toggle" title="修改最近一次提交说明或补充暂存文件">
                <input
                  type="checkbox"
                  checked={amend}
                  onChange={(e) => handleToggleAmend(e.target.checked)}
                />
                <span>Amend</span>
              </label>
              <label
                className="amend-toggle"
                title="勾选后，点击 ✨ 自动提交会在本地提交完成后自动推送到远端（默认不推送）"
              >
                <input
                  type="checkbox"
                  checked={pushAfterAutoCommit}
                  onChange={(e) => onTogglePushAfterAutoCommit?.(e.target.checked)}
                />
                <span>Push</span>
              </label>
            </div>
            <div className="commit-bar-actions">
              {onStartAutoCommit && (totalDirty > 0 || autoCommitJob?.status === 'running') && (
                <button
                  type="button"
                  className={`btn btn-ai-commit ${
                    autoCommitJob?.status === 'running' ? 'is-running' : ''
                  }`}
                  disabled={busy || autoCommitJob?.status === 'running'}
                  onClick={() =>
                    onStartAutoCommit({ split: true, push: Boolean(pushAfterAutoCommit) })
                  }
                  title={
                    autoCommitJob?.status === 'running'
                      ? autoCommitJob.phase || '正在执行自动分步提交...'
                      : autoCommitAvailable === false
                        ? '通过 /auto-commit 按功能分步中文提交（若未检测到本地 CLI 将自动复制指令）'
                        : pushAfterAutoCommit
                          ? '通过 AI /auto-commit 按功能分步中文提交并推送到远端'
                          : '通过 AI /auto-commit 按功能分步中文提交（仅本地不推送）'
                  }
                >
                  <IconSparkle size={12} />
                  <span>
                    {autoCommitJob?.status === 'running' ? '自动提交中...' : '自动提交'}
                  </span>
                </button>
              )}
              <button
                type="submit"
                className="btn btn-primary"
                disabled={
                  committing ||
                  busy ||
                  !commitMsg.trim() ||
                  (!amend && staged.length === 0)
                }
              >
                <IconCheck size={12} />
                {committing ? '提交中...' : amend ? '修改上次提交' : `提交 (${staged.length})`}
              </button>
            </div>
          </div>
          {commitError && <div className="inline-error">{commitError}</div>}
        </form>

        {totalDirty > 0 && (
          <div className="changes-list-toolbar">
            <span>共 {totalDirty} 项变更</span>
            <div className="changes-toolbar-right">
              {(unstaged.length > 0 || untracked.length > 0) && (
                <button
                  type="button"
                  className="group-action"
                  disabled={busy}
                  onClick={() => void onStage([], true)}
                  title="暂存全部未暂存与未跟踪文件"
                >
                  全部暂存
                </button>
              )}
              <button
                type="button"
                className="icon-btn"
                title={viewAsTree ? '切换为平铺列表' : '切换为目录树'}
                onClick={() => setViewAsTree((v) => !v)}
              >
                {viewAsTree ? <IconList size={12} /> : <IconTree size={12} />}
              </button>
            </div>
          </div>
        )}

        <div className="list-scroll">
          {totalDirty === 0 ? (
            <div className="empty-state compact">
              <div className="empty-title">当前工作区干净</div>
              <div className="empty-sub">没有未提交的修改或未跟踪文件</div>
              <button type="button" className="btn" onClick={onSwitchToHistory}>
                查看提交历史
              </button>
            </div>
          ) : (
            <>
              {conflicted.length > 0 && (
                <section className="file-group">
                  <div className="group-header" onClick={() => toggleSection('conflicted')}>
                    <span className="group-title danger">
                      <span
                        className={`pm-rotate-chevron ${!collapsed.conflicted ? 'is-open' : ''}`}
                      >
                        <IconChevronRight size={12} />
                      </span>
                      合并冲突
                      <span className="count-pill danger">{conflicted.length}</span>
                    </span>
                  </div>
                  <div
                    className="pm-grid-collapse"
                    data-open={!collapsed.conflicted ? 'true' : 'false'}
                    aria-hidden={collapsed.conflicted || undefined}
                  >
                    <div className="pm-grid-collapse-inner">
                      {renderSectionContent('conflicted', conflicted, conflictedTree)}
                    </div>
                  </div>
                </section>
              )}

              <section className="file-group">
                <div className="group-header" onClick={() => toggleSection('staged')}>
                  <span className="group-title">
                    <span className={`pm-rotate-chevron ${!collapsed.staged ? 'is-open' : ''}`}>
                      <IconChevronRight size={12} />
                    </span>
                    已暂存
                    <span className="count-pill">{staged.length}</span>
                  </span>
                  {staged.length > 0 && (
                    <div className="group-header-actions">
                      {onRunAiWorkflow && (
                        <button
                          type="button"
                          className="group-action"
                          disabled={busy}
                          onClick={(e) => {
                            e.stopPropagation();
                            onRunAiWorkflow({
                              kind: 'git_commit_msg',
                              stepContext:
                                stepContext?.segmentId ??
                                (stepContext?.stepId ? `步骤 ${stepContext.stepId}` : null),
                            });
                          }}
                          title="仅读取已暂存 Diff 生成规范中文提交语，自动回填输入框不自动提交"
                        >
                          生成提交语
                        </button>
                      )}
                      <button
                        type="button"
                        className="group-action"
                        disabled={busy}
                        onClick={(e) => {
                          e.stopPropagation();
                          void onUnstage([], true);
                        }}
                      >
                        全部取消
                      </button>
                    </div>
                  )}
                </div>
                <div
                  className="pm-grid-collapse"
                  data-open={!collapsed.staged ? 'true' : 'false'}
                  aria-hidden={collapsed.staged || undefined}
                >
                  <div className="pm-grid-collapse-inner">
                    {renderSectionContent('staged', staged, stagedTree)}
                  </div>
                </div>
              </section>

              <section className="file-group">
                <div className="group-header" onClick={() => toggleSection('unstaged')}>
                  <span className="group-title">
                    <span className={`pm-rotate-chevron ${!collapsed.unstaged ? 'is-open' : ''}`}>
                      <IconChevronRight size={12} />
                    </span>
                    未暂存
                    <span className="count-pill">{unstaged.length}</span>
                  </span>
                  {unstaged.length > 0 && (
                    <button
                      type="button"
                      className="group-action"
                      disabled={busy}
                      onClick={(e) => {
                        e.stopPropagation();
                        void onStage(
                          unstaged.map((f) => f.path),
                          false,
                        );
                      }}
                    >
                      暂存本组
                    </button>
                  )}
                </div>
                <div
                  className="pm-grid-collapse"
                  data-open={!collapsed.unstaged ? 'true' : 'false'}
                  aria-hidden={collapsed.unstaged || undefined}
                >
                  <div className="pm-grid-collapse-inner">
                    {renderSectionContent('unstaged', unstaged, unstagedTree)}
                  </div>
                </div>
              </section>

              <section className="file-group">
                <div className="group-header" onClick={() => toggleSection('untracked')}>
                  <span className="group-title">
                    <span
                      className={`pm-rotate-chevron ${!collapsed.untracked ? 'is-open' : ''}`}
                    >
                      <IconChevronRight size={12} />
                    </span>
                    未跟踪
                    <span className="count-pill">{untracked.length}</span>
                  </span>
                  {untracked.length > 0 && (
                    <button
                      type="button"
                      className="group-action"
                      disabled={busy}
                      onClick={(e) => {
                        e.stopPropagation();
                        void onStage(
                          untracked.map((f) => f.path),
                          false,
                        );
                      }}
                    >
                      暂存本组
                    </button>
                  )}
                </div>
                <div
                  className="pm-grid-collapse"
                  data-open={!collapsed.untracked ? 'true' : 'false'}
                  aria-hidden={collapsed.untracked || undefined}
                >
                  <div className="pm-grid-collapse-inner">
                    {renderSectionContent('untracked', untracked, untrackedTree)}
                  </div>
                </div>
              </section>
            </>
          )}
        </div>
      </aside>

      <main className="detail-pane">
        <DiffViewer
          diff={diff}
          loading={diffLoading}
          error={diffError}
          diffMode={diffMode}
          ignoreWhitespace={ignoreWhitespace}
          extraHeaderActions={extraDiffActions}
          onChangeDiffMode={onChangeDiffMode}
          onToggleIgnoreWhitespace={onToggleIgnoreWhitespace}
          onViewFileHistory={onViewFileHistory}
        />
      </main>
    </div>
  );
};
