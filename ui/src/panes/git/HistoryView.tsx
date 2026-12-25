import React, { useEffect, useMemo, useState } from 'react';
import { useContextMenu, type ContextMenuEntry } from '../../components/ContextMenu';
import {
  IconBranch,
  IconFiles,
  IconLocate,
  IconSplit,
  IconTerminal,
} from '../../components/Icons';
import type { ChatContextChipInput } from '../../types/ai';
import type {
  GitCommitDetailDto,
  GitCommitFileDto,
  GitCommitSummaryDto,
  GitParsedDiffDto,
  GitRepoOverviewDto,
} from '../../types/git';
import {
  CommitGraphSvg,
  computeGraphWidth,
  RefPillList,
  WORKBENCH_GRAPH_GEO,
} from './CommitGraphRow';
import { DiffViewer } from './DiffViewer';
import { FileChangesTree } from './FileChangesTree';
import { buildFileTree, normalizeCommitFiles } from './fileTree';
import { buildCommitGraph } from './graph';
import {
  IconCheck,
  IconCopy,
  IconHistory,
  IconList,
  IconMerge,
  IconSearch,
  IconTree,
  IconX,
} from './GitIcons';
import type { MergeChainCutoff } from './MergeChainDialog';

interface HistoryViewProps {
  overview: GitRepoOverviewDto | null;
  commits: GitCommitSummaryDto[];
  hasMore: boolean;
  loadingHistory: boolean;
  refFilter: string;
  searchQuery: string;
  fileFilter: string;
  selectedHash: string | null;
  commitDetail: GitCommitDetailDto | null;
  detailLoading: boolean;
  selectedFile: GitCommitFileDto | null;
  diff: GitParsedDiffDto | null;
  diffLoading: boolean;
  diffError: string | null;
  diffMode: 'unified' | 'split';
  ignoreWhitespace: boolean;
  onApplyFilters: (next: { ref?: string; search?: string; filePath?: string }) => void;
  onLoadMore: () => void;
  onSelectCommit: (hash: string) => void;
  onSelectCommitFile: (file: GitCommitFileDto) => void;
  onChangeDiffMode: (mode: 'unified' | 'split') => void;
  onToggleIgnoreWhitespace: () => void;
  onOpenMergeChain?: (cutoff?: MergeChainCutoff | null) => void;
  onJumpToStep?: (stepId: number, segmentId?: string | null, taskId?: string | null) => void;
  onJumpToFile?: (relPath: string, openInSplit?: boolean) => void;
  onRevealFileInExplorer?: (relPath: string) => void;
  onOpenTerminalForFile?: (relPath: string) => void;
  onCopyRelPath?: (relPath: string) => void;
  onCopyAbsPath?: (relPath: string) => void;
  onCopyText?: (text: string, label: string) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
}

function statusTone(status: string): string {
  const s = status[0];
  if (s === 'A') return 'st-add';
  if (s === 'D') return 'st-del';
  if (s === 'R' || s === 'C') return 'st-rename';
  return 'st-mod';
}

function splitPath(p: string) {
  const idx = p.lastIndexOf('/');
  if (idx === -1) return { dir: '', base: p };
  return { dir: p.slice(0, idx + 1), base: p.slice(idx + 1) };
}

export const HistoryView: React.FC<HistoryViewProps> = ({
  overview,
  commits,
  hasMore,
  loadingHistory,
  refFilter,
  searchQuery,
  fileFilter,
  selectedHash,
  commitDetail,
  detailLoading,
  selectedFile,
  diff,
  diffLoading,
  diffError,
  diffMode,
  ignoreWhitespace,
  onApplyFilters,
  onLoadMore,
  onSelectCommit,
  onSelectCommitFile,
  onChangeDiffMode,
  onToggleIgnoreWhitespace,
  onOpenMergeChain,
  onJumpToStep,
  onJumpToFile,
  onRevealFileInExplorer,
  onOpenTerminalForFile,
  onCopyRelPath,
  onCopyAbsPath,
  onCopyText,
  onAttachAiContext,
}) => {
  const { openContextMenu } = useContextMenu();
  const [searchDraft, setSearchDraft] = useState(searchQuery);
  const [copiedHash, setCopiedHash] = useState(false);
  const [filesAsTree, setFilesAsTree] = useState(true);
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(() => new Set());

  useEffect(() => {
    setSearchDraft(searchQuery);
  }, [searchQuery]);

  const graphRows = useMemo(
    () =>
      buildCommitGraph(commits, {
        headHash: overview?.headFullHash || overview?.headHash,
      }),
    [commits, overview?.headFullHash, overview?.headHash],
  );

  const graphWidth = useMemo(
    () => computeGraphWidth(graphRows, WORKBENCH_GRAPH_GEO),
    [graphRows],
  );

  const commitFileTreeNodes = useMemo(
    () => (commitDetail ? buildFileTree(normalizeCommitFiles(commitDetail.files)) : []),
    [commitDetail],
  );

  const commitFileByPath = useMemo(() => {
    const map = new Map<string, GitCommitFileDto>();
    if (commitDetail) {
      for (const f of commitDetail.files) map.set(f.path, f);
    }
    return map;
  }, [commitDetail]);

  const handleCopySha = async (sha: string) => {
    try {
      await navigator.clipboard.writeText(sha);
      setCopiedHash(true);
      window.setTimeout(() => setCopiedHash(false), 1400);
    } catch {
      // Clipboard API unavailable
    }
  };

  const openCommitContextMenu = (e: React.MouseEvent, commit: GitCommitSummaryDto) => {
    const copy = (text: string, label: string) => {
      if (onCopyText) {
        onCopyText(text, label);
      } else {
        void navigator.clipboard?.writeText(text);
      }
    };
    const items: ContextMenuEntry[] = [
      { kind: 'header', id: 'git-commit-head', label: commit.shortHash, subtitle: commit.subject },
      {
        kind: 'item',
        id: 'git-commit-copy-full',
        label: '复制完整 SHA',
        icon: <IconCopy size={12} />,
        onSelect: () => copy(commit.hash, '提交 SHA'),
      },
      {
        kind: 'item',
        id: 'git-commit-copy-short',
        label: '复制短 SHA',
        icon: <IconCopy size={12} />,
        onSelect: () => copy(commit.shortHash, '短 SHA'),
      },
      {
        kind: 'item',
        id: 'git-commit-copy-subj',
        label: '复制提交标题',
        icon: <IconCopy size={12} />,
        onSelect: () => copy(commit.subject, '提交标题'),
      },
    ];
    openContextMenu(e, items, { ariaLabel: `提交 ${commit.shortHash} 操作菜单` });
  };

  const openCommitFileMenu = (e: React.MouseEvent, f: GitCommitFileDto) => {
    const { base } = splitPath(f.path);
    const items: ContextMenuEntry[] = [
      { kind: 'header', id: 'git-cf-head', label: base, subtitle: f.path },
    ];
    if (onJumpToFile) {
      items.push(
        {
          kind: 'item',
          id: 'git-cf-open',
          label: '在文件与预览中打开',
          icon: <IconFiles size={13} />,
          onSelect: () => onJumpToFile(f.path, false),
        },
        {
          kind: 'item',
          id: 'git-cf-open-split',
          label: '在右侧分屏打开',
          icon: <IconSplit size={13} />,
          onSelect: () => onJumpToFile(f.path, true),
        },
        { kind: 'separator', id: 'git-cf-sep-os' },
      );
    }
    if (onRevealFileInExplorer) {
      items.push({
        kind: 'item',
        id: 'git-cf-reveal',
        label: '在资源管理器中定位',
        icon: <IconLocate size={13} />,
        onSelect: () => onRevealFileInExplorer(f.path),
      });
    }
    if (onOpenTerminalForFile) {
      items.push({
        kind: 'item',
        id: 'git-cf-terminal',
        label: '在所在目录打开终端',
        icon: <IconTerminal size={13} />,
        onSelect: () => onOpenTerminalForFile(f.path),
      });
    }
    if (onCopyRelPath || onCopyAbsPath) {
      items.push({ kind: 'separator', id: 'git-cf-sep-copy' });
      if (onCopyRelPath) {
        items.push({
          kind: 'item',
          id: 'git-cf-copy-rel',
          label: '复制相对路径',
          icon: <IconCopy size={12} />,
          onSelect: () => onCopyRelPath(f.path),
        });
      }
      if (onCopyAbsPath) {
        items.push({
          kind: 'item',
          id: 'git-cf-copy-abs',
          label: '复制绝对路径',
          icon: <IconCopy size={12} />,
          onSelect: () => onCopyAbsPath(f.path),
        });
      }
    }
    items.push(
      { kind: 'separator', id: 'git-cf-sep-filter' },
      {
        kind: 'item',
        id: 'git-cf-filter-history',
        label: '按此文件筛选提交历史',
        icon: <IconBranch size={13} />,
        onSelect: () => onApplyFilters({ ref: refFilter, search: searchDraft, filePath: f.path }),
      },
    );
    openContextMenu(e, items, { ariaLabel: `${base} 提交文件操作菜单` });
  };

  return (
    <div className="workbench-split history-layout">
      <aside className="side-list-pane history-list-pane">
        <div className="history-filters">
          <form
            className="search-box"
            onSubmit={(e) => {
              e.preventDefault();
              onApplyFilters({ ref: refFilter, search: searchDraft, filePath: fileFilter });
            }}
          >
            <IconSearch size={13} className="search-icon" />
            <input
              type="text"
              className="search-input"
              value={searchDraft}
              onChange={(e) => setSearchDraft(e.target.value)}
              placeholder="搜提交信息 / 短 Hash..."
            />
            {searchDraft && (
              <button
                type="button"
                className="icon-btn"
                title="清除搜索"
                onClick={() => {
                  setSearchDraft('');
                  onApplyFilters({ ref: refFilter, search: '', filePath: fileFilter });
                }}
              >
                <IconX size={11} />
              </button>
            )}
          </form>

          <select
            className="ref-select mono"
            value={refFilter}
            aria-label="筛选分支"
            onChange={(e) =>
              onApplyFilters({ ref: e.target.value, search: searchDraft, filePath: fileFilter })
            }
          >
            <option value="">全部分支</option>
            <option value="HEAD">当前 HEAD</option>
            {overview && overview.localBranches.length > 0 && (
              <optgroup label="本地分支">
                {overview.localBranches.map((b) => (
                  <option key={`l-${b.name}`} value={b.name}>
                    {b.name}
                  </option>
                ))}
              </optgroup>
            )}
            {overview && overview.remoteBranches.length > 0 && (
              <optgroup label="远程分支">
                {overview.remoteBranches.map((b) => (
                  <option key={`r-${b.name}`} value={b.name}>
                    {b.name}
                  </option>
                ))}
              </optgroup>
            )}
            {overview && overview.tags.length > 0 && (
              <optgroup label="标签">
                {overview.tags.map((t) => (
                  <option key={`t-${t.name}`} value={t.name}>
                    {t.name}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
        </div>

        {fileFilter && (
          <div className="active-filter-chip">
            <IconHistory size={12} />
            <span className="mono filter-file" title={fileFilter}>
              文件历史: {fileFilter}
            </span>
            <button
              type="button"
              className="icon-btn"
              title="清除文件筛选"
              onClick={() => onApplyFilters({ ref: refFilter, search: searchDraft, filePath: '' })}
            >
              <IconX size={11} />
            </button>
          </div>
        )}

        <div className="list-scroll commit-list">
          {loadingHistory && commits.length === 0 ? (
            <div className="empty-state compact">正在加载提交历史...</div>
          ) : graphRows.length === 0 ? (
            <div className="empty-state compact">
              <div className="empty-title">没有匹配的提交</div>
              <div className="empty-sub">尝试清空搜索关键词、切换分支或移除文件路径过滤</div>
            </div>
          ) : (
            <>
              {graphRows.map((row) => {
                const { commit } = row;
                const isSelected = selectedHash === commit.hash;
                return (
                  <div
                    key={commit.hash}
                    className={`commit-row ${isSelected ? 'is-selected' : ''} ${
                      row.isHeadAncestor ? 'is-head-lineage' : 'is-other-branch'
                    }`}
                    style={{ height: WORKBENCH_GRAPH_GEO.rowHeight }}
                    onClick={() => onSelectCommit(commit.hash)}
                    onContextMenu={(e) => openCommitContextMenu(e, commit)}
                    role="button"
                    tabIndex={0}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        onSelectCommit(commit.hash);
                      }
                    }}
                  >
                    <CommitGraphSvg
                      row={row}
                      width={graphWidth}
                      geo={WORKBENCH_GRAPH_GEO}
                    />
                    <div className="commit-cell">
                      <div className="commit-top-line">
                        <RefPillList refs={commit.refs} maxVisible={2} />
                        {commit.stepBadges && commit.stepBadges.length > 0 && onJumpToStep && (
                          <button
                            type="button"
                            className="step-link-pill"
                            onClick={(e) => {
                              e.stopPropagation();
                              const b = commit.stepBadges![0];
                              onJumpToStep(b.stepId, b.segmentId, b.taskId);
                            }}
                            title={`点击回跳至开发步骤：${commit.stepBadges[0].label}`}
                          >
                            {commit.stepBadges[0].label}
                          </button>
                        )}
                        <span className="commit-subject" title={commit.subject}>
                          {commit.subject}
                        </span>
                      </div>
                      <div className="commit-meta-line">
                        <span className="commit-author">{commit.authorName}</span>
                        <span className="commit-dot">·</span>
                        <span className="commit-time">{commit.relDate}</span>
                        <span className="commit-sha mono">{commit.shortHash}</span>
                      </div>
                    </div>
                  </div>
                );
              })}

              {hasMore && (
                <div className="load-more-wrap">
                  <button
                    type="button"
                    className="btn load-more-btn"
                    disabled={loadingHistory}
                    onClick={onLoadMore}
                  >
                    {loadingHistory ? '加载中...' : '加载更多提交'}
                  </button>
                </div>
              )}
            </>
          )}
        </div>
      </aside>

      <main className="detail-pane history-detail-pane">
        {detailLoading && !commitDetail ? (
          <div className="empty-state">正在读取提交详情...</div>
        ) : !commitDetail ? (
          <div className="empty-state">
            <div className="empty-title">在左侧选择一个提交</div>
            <div className="empty-sub">查看完整提交信息、改动文件列表与双模式词级 Diff</div>
          </div>
        ) : (
          <div className="commit-inspector">
            <div className="commit-header-card">
              <div className="commit-header-top">
                <div className="commit-header-title">
                  <h2 className="commit-full-subject">{commitDetail.commit.subject}</h2>
                  {(commitDetail.commit.refs.length > 0 ||
                    (commitDetail.commit.stepBadges && commitDetail.commit.stepBadges.length > 0)) && (
                    <div className="commit-refs-wrap">
                      <RefPillList refs={commitDetail.commit.refs} maxVisible={8} />
                      {commitDetail.commit.stepBadges?.map((b, idx) => (
                        <button
                          key={`${b.kind}-${b.label}-${idx}`}
                          type="button"
                          className="step-link-pill"
                          onClick={() => onJumpToStep?.(b.stepId, b.segmentId, b.taskId)}
                          title={`点击跳回开发步骤看板：${b.label}`}
                        >
                          {b.label}
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                <div className="commit-header-actions">
                  {onAttachAiContext && (
                    <button
                      type="button"
                      className="pm-ai-attach-btn"
                      onClick={() => {
                        const fileSummary = commitDetail.files
                          .map((f) => `${f.status} ${f.path} (+${f.additions}/-${f.deletions})`)
                          .join('\n');
                        const content = [
                          `Commit: ${commitDetail.commit.hash}`,
                          `Author: ${commitDetail.commit.authorName} (${commitDetail.commit.authorDate})`,
                          `Subject: ${commitDetail.commit.subject}`,
                          commitDetail.commit.body ? `\n${commitDetail.commit.body}` : '',
                          fileSummary ? `\nChanged files:\n${fileSummary}` : '',
                        ]
                          .filter(Boolean)
                          .join('\n');
                        onAttachAiContext({
                          id: `commit:${commitDetail.commit.hash}`,
                          kind: 'git_commit',
                          label: `${commitDetail.commit.shortHash} ${commitDetail.commit.subject.slice(0, 24)}`,
                          detail: `${commitDetail.stats.filesChanged} 个文件`,
                          content,
                        });
                      }}
                      title="将本次提交摘要与改动清单一键带入 AI 上下文对话"
                    >
                      + AI
                    </button>
                  )}
                  <button
                    type="button"
                    className="tool-btn mono"
                    onClick={() => void handleCopySha(commitDetail.commit.hash)}
                    title={`复制完整 SHA: ${commitDetail.commit.hash}`}
                  >
                    {copiedHash ? <IconCheck size={12} /> : <IconCopy size={12} />}
                    {commitDetail.commit.shortHash}
                  </button>

                  {onOpenMergeChain && overview?.hasCommits && !overview.isDetached && (
                    <button
                      type="button"
                      className="tool-btn merge-tool-btn"
                      onClick={() => {
                        const row = graphRows.find(
                          (r) => r.commit.hash === commitDetail.commit.hash,
                        );
                        const cutoff =
                          row && row.isHeadAncestor && !row.isHead
                            ? {
                                hash: commitDetail.commit.hash,
                                shortHash: commitDetail.commit.shortHash,
                                subject: commitDetail.commit.subject,
                              }
                            : null;
                        onOpenMergeChain(cutoff);
                      }}
                      title="打开 Merge Chain 灯笼合并弹窗（若选中当前分支的历史祖先提交，将自动设为部分合入截止点）"
                    >
                      <IconMerge size={12} />
                      <span className="btn-label">合并分支</span>
                    </button>
                  )}
                </div>
              </div>

              {commitDetail.commit.body && (
                <pre className="commit-body mono">{commitDetail.commit.body}</pre>
              )}

              <div className="commit-submeta">
                <span>
                  <strong>{commitDetail.commit.authorName}</strong>{' '}
                  <span className="muted">&lt;{commitDetail.commit.authorEmail}&gt;</span>
                </span>
                <span className="muted mono">{commitDetail.commit.authorDate}</span>
                {commitDetail.commit.parents.length > 0 && (
                  <span className="parents-list">
                    <span className="muted">父提交:</span>
                    {commitDetail.commit.parents.map((p) => (
                      <button
                        key={p}
                        type="button"
                        className="parent-link mono"
                        onClick={() => onSelectCommit(p)}
                        title={`查看父提交 ${p}`}
                      >
                        {p.slice(0, 7)}
                      </button>
                    ))}
                  </span>
                )}
              </div>

              <div className="commit-files-strip">
                <div className="strip-summary">
                  <span>改动文件 ({commitDetail.stats.filesChanged})</span>
                  <div className="strip-summary-right">
                    <span className="mono">
                      <span className="stat-add">+{commitDetail.stats.insertions}</span>{' '}
                      <span className="stat-del">-{commitDetail.stats.deletions}</span>
                    </span>
                    <button
                      type="button"
                      className="icon-btn"
                      title={filesAsTree ? '切换为扁平列表' : '切换为目录树'}
                      onClick={() => setFilesAsTree((v) => !v)}
                    >
                      {filesAsTree ? <IconList size={12} /> : <IconTree size={12} />}
                    </button>
                  </div>
                </div>
                <div className="commit-files-list">
                  {commitDetail.files.length === 0 ? (
                    <div className="empty-state compact">
                      <div className="empty-sub">本次提交无文件变更（可能是空提交）</div>
                    </div>
                  ) : filesAsTree ? (
                    <FileChangesTree
                      nodes={commitFileTreeNodes}
                      collapsedDirs={collapsedDirs}
                      selectedPath={selectedFile?.path || null}
                      onToggleDir={(dirId) => {
                        setCollapsedDirs((prev) => {
                          const next = new Set(prev);
                          if (next.has(dirId)) next.delete(dirId);
                          else next.add(dirId);
                          return next;
                        });
                      }}
                      onSelectFile={(item) => {
                        const match = commitFileByPath.get(item.path);
                        if (match) onSelectCommitFile(match);
                      }}
                      onFileContextMenu={(e, item) => {
                        const match = commitFileByPath.get(item.path);
                        if (match) openCommitFileMenu(e, match);
                      }}
                    />
                  ) : (
                    commitDetail.files.map((f) => {
                      const { dir, base } = splitPath(f.path);
                      const isSel = selectedFile?.path === f.path;
                      return (
                        <div
                          key={f.path}
                          className={`file-row compact ${isSel ? 'is-selected' : ''}`}
                          onClick={() => onSelectCommitFile(f)}
                          onContextMenu={(e) => openCommitFileMenu(e, f)}
                          role="button"
                          tabIndex={0}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                              e.preventDefault();
                              onSelectCommitFile(f);
                            }
                          }}
                        >
                          <span className={`status-glyph mono ${statusTone(f.status)}`}>
                            {f.status}
                          </span>
                          <span
                            className="file-label"
                            title={f.origPath ? `${f.origPath} → ${f.path}` : f.path}
                          >
                            <span className="file-base">{base}</span>
                            {dir && <span className="file-dir mono">{dir}</span>}
                          </span>
                          {(f.additions > 0 || f.deletions > 0) && (
                            <span className="file-stats mono">
                              {f.additions > 0 && <span className="stat-add">+{f.additions}</span>}
                              {f.deletions > 0 && <span className="stat-del">-{f.deletions}</span>}
                            </span>
                          )}
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            </div>

            <div className="commit-diff-slot">
              <DiffViewer
                diff={diff}
                loading={diffLoading}
                error={diffError}
                diffMode={diffMode}
                ignoreWhitespace={ignoreWhitespace}
                extraHeaderActions={
                  selectedFile && onJumpToFile ? (
                    <button
                      type="button"
                      className="tool-btn"
                      onClick={(e) => onJumpToFile(selectedFile.path, e.shiftKey)}
                      title="在文件专题中预览或编辑此文件（Shift+点击在右侧分屏打开）"
                    >
                      <span className="btn-label">打开文件</span>
                    </button>
                  ) : null
                }
                onChangeDiffMode={onChangeDiffMode}
                onToggleIgnoreWhitespace={onToggleIgnoreWhitespace}
                onViewFileHistory={(fp) =>
                  onApplyFilters({ ref: refFilter, search: searchDraft, filePath: fp })
                }
              />
            </div>
          </div>
        )}
      </main>
    </div>
  );
};
