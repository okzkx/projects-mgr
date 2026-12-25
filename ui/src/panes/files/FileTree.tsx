import React from 'react';
import { useContextMenu, type ContextMenuEntry } from '../../components/ContextMenu';
import {
  IconBranch,
  IconCopy,
  IconEdit,
  IconFiles,
  IconFolderOpen,
  IconLocate,
  IconPlus,
  IconSearch,
  IconSplit,
  IconTerminal,
} from '../../components/Icons';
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
  onOpenInExplorer?: (relPath: string) => void;
  onRevealInExplorer: (relPath: string) => void;
  onOpenInTerminal?: (relPath: string) => void;
  onCopyRelPath: (relPath: string) => void;
  onCopyAbsPath?: (relPath: string) => void;
  onViewGitHistory?: (relPath: string) => void;
  onViewGitChanges?: (relPath: string) => void;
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
  onOpenInExplorer,
  onRevealInExplorer,
  onOpenInTerminal,
  onCopyRelPath,
  onCopyAbsPath,
  onViewGitHistory,
  onViewGitChanges,
}) => {
  const { openContextMenu } = useContextMenu();

  const openMenu = (e: React.MouseEvent, entry: FilesEntryDto | null) => {
    const targetDirForCreate = entry
      ? entry.isDir
        ? entry.relPath
        : entry.relPath.includes('/')
          ? entry.relPath.slice(0, entry.relPath.lastIndexOf('/'))
          : ''
      : '';

    const entryBadge =
      entry && !entry.isDir ? (gitBadges?.files[entry.relPath] ?? entry.gitBadge) : null;

    const items: ContextMenuEntry[] = [];

    if (entry) {
      items.push({
        kind: 'header',
        id: 'ft-header',
        label: entry.name,
        subtitle: entry.relPath,
      });

      if (entry.isDir) {
        const isExpanded = expandedDirs.has(entry.relPath);
        items.push({
          kind: 'item',
          id: 'ft-toggle-dir',
          label: isExpanded ? '折叠文件夹' : '展开文件夹',
          icon: <IconFolderOpen size={13} />,
          onSelect: () => onToggleDir(entry.relPath),
        });
      } else {
        items.push(
          {
            kind: 'item',
            id: 'ft-open',
            label: '打开文件',
            icon: <IconFiles size={13} />,
            onSelect: () => onOpenFile(entry.relPath, false),
          },
          {
            kind: 'item',
            id: 'ft-open-split',
            label: '在右侧分屏打开',
            icon: <IconSplit size={13} />,
            shortcut: 'Shift+点击',
            onSelect: () => onOpenFile(entry.relPath, true),
          },
        );
      }

      items.push({ kind: 'separator', id: 'ft-sep-os' });

      if (entry.isDir && onOpenInExplorer) {
        items.push({
          kind: 'item',
          id: 'ft-open-explorer',
          label: '在资源管理器中打开',
          icon: <IconFolderOpen size={13} />,
          onSelect: () => onOpenInExplorer(entry.relPath),
        });
      }
      items.push({
        kind: 'item',
        id: 'ft-reveal-explorer',
        label: '在资源管理器中定位',
        icon: <IconLocate size={13} />,
        onSelect: () => onRevealInExplorer(entry.relPath),
      });
      if (onOpenInTerminal) {
        items.push({
          kind: 'item',
          id: 'ft-open-terminal',
          label: entry.isDir ? '在此目录打开终端' : '在所在目录打开终端',
          icon: <IconTerminal size={13} />,
          onSelect: () => onOpenInTerminal(entry.relPath),
        });
      }

      items.push(
        { kind: 'separator', id: 'ft-sep-edit' },
        {
          kind: 'item',
          id: 'ft-create-file',
          label: '新建文件...',
          icon: <IconPlus size={13} />,
          onSelect: () => onRequestCreate(targetDirForCreate, false),
        },
        {
          kind: 'item',
          id: 'ft-create-dir',
          label: '新建文件夹...',
          icon: <IconFolderOpen size={13} />,
          onSelect: () => onRequestCreate(targetDirForCreate, true),
        },
        {
          kind: 'item',
          id: 'ft-rename',
          label: '重命名...',
          icon: <IconEdit size={13} />,
          onSelect: () => onRequestRename(entry),
        },
        { kind: 'separator', id: 'ft-sep-copy' },
        {
          kind: 'item',
          id: 'ft-copy-rel',
          label: '复制相对路径',
          icon: <IconCopy size={13} />,
          onSelect: () => onCopyRelPath(entry.relPath),
        },
      );

      if (onCopyAbsPath) {
        items.push({
          kind: 'item',
          id: 'ft-copy-abs',
          label: '复制绝对路径',
          icon: <IconCopy size={13} />,
          onSelect: () => onCopyAbsPath(entry.relPath),
        });
      }

      if (!entry.isDir && ((onViewGitHistory && gitBadges?.isRepo) || (entryBadge && onViewGitChanges))) {
        items.push({ kind: 'separator', id: 'ft-sep-git' });
        if (onViewGitHistory && gitBadges?.isRepo) {
          items.push({
            kind: 'item',
            id: 'ft-git-history',
            label: '查看文件 Git 历史',
            icon: <IconBranch size={13} />,
            onSelect: () => onViewGitHistory(entry.relPath),
          });
        }
        if (entryBadge && onViewGitChanges) {
          items.push({
            kind: 'item',
            id: 'ft-git-diff',
            label: '查看本地变更 Diff',
            icon: <IconSearch size={13} />,
            onSelect: () => onViewGitChanges(entry.relPath),
          });
        }
      }
    } else {
      items.push(
        { kind: 'header', id: 'ft-root-header', label: '项目目录树' },
        {
          kind: 'item',
          id: 'ft-root-create-file',
          label: '新建文件...',
          icon: <IconPlus size={13} />,
          onSelect: () => onRequestCreate('', false),
        },
        {
          kind: 'item',
          id: 'ft-root-create-dir',
          label: '新建文件夹...',
          icon: <IconFolderOpen size={13} />,
          onSelect: () => onRequestCreate('', true),
        },
      );
      if (onOpenInExplorer || onOpenInTerminal) {
        items.push({ kind: 'separator', id: 'ft-root-sep-os' });
        if (onOpenInExplorer) {
          items.push({
            kind: 'item',
            id: 'ft-root-open-explorer',
            label: '在资源管理器中打开项目',
            icon: <IconFolderOpen size={13} />,
            onSelect: () => onOpenInExplorer(''),
          });
        }
        if (onOpenInTerminal) {
          items.push({
            kind: 'item',
            id: 'ft-root-open-terminal',
            label: '在项目目录打开终端',
            icon: <IconTerminal size={13} />,
            onSelect: () => onOpenInTerminal(''),
          });
        }
      }
    }

    openContextMenu(e, items, {
      ariaLabel: entry ? `${entry.name} 文件操作菜单` : '项目目录树菜单',
    });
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
    </div>
  );
};
