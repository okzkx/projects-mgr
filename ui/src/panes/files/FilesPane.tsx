import React, { useCallback, useEffect, useRef, useState } from 'react';
import './files-workbench.css';
import { copyTextToClipboard, joinProjectAbsPath } from '../../components/ContextMenu';
import type { ProjectsMgrTransport } from '../../transport/types';
import type { ChatContextChipInput } from '../../types/ai';
import type {
  FilesEntryDto,
  FilesGitBadgesDto,
  FilesReadDto,
  NavigationTarget,
} from '../../types/files';
import { pathCompareKey } from '../../types/workspace';
import {
  getCachedFilesRootSnapshot,
  setCachedFilesRootSnapshot,
} from '../../utils/topicSnapshotCache';
import { usePresence, useRetainedValue } from '../../utils/usePresence';
import {
  IconClose,
  IconEye,
  IconNewFile,
  IconNewFolder,
  IconRefresh,
  IconSearch,
  IconTree,
} from './FilesIcons';
import { FileTree } from './FileTree';
import { FileViewer, type FileViewMode, type OpenFileTab } from './FileViewer';
import { QuickOpenModal } from './QuickOpenModal';
import { SearchPanel } from './SearchPanel';

export interface FileFocusRequest {
  relPath: string;
  line?: number | null;
  nonce: number;
}

export interface FilesPaneProps {
  projectPath: string;
  transport: ProjectsMgrTransport;
  isActive?: boolean;
  projectChangeNonce: number;
  compactMode?: boolean;
  focusRequest?: FileFocusRequest | null;
  quickOpenNonce?: number;
  contentSearchNonce?: number;
  onCloseSplit?: () => void;
  onNavigateSteps?: (target: NavigationTarget) => void;
  onNavigateGitFileHistory?: (relPath: string) => void;
  onNavigateGitChangeFile?: (relPath: string) => void;
  onOpenInSplit?: (relPath: string, line?: number | null) => void;
  onOpenHostFile?: (relPath: string) => void;
  onFileSaved?: () => void;
  onDirtyCountChange?: (dirtyCount: number) => void;
  onAttachAiContext?: (chip: ChatContextChipInput) => void;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

interface PromptDialogState {
  mode: 'create_file' | 'create_folder' | 'rename';
  parentRelDir: string;
  targetRelPath?: string;
  initialValue: string;
}

function defaultViewModeFor(data: FilesReadDto): FileViewMode {
  if (data.kind === 'markdown' || data.kind === 'image') return 'preview';
  if (data.kind === 'csv') return 'table';
  return 'code';
}

export const FilesPane: React.FC<FilesPaneProps> = ({
  projectPath,
  transport,
  isActive = true,
  projectChangeNonce,
  compactMode = false,
  focusRequest,
  quickOpenNonce = 0,
  contentSearchNonce = 0,
  onCloseSplit,
  onNavigateSteps,
  onNavigateGitFileHistory,
  onNavigateGitChangeFile,
  onOpenInSplit,
  onOpenHostFile,
  onFileSaved,
  onDirtyCountChange,
  onAttachAiContext,
  onToast,
}) => {
  const [sidebarOpen, setSidebarOpen] = useState(!compactMode);
  const [sidebarTab, setSidebarTab] = useState<'tree' | 'search'>('tree');
  const [showHidden, setShowHidden] = useState(true);
  const [rootEntries, setRootEntries] = useState<FilesEntryDto[]>([]);
  const [childrenByDir, setChildrenByDir] = useState<Record<string, FilesEntryDto[]>>({});
  const [expandedDirs, setExpandedDirs] = useState<Set<string>>(new Set());
  const [loadingDirs, setLoadingDirs] = useState<Set<string>>(new Set());
  const [gitBadges, setGitBadges] = useState<FilesGitBadgesDto | null>(null);

  const [tabs, setTabs] = useState<OpenFileTab[]>([]);
  const [activeRelPath, setActiveRelPath] = useState<string | null>(null);
  const [quickOpen, setQuickOpen] = useState(false);
  const [searchFocusNonce, setSearchFocusNonce] = useState(0);
  const [promptDialog, setPromptDialog] = useState<PromptDialogState | null>(null);
  const [promptInput, setPromptInput] = useState('');
  const [promptBusy, setPromptBusy] = useState(false);
  const { mounted: promptMounted, dataState: promptState } = usePresence(
    Boolean(promptDialog),
    150,
  );
  const activePrompt = useRetainedValue(promptDialog);

  const lastProjectKeyRef = useRef<string>('');
  const expandedRef = useRef<Set<string>>(expandedDirs);
  expandedRef.current = expandedDirs;
  const tabsRef = useRef<OpenFileTab[]>(tabs);
  tabsRef.current = tabs;
  const isActiveRef = useRef<boolean>(isActive);
  isActiveRef.current = isActive;
  const pendingDirtyRef = useRef<boolean>(false);
  const rootEntriesRef = useRef<FilesEntryDto[]>(rootEntries);
  rootEntriesRef.current = rootEntries;
  const gitBadgesRef = useRef<FilesGitBadgesDto | null>(gitBadges);
  gitBadgesRef.current = gitBadges;

  // 实时同步未保存编辑器文件数，供桌面端关窗防误关守卫使用
  useEffect(() => {
    if (!onDirtyCountChange) return;
    const dirtyCount = tabs.reduce((acc, t) => {
      const dirty =
        t.draft !== null &&
        t.data?.content !== null &&
        t.data?.content !== undefined &&
        t.draft !== t.data.content;
      return acc + (dirty ? 1 : 0);
    }, 0);
    onDirtyCountChange(dirtyCount);
  }, [onDirtyCountChange, tabs]);

  useEffect(() => {
    return () => {
      onDirtyCountChange?.(0);
    };
  }, [onDirtyCountChange]);

  const loadDirectory = useCallback(
    async (relDir: string, hiddenFlag: boolean) => {
      if (relDir) {
        setLoadingDirs((prev) => new Set(prev).add(relDir));
      }
      try {
        const res = await transport.filesListDir({
          repoPath: projectPath,
          relDir,
          showHidden: hiddenFlag,
        });
        if (!relDir) {
          setRootEntries(res.entries);
          rootEntriesRef.current = res.entries;
          setCachedFilesRootSnapshot(projectPath, {
            rootEntries: res.entries,
            gitBadges: gitBadgesRef.current,
            showHidden: hiddenFlag,
            cachedAtMs: Date.now(),
          });
        } else {
          setChildrenByDir((prev) => ({ ...prev, [relDir]: res.entries }));
        }
      } catch (err) {
        onToast(`读取目录失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      } finally {
        if (relDir) {
          setLoadingDirs((prev) => {
            const next = new Set(prev);
            next.delete(relDir);
            return next;
          });
        }
      }
    },
    [onToast, projectPath, transport],
  );

  const refreshTreeAndBadges = useCallback(
    async (hiddenFlag: boolean) => {
      await Promise.all([
        loadDirectory('', hiddenFlag),
        transport
          .filesGetGitBadges(projectPath)
          .then((badges) => {
            setGitBadges(badges);
            gitBadgesRef.current = badges;
            setCachedFilesRootSnapshot(projectPath, {
              rootEntries: rootEntriesRef.current,
              gitBadges: badges,
              showHidden: hiddenFlag,
              cachedAtMs: Date.now(),
            });
          })
          .catch(() => {}),
        ...Array.from(expandedRef.current).map((dir) => loadDirectory(dir, hiddenFlag)),
      ]);
    },
    [loadDirectory, projectPath, transport],
  );

  // 项目切换时优先命中前端根目录与角标快照秒显，再后台静默刷新
  useEffect(() => {
    const key = pathCompareKey(projectPath);
    if (key !== lastProjectKeyRef.current) {
      lastProjectKeyRef.current = key;
      pendingDirtyRef.current = false;
      const snap = getCachedFilesRootSnapshot(projectPath);
      setRootEntries(snap && snap.showHidden === showHidden ? snap.rootEntries : []);
      setChildrenByDir({});
      setExpandedDirs(new Set());
      setTabs([]);
      setActiveRelPath(null);
      setGitBadges(snap ? snap.gitBadges : null);
      void Promise.all([
        loadDirectory('', showHidden),
        transport
          .filesGetGitBadges(projectPath)
          .then((badges) => {
            setGitBadges(badges);
            gitBadgesRef.current = badges;
            setCachedFilesRootSnapshot(projectPath, {
              rootEntries: rootEntriesRef.current,
              gitBadges: badges,
              showHidden,
              cachedAtMs: Date.now(),
            });
          })
          .catch(() => {}),
      ]);
    }
  }, [loadDirectory, projectPath, showHidden, transport]);

  // 切换隐藏文件显示
  const handleToggleHidden = () => {
    const next = !showHidden;
    setShowHidden(next);
    void refreshTreeAndBadges(next);
  };

  // 文件监听触发时静默刷新已展开目录与 Git 角标（隐藏态记脏防空转，切回可见时再刷新）
  useEffect(() => {
    if (projectChangeNonce === 0) return;
    if (!isActiveRef.current) {
      pendingDirtyRef.current = true;
      return;
    }
    const timer = window.setTimeout(() => {
      void refreshTreeAndBadges(showHidden);
    }, 350);
    return () => window.clearTimeout(timer);
  }, [projectChangeNonce, refreshTreeAndBadges, showHidden]);

  useEffect(() => {
    if (isActive && pendingDirtyRef.current) {
      pendingDirtyRef.current = false;
      void refreshTreeAndBadges(showHidden);
    }
  }, [isActive, refreshTreeAndBadges, showHidden]);

  // 响应外部快捷键触发 Ctrl+P 与 Ctrl+Shift+F
  useEffect(() => {
    if (quickOpenNonce > 0) setQuickOpen(true);
  }, [quickOpenNonce]);

  useEffect(() => {
    if (contentSearchNonce > 0) {
      setSidebarOpen(true);
      setSidebarTab('search');
      setSearchFocusNonce((n) => n + 1);
    }
  }, [contentSearchNonce]);

  const openFile = useCallback(
    async (relPath: string, line?: number | null) => {
      const cleanRel = relPath.replace(/\\/g, '/').replace(/^\/+/, '');
      if (!cleanRel) return;
      const name = cleanRel.split('/').pop() || cleanRel;

      setActiveRelPath(cleanRel);
      const existing = tabsRef.current.find((t) => t.relPath === cleanRel);
      if (existing && existing.data) {
        setTabs((prev) =>
          prev.map((t) =>
            t.relPath === cleanRel
              ? {
                  ...t,
                  focusLine: line ?? t.focusLine,
                  focusNonce: line ? t.focusNonce + 1 : t.focusNonce,
                  viewMode: line && t.data?.content !== null ? 'code' : t.viewMode,
                }
              : t,
          ),
        );
        return;
      }

      setTabs((prev) => {
        if (prev.some((t) => t.relPath === cleanRel)) return prev;
        return [
          ...prev,
          {
            relPath: cleanRel,
            name,
            loading: true,
            error: null,
            data: null,
            viewMode: 'code',
            draft: null,
            saving: false,
            conflictDiskMtime: null,
            focusLine: line ?? null,
            focusNonce: line ? 1 : 0,
          },
        ];
      });

      try {
        const loaded = await transport.filesReadFile({ repoPath: projectPath, relPath: cleanRel });
        const initialMode: FileViewMode =
          line && loaded.content !== null ? 'code' : defaultViewModeFor(loaded);
        setTabs((prev) =>
          prev.map((t) =>
            t.relPath === cleanRel
              ? {
                  ...t,
                  name: loaded.name,
                  loading: false,
                  error: null,
                  data: loaded,
                  viewMode: initialMode,
                  draft: null,
                  conflictDiskMtime: null,
                  focusLine: line ?? t.focusLine,
                  focusNonce: line ? t.focusNonce + 1 : t.focusNonce,
                }
              : t,
          ),
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setTabs((prev) =>
          prev.map((t) =>
            t.relPath === cleanRel ? { ...t, loading: false, error: msg } : t,
          ),
        );
      }
    },
    [projectPath, transport],
  );

  // 响应外部跨专题文件定位跳转（支持行号高亮）
  useEffect(() => {
    if (!focusRequest?.relPath) return;
    void openFile(focusRequest.relPath, focusRequest.line ?? null);
  }, [focusRequest?.line, focusRequest?.nonce, focusRequest?.relPath, openFile]);

  const handleToggleDir = useCallback(
    (relDir: string) => {
      setExpandedDirs((prev) => {
        const next = new Set(prev);
        if (next.has(relDir)) {
          next.delete(relDir);
        } else {
          next.add(relDir);
          if (!childrenByDir[relDir]) {
            void loadDirectory(relDir, showHidden);
          }
        }
        return next;
      });
    },
    [childrenByDir, loadDirectory, showHidden],
  );

  const handleCloseTab = useCallback((relPath: string) => {
    setTabs((prev) => {
      const idx = prev.findIndex((t) => t.relPath === relPath);
      const next = prev.filter((t) => t.relPath !== relPath);
      setActiveRelPath((cur) => {
        if (cur !== relPath) return cur;
        if (next.length === 0) return null;
        return next[Math.min(idx, next.length - 1)].relPath;
      });
      return next;
    });
  }, []);

  const handleChangeViewMode = useCallback((relPath: string, mode: FileViewMode) => {
    setTabs((prev) =>
      prev.map((t) => {
        if (t.relPath !== relPath) return t;
        return {
          ...t,
          viewMode: mode,
          draft: mode === 'edit' && t.draft === null ? (t.data?.content ?? '') : t.draft,
        };
      }),
    );
  }, []);

  const handleDraftChange = useCallback((relPath: string, nextText: string) => {
    setTabs((prev) =>
      prev.map((t) => (t.relPath === relPath ? { ...t, draft: nextText } : t)),
    );
  }, []);

  const handleDiscardDraft = useCallback((relPath: string) => {
    setTabs((prev) =>
      prev.map((t) =>
        t.relPath === relPath
          ? { ...t, draft: t.data?.content ?? null, conflictDiskMtime: null }
          : t,
      ),
    );
  }, []);

  const handleReloadTab = useCallback(
    async (relPath: string) => {
      setTabs((prev) =>
        prev.map((t) => (t.relPath === relPath ? { ...t, loading: true, error: null } : t)),
      );
      try {
        const loaded = await transport.filesReadFile({ repoPath: projectPath, relPath });
        setTabs((prev) =>
          prev.map((t) =>
            t.relPath === relPath
              ? {
                  ...t,
                  loading: false,
                  data: loaded,
                  draft: t.viewMode === 'edit' ? loaded.content : null,
                  conflictDiskMtime: null,
                }
              : t,
          ),
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setTabs((prev) =>
          prev.map((t) => (t.relPath === relPath ? { ...t, loading: false, error: msg } : t)),
        );
      }
    },
    [projectPath, transport],
  );

  const handleSaveTab = useCallback(
    async (relPath: string, forceOverwrite = false): Promise<boolean> => {
      const target = tabsRef.current.find((t) => t.relPath === relPath);
      if (!target || target.draft === null || !target.data) return false;

      setTabs((prev) =>
        prev.map((t) => (t.relPath === relPath ? { ...t, saving: true } : t)),
      );
      try {
        const res = await transport.filesSaveFile({
          repoPath: projectPath,
          relPath,
          content: target.draft,
          expectedMtimeMs: target.data.mtimeMs,
          forceOverwrite,
        });
        if (res.status === 'conflict') {
          setTabs((prev) =>
            prev.map((t) =>
              t.relPath === relPath
                ? { ...t, saving: false, conflictDiskMtime: res.diskMtimeMs ?? Date.now() }
                : t,
            ),
          );
          onToast('保存已拦截：磁盘文件已被外部修改，请先决定重载或强制覆盖。', { tone: 'error' });
          return false;
        } else {
          const savedContent = target.draft;
          const nextMtime = res.newMtimeMs ?? target.data.mtimeMs;
          setTabs((prev) =>
            prev.map((t) =>
              t.relPath === relPath && t.data
                ? {
                    ...t,
                    saving: false,
                    conflictDiskMtime: null,
                    data: {
                      ...t.data,
                      content: savedContent,
                      mtimeMs: nextMtime,
                      lineCount: savedContent ? savedContent.split('\n').length : 0,
                    },
                  }
                : t,
            ),
          );
          onToast(`已保存 ${relPath}`);
          onFileSaved?.();
          void refreshTreeAndBadges(showHidden);
          return true;
        }
      } catch (err) {
        setTabs((prev) =>
          prev.map((t) => (t.relPath === relPath ? { ...t, saving: false } : t)),
        );
        onToast(`保存失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
        return false;
      }
    },
    [onFileSaved, onToast, projectPath, refreshTreeAndBadges, showHidden, transport],
  );

  const handleOpenInExplorer = useCallback(
    (relPath: string) => {
      void transport.filesOpenInExplorer({ repoPath: projectPath, relPath }).catch((err) => {
        onToast(`无法在资源管理器中打开：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      });
    },
    [onToast, projectPath, transport],
  );

  const handleRevealInExplorer = useCallback(
    (relPath: string) => {
      void transport.filesRevealInExplorer({ repoPath: projectPath, relPath }).catch((err) => {
        onToast(`无法定位文件：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      });
    },
    [onToast, projectPath, transport],
  );

  const handleOpenInTerminal = useCallback(
    (relPath: string) => {
      void transport.filesOpenInTerminal({ repoPath: projectPath, relPath }).catch((err) => {
        onToast(`无法打开系统终端：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      });
    },
    [onToast, projectPath, transport],
  );

  const handleCopyRelPath = useCallback(
    (relPath: string) => {
      void copyTextToClipboard(relPath).then((ok) => {
        if (ok) onToast(`已复制相对路径：${relPath}`);
      });
    },
    [onToast],
  );

  const handleCopyAbsPath = useCallback(
    (relPath: string) => {
      const absPath = joinProjectAbsPath(projectPath, relPath);
      void copyTextToClipboard(absPath).then((ok) => {
        if (ok) onToast(`已复制绝对路径：${absPath}`);
      });
    },
    [onToast, projectPath],
  );

  const openPrompt = (state: PromptDialogState) => {
    setPromptDialog(state);
    setPromptInput(state.initialValue);
  };

  const submitPrompt = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!promptDialog || !promptInput.trim() || promptBusy) return;
    setPromptBusy(true);
    try {
      if (promptDialog.mode === 'create_file' || promptDialog.mode === 'create_folder') {
        const created = await transport.filesCreateEntry({
          repoPath: projectPath,
          parentRelDir: promptDialog.parentRelDir,
          name: promptInput.trim(),
          isDir: promptDialog.mode === 'create_folder',
        });
        await loadDirectory(promptDialog.parentRelDir, showHidden);
        if (promptDialog.parentRelDir) {
          setExpandedDirs((prev) => new Set(prev).add(promptDialog.parentRelDir));
        }
        if (!created.isDir) {
          void openFile(created.relPath, null);
        }
        onToast(`已创建 ${created.relPath}`);
      } else if (promptDialog.mode === 'rename' && promptDialog.targetRelPath) {
        const oldPath = promptDialog.targetRelPath;
        const renamed = await transport.filesRenameEntry({
          repoPath: projectPath,
          relPath: oldPath,
          newName: promptInput.trim(),
        });
        await refreshTreeAndBadges(showHidden);
        setTabs((prev) =>
          prev.map((t) =>
            t.relPath === oldPath
              ? { ...t, relPath: renamed.relPath, name: renamed.name }
              : t,
          ),
        );
        if (activeRelPath === oldPath) {
          setActiveRelPath(renamed.relPath);
        }
        onToast(`已重命名为 ${renamed.name}`);
      }
      setPromptDialog(null);
    } catch (err) {
      onToast(`操作失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setPromptBusy(false);
    }
  };

  const activeBadge = activeRelPath ? (gitBadges?.files[activeRelPath] ?? null) : null;

  return (
    <div className={`pane-files ${compactMode ? 'is-compact' : ''}`}>
      {/* 顶部轻量专题工具条 */}
      <div className="pane-files-bar">
        <div className="files-bar-left">
          <button
            type="button"
            className={`files-bar-btn ${sidebarOpen && sidebarTab === 'tree' ? 'is-active' : ''}`}
            onClick={() => {
              if (sidebarOpen && sidebarTab === 'tree') {
                setSidebarOpen(false);
              } else {
                setSidebarOpen(true);
                setSidebarTab('tree');
              }
            }}
            title="展开或收起工程目录树"
          >
            <IconTree size={13} />
            <span>目录树</span>
          </button>

          <button
            type="button"
            className={`files-bar-btn ${sidebarOpen && sidebarTab === 'search' ? 'is-active' : ''}`}
            onClick={() => {
              setSidebarOpen(true);
              setSidebarTab('search');
              setSearchFocusNonce((n) => n + 1);
            }}
            title="全工程内容全文搜索 (Ctrl+Shift+F)"
          >
            <IconSearch size={13} />
            <span>全文搜索</span>
          </button>

          <button
            type="button"
            className="files-bar-btn"
            onClick={() => setQuickOpen(true)}
            title="快速模糊定位文件 (Ctrl+P)"
          >
            <span>快速定位 Ctrl+P</span>
          </button>
        </div>

        <div className="files-bar-right">
          {compactMode && (
            <span className="files-split-pill">右侧分屏对照</span>
          )}
          <button
            type="button"
            className="files-icon-btn"
            onClick={() => openPrompt({ mode: 'create_file', parentRelDir: '', initialValue: '' })}
            title="在项目根新建文件"
          >
            <IconNewFile size={13} />
          </button>
          <button
            type="button"
            className="files-icon-btn"
            onClick={() => openPrompt({ mode: 'create_folder', parentRelDir: '', initialValue: '' })}
            title="在项目根新建文件夹"
          >
            <IconNewFolder size={13} />
          </button>
          <button
            type="button"
            className={`files-icon-btn ${showHidden ? 'is-active' : ''}`}
            onClick={handleToggleHidden}
            title={showHidden ? '当前已显示点开头隐藏文件（含 .agents）' : '点击显示隐藏文件'}
          >
            <IconEye size={13} />
          </button>
          <button
            type="button"
            className="files-icon-btn"
            onClick={() => void refreshTreeAndBadges(showHidden)}
            title="刷新目录树与 Git 状态角标"
          >
            <IconRefresh size={13} />
          </button>
          {compactMode && onCloseSplit && (
            <button
              type="button"
              className="files-icon-btn"
              onClick={onCloseSplit}
              title="关闭右侧分屏"
            >
              <IconClose size={13} />
            </button>
          )}
        </div>
      </div>

      {/* 主工作区：左目录/搜索栏 + 右多标签富预览/编辑器 */}
      <div className="files-main-split">
        {sidebarOpen && (
          <aside className="files-side-pane">
            {sidebarTab === 'tree' ? (
              <FileTree
                rootEntries={rootEntries}
                childrenByDir={childrenByDir}
                expandedDirs={expandedDirs}
                loadingDirs={loadingDirs}
                selectedRelPath={activeRelPath}
                gitBadges={gitBadges}
                onToggleDir={handleToggleDir}
                onOpenFile={(rel, inSplit) => {
                  if (inSplit && onOpenInSplit && !compactMode) {
                    onOpenInSplit(rel, null);
                  } else {
                    void openFile(rel, null);
                  }
                }}
                onRequestCreate={(parentRelDir, isDir) =>
                  openPrompt({
                    mode: isDir ? 'create_folder' : 'create_file',
                    parentRelDir,
                    initialValue: '',
                  })
                }
                onRequestRename={(entry) =>
                  openPrompt({
                    mode: 'rename',
                    parentRelDir: '',
                    targetRelPath: entry.relPath,
                    initialValue: entry.name,
                  })
                }
                onOpenInExplorer={handleOpenInExplorer}
                onRevealInExplorer={handleRevealInExplorer}
                onOpenInTerminal={handleOpenInTerminal}
                onCopyRelPath={handleCopyRelPath}
                onCopyAbsPath={handleCopyAbsPath}
                onViewGitHistory={onNavigateGitFileHistory}
                onViewGitChanges={onNavigateGitChangeFile}
              />
            ) : (
              <SearchPanel
                repoPath={projectPath}
                transport={transport}
                focusNonce={searchFocusNonce}
                onOpenMatch={(rel, line, inSplit) => {
                  if (inSplit && onOpenInSplit && !compactMode) {
                    onOpenInSplit(rel, line);
                  } else {
                    void openFile(rel, line);
                  }
                }}
              />
            )}
          </aside>
        )}

        <div className="files-viewer-col">
          <FileViewer
            repoPath={projectPath}
            tabs={tabs}
            activeRelPath={activeRelPath}
            transport={transport}
            isGitRepo={Boolean(gitBadges?.isRepo)}
            gitBadgeForActive={activeBadge}
            compactMode={compactMode}
            onSelectTab={setActiveRelPath}
            onCloseTab={handleCloseTab}
            onChangeViewMode={handleChangeViewMode}
            onDraftChange={handleDraftChange}
            onDiscardDraft={handleDiscardDraft}
            onSaveTab={handleSaveTab}
            onReloadTab={handleReloadTab}
            onRevealInExplorer={handleRevealInExplorer}
            onOpenLocalFile={(rel, line) => void openFile(rel, line)}
            onNavigateSteps={onNavigateSteps}
            onNavigateGitFileHistory={onNavigateGitFileHistory}
            onNavigateGitChangeFile={onNavigateGitChangeFile}
            onOpenInSplit={onOpenInSplit}
            onOpenHostFile={onOpenHostFile}
            onAttachAiContext={onAttachAiContext}
          />
        </div>
      </div>

      <QuickOpenModal
        open={quickOpen}
        repoPath={projectPath}
        transport={transport}
        onClose={() => setQuickOpen(false)}
        onSelect={(rel, inSplit) => {
          if (inSplit && onOpenInSplit && !compactMode) {
            onOpenInSplit(rel, null);
          } else {
            void openFile(rel, null);
          }
        }}
      />

      {promptMounted && activePrompt && (
        <div
          className="files-modal-backdrop"
          data-state={promptState}
          aria-hidden={promptState === 'exit' || undefined}
          onClick={() => setPromptDialog(null)}
        >
          <form
            className="files-prompt-modal"
            data-state={promptState}
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                e.stopPropagation();
                setPromptDialog(null);
              }
            }}
            onSubmit={(e) => void submitPrompt(e)}
          >
            <h4 className="files-prompt-title">
              {activePrompt.mode === 'create_file'
                ? '新建文件'
                : activePrompt.mode === 'create_folder'
                  ? '新建文件夹'
                  : '重命名'}
            </h4>
            {activePrompt.parentRelDir && (
              <div className="files-prompt-hint">父目录：{activePrompt.parentRelDir}</div>
            )}
            <input
              autoFocus
              type="text"
              className="files-prompt-input"
              value={promptInput}
              onChange={(e) => setPromptInput(e.target.value)}
              placeholder="输入合法文件或文件夹名..."
            />
            <div className="files-prompt-actions">
              <button type="button" className="fv-btn" onClick={() => setPromptDialog(null)}>
                取消
              </button>
              <button type="submit" className="fv-btn is-primary" disabled={promptBusy}>
                {promptBusy ? '处理中...' : '确定'}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
