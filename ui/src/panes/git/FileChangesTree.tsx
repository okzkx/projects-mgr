import React from 'react';
import type { FileTreeFileItem, FileTreeNode } from './fileTree';
import {
  IconChevronDown,
  IconChevronRight,
  IconFileKind,
  IconFolderFilled,
  IconMinus,
  IconPlus,
  IconUndo,
} from './GitIcons';

interface FileChangesTreeProps {
  nodes: FileTreeNode[];
  collapsedDirs: Set<string>;
  selectedPath?: string | null;
  busy?: boolean;
  showWorkingActions?: boolean;
  confirmDiscardKey?: string | null;
  sectionKeyPrefix?: string;
  onToggleDir: (dirId: string) => void;
  onSelectFile?: (item: FileTreeFileItem) => void;
  onFileContextMenu?: (e: React.MouseEvent, item: FileTreeFileItem) => void;
  onStageFile?: (path: string) => void;
  onUnstageFile?: (path: string) => void;
  onRequestDiscard?: (key: string) => void;
  onConfirmDiscard?: (path: string, untracked: boolean) => void;
  onCancelDiscard?: () => void;
}

const INDENT_STEP = 13;

export const FileChangesTree: React.FC<FileChangesTreeProps> = ({
  nodes,
  collapsedDirs,
  selectedPath,
  busy = false,
  showWorkingActions = false,
  confirmDiscardKey = null,
  sectionKeyPrefix = '',
  onToggleDir,
  onSelectFile,
  onFileContextMenu,
  onStageFile,
  onUnstageFile,
  onRequestDiscard,
  onConfirmDiscard,
  onCancelDiscard,
}) => {
  const renderGuides = (depth: number) => {
    if (depth <= 0) return null;
    const guides = [];
    for (let d = 0; d < depth; d++) {
      guides.push(
        <span
          key={d}
          className="tree-guide"
          style={{ left: `${8 + d * INDENT_STEP + 6}px` }}
          aria-hidden="true"
        />,
      );
    }
    return guides;
  };

  const renderNode = (node: FileTreeNode): React.ReactNode => {
    const padLeft = 8 + node.depth * INDENT_STEP;

    if (node.kind === 'dir') {
      const dirKey = sectionKeyPrefix ? `${sectionKeyPrefix}:${node.id}` : node.id;
      const isCollapsed = collapsedDirs.has(dirKey);
      return (
        <React.Fragment key={`dir:${dirKey}`}>
          <div
            className="tree-row tree-dir-row"
            style={{ paddingLeft: `${padLeft}px` }}
            onClick={() => onToggleDir(dirKey)}
            role="button"
            tabIndex={0}
            title={node.id}
            onKeyDown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                onToggleDir(dirKey);
              }
            }}
          >
            {renderGuides(node.depth)}
            <span className="tree-chevron">
              {isCollapsed ? <IconChevronRight size={11} /> : <IconChevronDown size={11} />}
            </span>
            <IconFolderFilled size={14} open={!isCollapsed} className="tree-folder-icon" />
            <span className="tree-dir-name">{node.name}</span>
            {isCollapsed && <span className="tree-dir-count mono">{node.fileCount}</span>}
          </div>
          {!isCollapsed && node.children?.map(renderNode)}
        </React.Fragment>
      );
    }

    const file = node.file!;
    const isSelected = selectedPath === file.path;
    const discardKey = `${file.workingSection ?? 'file'}:${file.path}`;
    const isConfirming = confirmDiscardKey === discardKey;
    const tooltip = file.origPath ? `${file.origPath} → ${file.path}` : file.path;

    return (
      <div
        key={`file:${discardKey}`}
        className={`tree-row tree-file-row ${isSelected ? 'is-selected' : ''}`}
        style={{ paddingLeft: `${padLeft + 14}px` }}
        title={tooltip}
        onClick={() => onSelectFile?.(file)}
        onContextMenu={(e) => onFileContextMenu?.(e, file)}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onSelectFile?.(file);
          }
        }}
      >
        {renderGuides(node.depth)}
        <span className={`tree-badge badge-${file.tone} mono`} aria-label={`状态 ${file.status}`}>
          {file.badge}
        </span>
        <IconFileKind fileName={file.name} size={13} className="tree-file-icon" />
        <span className="tree-file-name">{file.name}</span>

        {(file.additions > 0 || file.deletions > 0 || file.isBinary) && !isConfirming && (
          <span className="tree-file-stats mono">
            {file.isBinary ? (
              <span className="muted">BIN</span>
            ) : (
              <>
                {file.additions > 0 && <span className="stat-add">+{file.additions}</span>}
                {file.deletions > 0 && <span className="stat-del">-{file.deletions}</span>}
              </>
            )}
          </span>
        )}

        {showWorkingActions && (
          <div className="tree-row-actions" onClick={(e) => e.stopPropagation()}>
            {isConfirming ? (
              <div className="inline-confirm">
                <button
                  type="button"
                  className="mini-btn danger"
                  disabled={busy}
                  onClick={() =>
                    onConfirmDiscard?.(file.path, file.workingSection === 'untracked')
                  }
                >
                  确认丢弃
                </button>
                <button type="button" className="mini-btn" onClick={() => onCancelDiscard?.()}>
                  取消
                </button>
              </div>
            ) : file.workingSection === 'staged' ? (
              onUnstageFile && (
                <button
                  type="button"
                  className="tree-act-btn"
                  disabled={busy}
                  title="取消暂存"
                  onClick={() => onUnstageFile(file.path)}
                >
                  <IconMinus size={11} />
                </button>
              )
            ) : file.workingSection === 'conflicted' ? null : (
              <>
                {onStageFile && (
                  <button
                    type="button"
                    className="tree-act-btn"
                    disabled={busy}
                    title="暂存文件"
                    onClick={() => onStageFile(file.path)}
                  >
                    <IconPlus size={11} />
                  </button>
                )}
                {onRequestDiscard && (
                  <button
                    type="button"
                    className="tree-act-btn danger-hover"
                    disabled={busy}
                    title={file.workingSection === 'untracked' ? '删除未跟踪文件' : '丢弃本地修改'}
                    onClick={() => onRequestDiscard(discardKey)}
                  >
                    <IconUndo size={11} />
                  </button>
                )}
              </>
            )}
          </div>
        )}
      </div>
    );
  };

  return <div className="file-tree-root">{nodes.map(renderNode)}</div>;
};
