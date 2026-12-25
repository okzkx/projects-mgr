import React from 'react';
import type { ActiveTopic, ProjectEntry, ProjectSummary } from '../types/workspace';
import type { ContextMenuEntry } from './ContextMenu';
import {
  IconBranch,
  IconCloudSync,
  IconCopy,
  IconFiles,
  IconFolderOpen,
  IconPin,
  IconPinFilled,
  IconPull,
  IconPush,
  IconRefresh,
  IconSteps,
  IconTerminal,
  IconX,
} from './Icons';

export interface ProjectContextMenuCallbacks {
  onOpenInExplorer?: (projectPath: string) => void;
  onOpenInTerminal?: (projectPath: string) => void;
  onCopyPath?: (projectPath: string) => void;
  onOpenTopic?: (projectPath: string, topic: ActiveTopic) => void;
  onTogglePin?: (projectPath: string) => void;
  onRefreshOne?: (projectPath: string) => void;
  onGitFetchOne?: (projectPath: string, projectName: string) => void;
  onGitPullOne?: (projectPath: string, projectName: string) => void;
  onGitPushOne?: (projectPath: string, projectName: string) => void;
  onRemoveProject?: (projectPath: string, projectName: string) => void;
}

/** 构造项目卡片统一右键菜单项（左侧监控栏与全部项目总览共用） */
export function buildProjectContextMenuItems(
  project: ProjectEntry,
  summary: ProjectSummary | undefined,
  cb: ProjectContextMenuCallbacks,
): ContextMenuEntry[] {
  const exists = summary ? summary.exists : true;
  const isRepo = Boolean(exists && summary?.git.is_repo);
  const hasRemote = Boolean(isRepo && summary?.git.has_remote);
  const behind = summary?.git.behind ?? 0;
  const ahead = summary?.git.ahead ?? 0;
  const unpublished = Boolean(
    hasRemote && summary && !summary.git.upstream && !summary.git.detached_head && summary.git.branch,
  );
  const canPush = ahead > 0 || unpublished;

  const items: ContextMenuEntry[] = [
    {
      kind: 'header',
      id: 'proj-header',
      label: project.name,
      subtitle: project.path,
    },
  ];

  if (cb.onOpenInExplorer) {
    items.push({
      kind: 'item',
      id: 'proj-open-explorer',
      label: '在资源管理器中打开',
      icon: <IconFolderOpen size={13} />,
      disabled: !exists,
      title: exists ? `打开文件夹：${project.path}` : '本地目录不存在或不可访问',
      onSelect: () => cb.onOpenInExplorer?.(project.path),
    });
  }

  if (cb.onOpenInTerminal) {
    items.push({
      kind: 'item',
      id: 'proj-open-terminal',
      label: '在终端中打开',
      icon: <IconTerminal size={13} />,
      disabled: !exists,
      title: exists ? `在 ${project.path} 打开系统终端` : '本地目录不存在或不可访问',
      onSelect: () => cb.onOpenInTerminal?.(project.path),
    });
  }

  if (cb.onCopyPath) {
    items.push({
      kind: 'item',
      id: 'proj-copy-path',
      label: '复制项目路径',
      icon: <IconCopy size={13} />,
      onSelect: () => cb.onCopyPath?.(project.path),
    });
  }

  if (cb.onOpenTopic) {
    items.push(
      { kind: 'separator', id: 'sep-topics' },
      {
        kind: 'item',
        id: 'proj-topic-steps',
        label: '打开开发步骤',
        icon: <IconSteps size={13} />,
        onSelect: () => cb.onOpenTopic?.(project.path, 'steps'),
      },
      {
        kind: 'item',
        id: 'proj-topic-git',
        label: '打开 Git 管理',
        icon: <IconBranch size={13} />,
        onSelect: () => cb.onOpenTopic?.(project.path, 'git'),
      },
      {
        kind: 'item',
        id: 'proj-topic-files',
        label: '打开文件与预览',
        icon: <IconFiles size={13} />,
        onSelect: () => cb.onOpenTopic?.(project.path, 'files'),
      },
    );
  }

  items.push({ kind: 'separator', id: 'sep-manage' });

  if (cb.onTogglePin) {
    items.push({
      kind: 'item',
      id: 'proj-toggle-pin',
      label: project.pinned ? '取消置顶' : '置顶项目',
      icon: project.pinned ? <IconPinFilled size={13} /> : <IconPin size={13} />,
      onSelect: () => cb.onTogglePin?.(project.path),
    });
  }

  if (cb.onRefreshOne) {
    items.push({
      kind: 'item',
      id: 'proj-refresh-one',
      label: '刷新项目状态',
      icon: <IconRefresh size={13} />,
      onSelect: () => cb.onRefreshOne?.(project.path),
    });
  }

  if (hasRemote) {
    items.push({ kind: 'separator', id: 'sep-git' });
    if (cb.onGitFetchOne) {
      items.push({
        kind: 'item',
        id: 'proj-git-fetch',
        label: 'Git Fetch 同步远端',
        icon: <IconCloudSync size={13} />,
        onSelect: () => cb.onGitFetchOne?.(project.path, project.name),
      });
    }
    if (cb.onGitPullOne) {
      items.push({
        kind: 'item',
        id: 'proj-git-pull',
        label: behind > 0 ? `Git Pull 拉取更新 (↓${behind})` : 'Git Pull 拉取更新',
        icon: <IconPull size={13} />,
        onSelect: () => cb.onGitPullOne?.(project.path, project.name),
      });
    }
    if (canPush && cb.onGitPushOne) {
      items.push({
        kind: 'item',
        id: 'proj-git-push',
        label: ahead > 0 ? `Git Push 推送分支 (↑${ahead})` : 'Git Push 发布当前分支',
        icon: <IconPush size={13} />,
        onSelect: () => cb.onGitPushOne?.(project.path, project.name),
      });
    }
  }

  if (cb.onRemoveProject) {
    items.push(
      { kind: 'separator', id: 'sep-danger' },
      {
        kind: 'item',
        id: 'proj-remove',
        label: '从监控列表移除',
        icon: <IconX size={13} />,
        danger: true,
        title: '仅从监控列表中移除，不会删除本地文件夹',
        onSelect: () => cb.onRemoveProject?.(project.path, project.name),
      },
    );
  }

  return items;
}
