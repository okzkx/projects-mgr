import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { ChatContextChipInput } from '../../types/ai';
import type { FilesReadDto, NavigationTarget } from '../../types/files';
import { escapeHtml, highlightCode } from '../steps/highlight';
import { renderMarkdownSafe, resolveRelativeDocPath } from '../steps/markdown';
import { useTransientFlag } from '../../utils/usePresence';
import {
  IconBranch,
  IconClose,
  IconEdit,
  IconExplorer,
  IconRefresh,
  IconSave,
  IconSearch,
  IconSplit,
  IconSteps,
  IconWrap,
} from './FilesIcons';

export type FileViewMode = 'code' | 'preview' | 'table' | 'edit';

export interface OpenFileTab {
  relPath: string;
  name: string;
  loading: boolean;
  error: string | null;
  data: FilesReadDto | null;
  viewMode: FileViewMode;
  draft: string | null;
  saving: boolean;
  conflictDiskMtime: number | null;
  focusLine: number | null;
  focusNonce: number;
}

interface FileViewerProps {
  repoPath: string;
  tabs: OpenFileTab[];
  activeRelPath: string | null;
  transport: ProjectsMgrTransport;
  isGitRepo: boolean;
  gitBadgeForActive?: string | null;
  compactMode?: boolean;
  onSelectTab: (relPath: string) => void;
  onCloseTab: (relPath: string) => void;
  onChangeViewMode: (relPath: string, mode: FileViewMode) => void;
  onDraftChange: (relPath: string, nextText: string) => void;
  onDiscardDraft: (relPath: string) => void;
  onSaveTab: (relPath: string, forceOverwrite?: boolean) => Promise<boolean | void>;
  onReloadTab: (relPath: string) => Promise<void>;
  onRevealInExplorer: (relPath: string) => void;
  onOpenLocalFile: (relPath: string, line?: number | null) => void;
  onNavigateSteps?: (target: NavigationTarget) => void;
  onNavigateGitFileHistory?: (relPath: string) => void;
  onNavigateGitChangeFile?: (relPath: string) => void;
  onOpenInSplit?: (relPath: string, line?: number | null) => void;
  onOpenHostFile?: (relPath: string) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function parseDelimitedTable(
  content: string,
  delimiter: string,
  maxRows = 400,
): { rows: string[][]; truncated: boolean } {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;
  let truncated = false;

  for (let i = 0; i < content.length; i += 1) {
    const ch = content[i];
    if (inQuotes) {
      if (ch === '"') {
        if (content[i + 1] === '"') {
          field += '"';
          i += 1;
        } else {
          inQuotes = false;
        }
      } else {
        field += ch;
      }
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === delimiter) {
      row.push(field);
      field = '';
    } else if (ch === '\r' || ch === '\n') {
      if (ch === '\r' && content[i + 1] === '\n') i += 1;
      row.push(field);
      field = '';
      if (row.some((c) => c.length > 0)) {
        rows.push(row);
        if (rows.length >= maxRows) {
          truncated = true;
          break;
        }
      }
      row = [];
    } else {
      field += ch;
    }
  }
  if (!truncated && (field.length > 0 || row.length > 0)) {
    row.push(field);
    rows.push(row);
  }
  return { rows, truncated };
}

export const FileViewer: React.FC<FileViewerProps> = ({
  repoPath,
  tabs,
  activeRelPath,
  transport,
  isGitRepo,
  gitBadgeForActive,
  compactMode = false,
  onSelectTab,
  onCloseTab,
  onChangeViewMode,
  onDraftChange,
  onDiscardDraft,
  onSaveTab,
  onReloadTab,
  onRevealInExplorer,
  onOpenLocalFile,
  onNavigateSteps,
  onNavigateGitFileHistory,
  onNavigateGitChangeFile,
  onOpenInSplit,
  onOpenHostFile,
  onAttachAiContext,
}) => {
  const [wordWrap, setWordWrap] = useState(false);
  const [imgZoom100, setImgZoom100] = useState(false);
  const [findOpen, setFindOpen] = useState(false);
  const [findQuery, setFindQuery] = useState('');
  const [findCursor, setFindCursor] = useState(0);
  const [justSaved, triggerJustSaved] = useTransientFlag(1400);
  const savedRelPathRef = useRef<string | null>(null);

  const mdRef = useRef<HTMLDivElement | null>(null);
  const codeWrapRef = useRef<HTMLDivElement | null>(null);
  const findInputRef = useRef<HTMLInputElement | null>(null);

  const handleSaveWithFeedback = useCallback(
    async (relPath: string, forceOverwrite = false) => {
      const ok = await onSaveTab(relPath, forceOverwrite);
      if (ok !== false) {
        savedRelPathRef.current = relPath;
        triggerJustSaved();
      }
    },
    [onSaveTab, triggerJustSaved],
  );

  const activeTab = useMemo(
    () => tabs.find((t) => t.relPath === activeRelPath) ?? tabs[0] ?? null,
    [activeRelPath, tabs],
  );

  const data = activeTab?.data ?? null;
  const isDirty = Boolean(
    activeTab &&
      activeTab.draft !== null &&
      data?.content !== null &&
      data?.content !== undefined &&
      activeTab.draft !== data.content,
  );

  // 文件内快捷键：Ctrl+S 保存 / Ctrl+F 查找
  useEffect(() => {
    if (!activeTab) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey) {
        const k = e.key.toLowerCase();
        if (k === 's' && activeTab.viewMode === 'edit' && isDirty) {
          e.preventDefault();
          void handleSaveWithFeedback(activeTab.relPath, false);
        } else if (k === 'f') {
          e.preventDefault();
          setFindOpen(true);
          window.setTimeout(() => findInputRef.current?.focus(), 20);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeTab, handleSaveWithFeedback, isDirty]);

  // 定位并滚至指定高亮行
  useEffect(() => {
    if (!activeTab?.focusLine || activeTab.viewMode !== 'code') return;
    const lineNo = activeTab.focusLine;
    const timer = window.setTimeout(() => {
      const container = codeWrapRef.current;
      if (!container) return;
      const row = container.querySelector<HTMLElement>(`[data-line-no="${lineNo}"]`);
      if (row) {
        row.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
    }, 60);
    return () => window.clearTimeout(timer);
  }, [activeTab?.focusLine, activeTab?.focusNonce, activeTab?.relPath, activeTab?.viewMode]);

  const rawLines = useMemo(() => {
    if (!data?.content) return [];
    return data.content.replace(/\r\n/g, '\n').split('\n');
  }, [data?.content]);

  const highlightedLines = useMemo(() => {
    if (!activeTab || !data?.content || activeTab.viewMode !== 'code') return [];
    const maxHighlight = 3500;
    const lines = rawLines;
    if (lines.length > maxHighlight) {
      return lines.map((l) => escapeHtml(l));
    }
    return lines.map((l) => highlightCode(l, data.language));
  }, [activeTab, data?.content, data?.language, rawLines]);

  const findMatches = useMemo(() => {
    const q = findQuery.trim().toLowerCase();
    if (!findOpen || !q || rawLines.length === 0) return [];
    const hitLines: number[] = [];
    for (let i = 0; i < rawLines.length; i += 1) {
      if (rawLines[i].toLowerCase().includes(q)) {
        hitLines.push(i + 1);
      }
    }
    return hitLines;
  }, [findOpen, findQuery, rawLines]);

  useEffect(() => {
    setFindCursor(0);
  }, [findQuery, activeTab?.relPath]);

  const scrollToLine = useCallback((lineNo: number) => {
    const row = codeWrapRef.current?.querySelector<HTMLElement>(`[data-line-no="${lineNo}"]`);
    if (row) row.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, []);

  const renderedMd = useMemo(() => {
    if (!activeTab || !data?.content || data.kind !== 'markdown' || activeTab.viewMode !== 'preview') {
      return null;
    }
    return renderMarkdownSafe(data.content);
  }, [activeTab, data?.content, data?.kind]);

  // 异步安全加载 Markdown 内的本地图片
  useEffect(() => {
    if (!data || !renderedMd || renderedMd.localImages.length === 0) return;
    let cancelled = false;
    const el = mdRef.current;
    if (!el) return;
    for (const href of renderedMd.localImages) {
      void transport
        .stepsReadLocalAsset({ repoPath, baseRelPath: data.relPath, assetHref: href })
        .then((url) => {
          if (cancelled || !el || !url) return;
          el.querySelectorAll<HTMLImageElement>('img[data-local-img]').forEach((img) => {
            if (img.getAttribute('data-local-img') === href) {
              img.src = url;
              img.classList.remove('md-img-loading');
            }
          });
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [data, renderedMd, repoPath, transport]);

  const csvData = useMemo(() => {
    if (!activeTab || !data?.content || data.kind !== 'csv' || activeTab.viewMode !== 'table') {
      return null;
    }
    return parseDelimitedTable(data.content, data.delimiter || ',');
  }, [activeTab, data?.content, data?.delimiter, data?.kind]);

  const handleMdClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement | null;
    if (!target || !data) return;
    const copyBtn = target.closest<HTMLButtonElement>('.md-code-copy');
    if (copyBtn && renderedMd) {
      const code = renderedMd.codeBlocks[Number(copyBtn.dataset.copyIdx)];
      if (typeof code === 'string' && navigator.clipboard) {
        void navigator.clipboard.writeText(code).then(() => {
          copyBtn.textContent = '已复制';
          window.setTimeout(() => {
            copyBtn.textContent = '复制';
          }, 1200);
        });
      }
      return;
    }
    const localLink = target.closest<HTMLAnchorElement>('a.md-local-link');
    if (localLink) {
      e.preventDefault();
      const href = localLink.getAttribute('data-local-href') || '';
      const next = resolveRelativeDocPath(data.relPath, href);
      if (next) onOpenLocalFile(next, null);
    }
  };

  if (tabs.length === 0 || !activeTab) {
    return (
      <div className="fv-empty">
        <div className="fv-empty-title">选择一个文件开始浏览或编辑</div>
        <div className="fv-empty-hint">
          支持代码高亮、Markdown 渲染、CSV 表格、图片预览、<code>Ctrl+S</code> 防覆盖保存，以及{' '}
          <code>Ctrl+P</code> 快速定位与 <code>Ctrl+Shift+F</code> 全文搜索。
        </div>
      </div>
    );
  }

  const canEdit =
    data !== null &&
    data.kind !== 'binary' &&
    data.kind !== 'too_large' &&
    data.content !== null &&
    (data.kind !== 'image' || data.ext === 'svg');

  return (
    <div className="fv-root">
      {/* 多标签条 */}
      <div className="fv-tabs" role="tablist">
        {tabs.map((t) => {
          const dirty =
            t.draft !== null && t.data?.content !== null && t.draft !== t.data?.content;
          const active = t.relPath === activeTab.relPath;
          return (
            <div
              key={t.relPath}
              role="tab"
              aria-selected={active}
              className={`fv-tab ${active ? 'is-active' : ''}`}
              title={t.relPath}
              onClick={() => onSelectTab(t.relPath)}
            >
              <span className="fv-tab-name">{t.name}</span>
              {dirty && <span className="fv-dirty-dot" title="有未保存改动" />}
              <button
                type="button"
                className="fv-tab-close"
                aria-label={`关闭 ${t.name}`}
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(t.relPath);
                }}
              >
                <IconClose size={11} />
              </button>
            </div>
          );
        })}
      </div>

      {/* 文件操作工具栏 */}
      <div className="fv-toolbar">
        <div className="fv-path-meta">
          <span className="fv-relpath" title={activeTab.relPath}>
            {activeTab.relPath}
          </span>
          {data && (
            <span className="fv-meta-pill">
              {data.kindLabel} · {formatSize(data.sizeBytes)}
              {data.lineCount > 0 ? ` · ${data.lineCount} 行` : ''}
            </span>
          )}
        </div>

        <div className="fv-actions">
          {/* 视图模式切换 */}
          {data && (
            <div className="fv-mode-group">
              {data.kind === 'markdown' && (
                <button
                  type="button"
                  className={`fv-mode-btn ${activeTab.viewMode === 'preview' ? 'is-active' : ''}`}
                  onClick={() => onChangeViewMode(activeTab.relPath, 'preview')}
                >
                  预览
                </button>
              )}
              {data.kind === 'csv' && (
                <button
                  type="button"
                  className={`fv-mode-btn ${activeTab.viewMode === 'table' ? 'is-active' : ''}`}
                  onClick={() => onChangeViewMode(activeTab.relPath, 'table')}
                >
                  表格
                </button>
              )}
              {data.kind === 'image' && (
                <button
                  type="button"
                  className={`fv-mode-btn ${activeTab.viewMode === 'preview' ? 'is-active' : ''}`}
                  onClick={() => onChangeViewMode(activeTab.relPath, 'preview')}
                >
                  图像
                </button>
              )}
              {data.content !== null && (
                <button
                  type="button"
                  className={`fv-mode-btn ${activeTab.viewMode === 'code' ? 'is-active' : ''}`}
                  onClick={() => onChangeViewMode(activeTab.relPath, 'code')}
                >
                  源码
                </button>
              )}
              {canEdit && (
                <button
                  type="button"
                  className={`fv-mode-btn ${activeTab.viewMode === 'edit' ? 'is-active' : ''}`}
                  onClick={() => onChangeViewMode(activeTab.relPath, 'edit')}
                >
                  <IconEdit size={11} />
                  <span>编辑</span>
                </button>
              )}
            </div>
          )}

          {activeTab.viewMode === 'edit' && (
            <>
              <button
                type="button"
                className={`fv-btn fv-save-btn is-primary ${
                  justSaved && savedRelPathRef.current === activeTab.relPath && !isDirty && !activeTab.saving
                    ? 'pm-action-succeeded'
                    : ''
                }`}
                disabled={!isDirty || activeTab.saving}
                onClick={() => void handleSaveWithFeedback(activeTab.relPath, false)}
                title="保存改动（Ctrl+S，带外部改动防覆盖校验）"
              >
                {justSaved && savedRelPathRef.current === activeTab.relPath && !isDirty && !activeTab.saving ? (
                  <span>✓ 已保存</span>
                ) : (
                  <>
                    <IconSave size={12} />
                    <span>{activeTab.saving ? '保存中...' : '保存'}</span>
                  </>
                )}
              </button>
              {isDirty && (
                <button
                  type="button"
                  className="fv-btn"
                  onClick={() => onDiscardDraft(activeTab.relPath)}
                >
                  撤销改动
                </button>
              )}
            </>
          )}

          {onAttachAiContext && data?.content && (
            <button
              type="button"
              className="pm-ai-attach-btn"
              onClick={() => {
                const sel = window.getSelection()?.toString().trim() ?? '';
                const isSel = sel.length > 0;
                onAttachAiContext({
                  id: isSel ? `sel:${activeTab.relPath}:${sel.slice(0, 32)}` : `file:${activeTab.relPath}`,
                  kind: isSel ? 'code_selection' : 'file',
                  label: isSel ? `${activeTab.name}（选区）` : activeTab.relPath,
                  detail: activeTab.focusLine
                    ? `${activeTab.relPath}:${activeTab.focusLine}`
                    : activeTab.relPath,
                  content: isSel ? sel : data.content ?? '',
                });
              }}
              title="将当前选中代码或完整文件内容一键带入 AI 上下文对话"
            >
              + AI
            </button>
          )}

          {data?.stepsBackTarget && onNavigateSteps && (
            <button
              type="button"
              className="fv-btn is-warm"
              onClick={() => onNavigateSteps(data.stepsBackTarget!)}
              title="回到该文档在开发步骤看板中的对应步骤或分段"
            >
              <IconSteps size={12} />
              <span>回到步骤看板</span>
            </button>
          )}

          {isGitRepo && gitBadgeForActive && onNavigateGitChangeFile && (
            <button
              type="button"
              className="fv-btn"
              onClick={() => onNavigateGitChangeFile(activeTab.relPath)}
              title="跳转到 Git 本地变更查看本文件 Diff"
            >
              <IconBranch size={12} />
              <span>本地 Diff</span>
            </button>
          )}

          {isGitRepo && onNavigateGitFileHistory && (
            <button
              type="button"
              className="fv-btn"
              onClick={() => onNavigateGitFileHistory(activeTab.relPath)}
              title="在 Git 历史中按此文件路径过滤提交记录"
            >
              <IconBranch size={12} />
              <span>Git 历史</span>
            </button>
          )}

          {!compactMode && onOpenInSplit && (
            <button
              type="button"
              className="fv-icon-btn"
              onClick={() => onOpenInSplit(activeTab.relPath, activeTab.focusLine)}
              title="在右侧分屏对照打开"
            >
              <IconSplit size={13} />
            </button>
          )}

          <button
            type="button"
            className={`fv-icon-btn ${findOpen ? 'is-active' : ''}`}
            onClick={() => {
              setFindOpen((v) => !v);
              window.setTimeout(() => findInputRef.current?.focus(), 20);
            }}
            title="文件内查找 (Ctrl+F)"
          >
            <IconSearch size={13} />
          </button>

          <button
            type="button"
            className={`fv-icon-btn ${wordWrap ? 'is-active' : ''}`}
            onClick={() => setWordWrap((v) => !v)}
            title="切换自动换行"
          >
            <IconWrap size={13} />
          </button>

          <button
            type="button"
            className="fv-icon-btn"
            onClick={() => void onReloadTab(activeTab.relPath)}
            title="重新从磁盘加载"
          >
            <IconRefresh size={13} />
          </button>

          {onOpenHostFile && (
            <button
              type="button"
              className="fv-btn"
              onClick={() => onOpenHostFile(activeTab.relPath)}
              title="在宿主 IDE 侧栏中打开此文件"
            >
              <span>侧栏打开</span>
            </button>
          )}

          <button
            type="button"
            className="fv-icon-btn"
            onClick={() => onRevealInExplorer(activeTab.relPath)}
            title="在系统资源管理器中定位"
          >
            <IconExplorer size={13} />
          </button>
        </div>
      </div>

      {/* 外部修改防覆盖冲突条 */}
      {activeTab.conflictDiskMtime !== null && (
        <div className="fv-conflict-banner">
          <span>
            检测到磁盘上的该文件已被外部程序修改，已拦截本次保存以防误覆盖。请选择：
          </span>
          <div className="fv-conflict-btns">
            <button
              type="button"
              className="fv-btn"
              onClick={() => void onReloadTab(activeTab.relPath)}
            >
              重载磁盘版本
            </button>
            <button
              type="button"
              className="fv-btn is-danger"
              onClick={() => void handleSaveWithFeedback(activeTab.relPath, true)}
            >
              强制覆盖保存
            </button>
          </div>
        </div>
      )}

      {/* 文件内查找条 */}
      {findOpen && (
        <div className="fv-find-bar">
          <input
            ref={findInputRef}
            type="text"
            className="fv-find-input"
            placeholder="在当前文件中查找..."
            value={findQuery}
            onChange={(e) => setFindQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                setFindOpen(false);
              } else if (e.key === 'Enter' && findMatches.length > 0) {
                const nextIdx = (findCursor + (e.shiftKey ? -1 : 1) + findMatches.length) % findMatches.length;
                setFindCursor(nextIdx);
                scrollToLine(findMatches[nextIdx]);
              }
            }}
          />
          <span className="fv-find-count">
            {findMatches.length > 0 ? `${findCursor + 1}/${findMatches.length}` : '0 处'}
          </span>
          <button
            type="button"
            className="fv-btn"
            disabled={findMatches.length === 0}
            onClick={() => {
              const next = (findCursor - 1 + findMatches.length) % findMatches.length;
              setFindCursor(next);
              scrollToLine(findMatches[next]);
            }}
          >
            上一个
          </button>
          <button
            type="button"
            className="fv-btn"
            disabled={findMatches.length === 0}
            onClick={() => {
              const next = (findCursor + 1) % findMatches.length;
              setFindCursor(next);
              scrollToLine(findMatches[next]);
            }}
          >
            下一个
          </button>
          <button
            type="button"
            className="fv-icon-btn"
            onClick={() => setFindOpen(false)}
            aria-label="关闭查找"
          >
            <IconClose size={12} />
          </button>
        </div>
      )}

      {/* 内容展示区 */}
      <div className="fv-body">
        {activeTab.loading ? (
          <div className="files-muted-box">正在加载文件内容...</div>
        ) : activeTab.error ? (
          <div className="files-error-box">无法打开文件：{activeTab.error}</div>
        ) : !data ? null : data.kind === 'binary' ? (
          <div className="fv-binary-box">
            <div className="fv-binary-title">二进制文件（不支持文本预览）</div>
            <div className="fv-binary-meta">
              {data.name} · {formatSize(data.sizeBytes)}
            </div>
            <button
              type="button"
              className="fv-btn"
              onClick={() => onRevealInExplorer(activeTab.relPath)}
            >
              在系统资源管理器中定位
            </button>
          </div>
        ) : activeTab.viewMode === 'edit' && canEdit ? (
          <textarea
            className={`fv-editor ${wordWrap ? 'is-wrap' : ''}`}
            spellCheck={false}
            value={activeTab.draft ?? data.content ?? ''}
            onChange={(e) => onDraftChange(activeTab.relPath, e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Tab') {
                e.preventDefault();
                const ta = e.currentTarget;
                const start = ta.selectionStart;
                const end = ta.selectionEnd;
                const cur = ta.value;
                const next = `${cur.slice(0, start)}  ${cur.slice(end)}`;
                onDraftChange(activeTab.relPath, next);
                window.requestAnimationFrame(() => {
                  ta.selectionStart = ta.selectionEnd = start + 2;
                });
              }
            }}
          />
        ) : data.kind === 'image' && activeTab.viewMode === 'preview' ? (
          <div className="fv-image-stage">
            <div className="fv-image-bar">
              <button
                type="button"
                className="fv-btn"
                onClick={() => setImgZoom100((v) => !v)}
              >
                {imgZoom100 ? '适应窗口' : '100% 原始尺寸'}
              </button>
            </div>
            <div className="fv-image-canvas">
              {data.imageDataUrl ? (
                <img
                  src={data.imageDataUrl}
                  alt={data.name}
                  className={imgZoom100 ? 'is-raw' : 'is-fit'}
                />
              ) : (
                <div className="files-muted-box">图片超过 8 MB 预览上限，请在资源管理器中查看。</div>
              )}
            </div>
          </div>
        ) : data.kind === 'markdown' && activeTab.viewMode === 'preview' && renderedMd ? (
          <div className="fv-md-scroll">
            <article
              ref={mdRef}
              className="fv-md-body"
              onClick={handleMdClick}
              dangerouslySetInnerHTML={{ __html: renderedMd.html }}
            />
          </div>
        ) : data.kind === 'csv' && activeTab.viewMode === 'table' && csvData ? (
          <div className="fv-csv-scroll">
            {csvData.truncated && (
              <div className="fv-trunc-banner">表格行数较多，当前预览前 400 行。</div>
            )}
            <table className="fv-csv-table">
              {csvData.rows.length > 0 && (
                <thead>
                  <tr>
                    <th className="fv-csv-idx">#</th>
                    {csvData.rows[0].map((cell, ci) => (
                      <th key={ci}>{cell}</th>
                    ))}
                  </tr>
                </thead>
              )}
              <tbody>
                {csvData.rows.slice(1).map((row, ri) => (
                  <tr key={ri}>
                    <td className="fv-csv-idx">{ri + 1}</td>
                    {row.map((cell, ci) => (
                      <td key={ci}>{cell}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="fv-code-scroll" ref={codeWrapRef}>
            {data.truncated && (
              <div className="fv-trunc-banner">
                超大文本（{formatSize(data.sizeBytes)}），为保护内存仅只读展示前 512 KB。
              </div>
            )}
            <table className={`fv-code-table ${wordWrap ? 'is-wrap' : ''}`}>
              <tbody>
                {highlightedLines.map((html, idx) => {
                  const lineNo = idx + 1;
                  const isFocus = activeTab.focusLine === lineNo;
                  const isFindHit = findMatches.includes(lineNo);
                  return (
                    <tr
                      key={lineNo}
                      data-line-no={lineNo}
                      className={`${isFocus ? 'is-focus-line' : ''} ${isFindHit ? 'is-find-hit' : ''}`}
                    >
                      <td className="fv-line-no">{lineNo}</td>
                      <td
                        className="fv-line-code hljs"
                        dangerouslySetInnerHTML={{ __html: html || '&nbsp;' }}
                      />
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
