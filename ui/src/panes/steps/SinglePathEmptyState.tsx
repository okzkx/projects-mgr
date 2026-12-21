import React from 'react';
import { IconRoadmap, IconSparkle } from './StepsIcons';

interface SinglePathEmptyStateProps {
  rootPath: string;
}

export const SinglePathEmptyState: React.FC<SinglePathEmptyStateProps> = ({ rootPath }) => {
  const expectedDir = `${rootPath.replace(/[\\/]+$/, '')}\\.agents\\steps`;
  return (
    <div className="steps-empty-wrap">
      <div className="steps-empty-card">
        <div className="steps-empty-icon">
          <IconRoadmap size={24} />
        </div>
        <h3 className="steps-empty-title">当前项目未启用开发步骤看板</h3>
        <p className="steps-empty-desc">
          为了保持清晰统一，<code>projects-mgr</code> 运行时<strong>只识别唯一标准路径</strong>：
        </p>
        <div className="steps-empty-path">{expectedDir}</div>
        <p className="steps-empty-note">
          不会自动回退扫描 <code>.agents/docs/开发步骤</code> 或 <code>docs/steps</code>{' '}
          等历史目录；也绝不会在查看时擅自改动项目里的任何文档。
        </p>
        <div className="steps-empty-actions">
          <button
            type="button"
            className="btn-subtle-sm is-reserved"
            disabled
            title="8.5 接入统一 AI 调度（HostBridge）后，可在此一键运行 /step-init 初始化 .agents/steps 目录"
          >
            <IconSparkle size={13} />
            <span>通过 AI 初始化开发步骤（8.5 接入）</span>
          </button>
        </div>
      </div>
    </div>
  );
};
