import React, { useEffect, useState } from 'react';
import type { FilesEntryDto, FilesGitBadgesDto } from '../../types/files';
import { FileTypeIcon, IconChevronDown, IconChevronRight } from './FilesIcons';

interface FileTreeProps {
  rootEntries: FilesEntryDto[];
  childrenByDir: Record<string, FilesEntryDto[]>;
  expandedDirs: Set<string>;
  loadingDirs: Set<string>;
  selectedRelPath: string | null;
  gitBadges: FilesGitBadgesDto | null;
  onToggleDir: (relPath: string) => void;
  onOpenFile: (relPath: string, openInSplit?: boolean) => void;
  onRequestCreate: (parentRelDir: string, isDir: boolean) => void;
  onRequestRename: (entry: FilesEntryDto) => void;
  onRevealInExplorer: (relPath: string) => void;
  onCopyRelPath: (relPath: string) => void;
  onViewGitHistory?: (relPath: string) => void;
  onViewGitChanges?: (relPath: string) => void;
}

interface ContextMenuState {
  x: number;
  y: number;
  entry: FilesEntryDto | null;
}

function badgeClass(code?: string | null): string {
  switch (code) {
    case '!':
      return 'badge-conflict';
    case 'M':
      return 'badge-mod';
    case 'D':
      return 'badge-del';
    case 'R':
      return 'badge-rename';
    case 'A':
      return 'badge-add';
    case 'U':
      return 'badge-untracked';
    default:
      return '';
  }
}

export const FileTree: React.FC<FileTreeProps> = ({
  rootEntries,
  childrenByDir,
  expandedDirs,
  loadingDirs,
  selectedRelPath,
  gitBadges,
  onToggleDir,
  onOpenFile,
  onRequestCreate,
  onRequestRename,
  onRevealInExplorer,
  onCopyRelPath,
  onViewGitHistory,
  onViewGitChanges,
}) => {
  const [menu, setMenu] = useState<ContextMenuState | null>(null);

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMenu(null);
    };
    window.addEventListener('mousedown', close);
    window.addEventListener('keydown', onKey);
    window.addEventListener('scroll', close, true);
    return () => {
      window.removeEventListener('mousedown', close);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('scroll', close, true);
    };
  }, [menu]);

  const openMenu = (e: React.MouseEvent, entry: FilesEntryDto | null) => {
    e.preventDefault();
    e.stopPropagation();
    const x = Math.min(e.clientX, Math.max(8, window.innerWidth - 208));
    const y = Math.min(e.clientY, Math.max(8, window.innerHeight - 280));
    setMenu({ x, y, entry });
  };

  const renderNodes = (entries: FilesEntryDto[], depth: number): React.ReactNode =>
    entries.map((entry) => {
      const isExpanded = entry.isDir && expandedDirs.has(entry.relPath);
      const isLoading = entry.isDir && loadingDirs.has(entry.relPath);
      const isSelected = selectedRelPath === entry.relPath;
      const children = entry.isDir ? childrenByDir[entry.relPath] : undefined;
      const badge = entry.isDir
        ? (gitBadges?.dirs[entry.relPath] ?? entry.gitBadge)
        : (gitBadges?.files[entry.relPath] ?? entry.gitBadge);

      return (
        <React.Fragment key={entry.relPath}>
          <div
            className={`ft-row ${isSelected ? 'is-selected' : ''} ${entry.isHidden ? 'is-hidden' : ''}`}
            style={{ paddingLeft: `${8 + depth * 15}px` }}
            role="treeitem"
            aria-expanded={entry.isDir ? isExpanded : undefined}
            aria-selected={isSelected}
            title={entry.relPath}
            onClick={(e) => {
              if (entry.isDir) {
                onToggleDir(entry.relPath);
              } else {
                onOpenFile(entry.relPath, e.shiftKey);
              }
            }}
            onContextMenu={(e) => openMenu(e, entry)}
          >
            {depth > 0 &&
              Array.from({ length: depth }, (_, lv) => (
                <span
                  key={lv}
                  className="ft-indent-guide"
                  style={{ left: `${8 + lv * 15 + 6}px` }}
                />
              ))}

            <span className="ft-chevron">
              {entry.isDir ? (
                isLoading ? (
                  <span className="ft-dot-loading" />
                ) : isExpanded ? (
                  <IconChevronDown size={11} />
                ) : (
                  <IconChevronRight size={11} />
                )
              ) : null}
            </span>

            <span className="ft-icon">
              <FileTypeIcon
                name={entry.name}
                ext={entry.ext}
                isDir={entry.isDir}
                isOpen={isExpanded}
                size={14}
              />
            </span>

            <span className={`ft-name ${badge ? `has-${badgeClass(badge)}` : ''}`}>
              {entry.name}
            </span>

            {badge &&
              (entry.isDir ? (
                <span
                  className={`ft-dir-dot ${badgeClass(badge)}`}
                  title={`目录内含 Git 状态：${badge}`}
                />
              ) : (
                <span className={`ft-git-badge ${badgeClass(badge)}`} title={`Git 状态：${badge}`}>
                  {badge}
                </span>
              ))}
          </div>

          {entry.isDir && isExpanded && children && renderNodes(children, depth + 1)}
        </React.Fragment>
      );
    });

  const targetDirForCreate = menu?.entry
    ? menu.entry.isDir
      ? menu.entry.relPath
      : menu.entry.relPath.includes('/')
        ? menu.entry.relPath.slice(0, menu.entry.relPath.lastIndexOf('/'))
        : ''
    : '';

  const menuEntryBadge =
    menu?.entry && !menu.entry.isDir
      ? (gitBadges?.files[menu.entry.relPath] ?? menu.entry.gitBadge)
      : null;

  return (
    <div
      className="ft-scroll"
      role="tree"
      aria-label="项目目录树"
      onContextMenu={(e) => openMenu(e, null)}
    >
      {rootEntries.length === 0 ? (
        <div className="files-muted-box">当前目录为空</div>
      ) : (
        renderNodes(rootEntries, 0)
      )}

      {menu && (
        <div
          className="ft-ctx-menu"
          style={{ left: menu.x, top: menu.y }}
          onMouseDown={(e) => e.stopPropagation()}
        >
          {menu.entry && !menu.entry.isDir && (
            <>
              <button
                type="button"
                className="ft-ctx-item"
                onClick={() => {
                  onOpenFile(menu.entry!.relPath, false);
                  setMenu(null);
                }}
              >
                打开文件
              </button>
              <button
                type="button"
                className="ft-ctx-item"
                onClick={() => {
                  onOpenFile(menu.entry!.relPath, true);
                  setMenu(null);
                }}
              >
                在右侧分屏打开
              </button>
              <div className="ft-ctx-sep" />
            </>
          )}

          <button
            type="button"
            className="ft-ctx-item"
            onClick={() => {
              onRequestCreate(targetDirForCreate, false);
              setMenu(null);
            }}
          >
            新建文件...
          </button>
          <button
            type="button"
            className="ft-ctx-item"
            onClick={() => {
              onRequestCreate(targetDirForCreate, true);
              setMenu(null);
            }}
          >
            新建文件夹...
          </button>

          {menu.entry && (
            <>
              <button
                type="button"
                className="ft-ctx-item"
                onClick={() => {
                  onRequestRename(menu.entry!);
                  setMenu(null);
                }}
              >
                重命名...
              </button>
              <div className="ft-ctx-sep" />
              <button
                type="button"
                className="ft-ctx-item"
                onClick={() => {
                  onCopyRelPath(menu.entry!.relPath);
                  setMenu(null);
                }}
              >
                复制相对路径
              </button>
              {!menu.entry.isDir && onViewGitHistory && gitBadges?.isRepo && (
                <button
                  type="button"
                  className="ft-ctx-item"
                  onClick={() => {
                    onViewGitHistory(menu.entry!.relPath);
                    setMenu(null);
                  }}
                >
                  查看文件 Git 历史
                </button>
              )}
              {!menu.entry.isDir && menuEntryBadge && onViewGitChanges && (
                <button
                  type="button"
                  className="ft-ctx-item"
                  onClick={() => {
                    onViewGitChanges(menu.entry!.relPath);
                    setMenu(null);
                  }}
                >
                  查看本地变更 Diff
                </button>
              )}
              <button
                type="button"
                className="ft-ctx-item"
                onClick={() => {
                  onRevealInExplorer(menu.entry!.relPath);
                  setMenu(null);
                }}
              >
                在系统资源管理器中定位
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
};
