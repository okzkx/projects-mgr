import React from 'react';
import type { ActiveTopic, ProjectEntry, ProjectSummary } from '../types/workspace';
import { IconPlus } from './Icons';

interface TopicPlaceholderProps {
  activeTopic: ActiveTopic;
  overviewOpen: boolean;
  project: ProjectEntry | null;
  summary: ProjectSummary | null;
  totalProjects: number;
  onOpenAddModal: () => void;
}

const TOPIC_META: Record<ActiveTopic, { title: string; slotHint: string }> = {
  steps: {
    title: '开发步骤专题（严格只认 .agents/steps）',
    slotHint:
      '本工作区将在分段 8.3 完整接入移植自 agy-steps 的路线图看板、步骤与分段「计划 vs 结果」对照、待修复清单、外置拓展、分类文档库与内置 Markdown 阅读器。',
  },
  git: {
    title: 'Git 管理专题（可视化变更与多车道分支图）',
    slotHint:
      '本工作区将在分段 8.2 完整接入移植自 agy-git 的本地四态变更树、Unified/Split 词级 Diff、8 色多车道提交历史分支图、分支/Stash 与 Merge Chain 灯笼合并弹窗。',
  },
  files: {
    title: '文件管理与多格式预览专题',
    slotHint:
      '本工作区将在分段 8.4 完整接入移植自 agy-files 的懒加载目录树、多标签代码/Markdown/CSV/图片预览编辑（Ctrl+S 防覆盖保存）、Ctrl+P 快速定位、Ctrl+Shift+F 全文搜索及三专题 6 向双向跳转。',
  },
};

export const TopicPlaceholder: React.FC<TopicPlaceholderProps> = ({
  activeTopic,
  overviewOpen,
  project,
  summary,
  totalProjects,
  onOpenAddModal,
}) => {
  if (!project && !overviewOpen) {
    return (
      <div className="pm-placeholder-wrap">
        <div className="pm-hero-card">
          <h2 className="pm-hero-title">欢迎使用 projects-mgr · Tauri 桌面工作台</h2>
          <div className="pm-stat-sub">
            先从左侧监控栏添加一个或多个本地项目目录，即可统一查看各项目的 Git 状态、严格 `.agents/steps` 开发步骤进度与源码文件。
          </div>
          <div>
            <button type="button" className="pm-btn pm-btn-primary" onClick={onOpenAddModal}>
              <IconPlus size={13} />
              <span>添加或扫描本地项目</span>
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (overviewOpen) {
    return (
      <div className="pm-placeholder-wrap">
        <div className="pm-hero-card">
          <div className="pm-hero-head">
            <h2 className="pm-hero-title">全部项目总览指挥台（占位接入位）</h2>
            <span className="pm-pill is-accent pm-mono">已监控 {totalProjects} 个项目</span>
          </div>
          <div className="pm-slot-note">
            当前已通过纯 Rust 业务服务层与容器化主壳实时监控全部 {totalProjects} 个本地项目；完整总览卡片矩阵、状态快捷筛选与一键跳专题将在分段 8.4.3 接管本视图。
          </div>
        </div>
      </div>
    );
  }

  const meta = TOPIC_META[activeTopic];
  const dirty = summary
    ? summary.git.staged + summary.git.unstaged + summary.git.untracked + summary.git.conflicts
    : 0;

  return (
    <div className="pm-placeholder-wrap">
      <div className="pm-hero-card">
        <div className="pm-hero-head">
          <h2 className="pm-hero-title">{project!.name}</h2>
          <span className="pm-pill is-accent">{meta.title}</span>
        </div>
        <div className="pm-hero-path pm-mono">{project!.path}</div>
      </div>

      <div className="pm-stat-grid">
        <div className="pm-stat-card">
          <div className="pm-stat-label">Git 实时探测（纯 Rust 服务层）</div>
          <div className="pm-stat-value pm-mono">
            {summary?.git.is_repo ? summary.git.branch || '游离 HEAD' : '非 Git 仓库'}
          </div>
          <div className="pm-stat-sub pm-mono">
            {summary?.git.is_repo
              ? `暂存 ${summary.git.staged} · 未暂存 ${summary.git.unstaged} · 未跟踪 ${summary.git.untracked} · 冲突 ${summary.git.conflicts}（合计 ${dirty}）`
              : '目录下未检测到 .git'}
          </div>
        </div>

        <div className="pm-stat-card">
          <div className="pm-stat-label">开发步骤实时探测（严格 .agents/steps）</div>
          <div className="pm-stat-value pm-mono">
            {summary?.steps.has_steps_dir
              ? `${summary.steps.completed_steps}/${summary.steps.total_steps} 步 · ${summary.steps.completed_segments}/${summary.steps.total_segments} 段`
              : '未检测到 .agents/steps'}
          </div>
          <div className="pm-stat-sub">
            {summary?.steps.has_steps_dir
              ? `路线：${summary.steps.roadmap_title || '未命名'} · 下一步 ${summary.steps.next_segment || '无'} · 未修复 ${summary.steps.open_fixes}`
              : '运行时严格只认 <项目根>/.agents/steps，绝不回退旧目录'}
          </div>
        </div>
      </div>

      <div className="pm-slot-note">
        <strong>8.1 容器化主壳底座已就绪：</strong>
        {meta.slotHint}
      </div>
    </div>
  );
};
