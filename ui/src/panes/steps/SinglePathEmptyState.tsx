import React from 'react';
import { IconRoadmap, IconSparkle } from './StepsIcons';

interface SinglePathEmptyStateProps {
  rootPath: string;
  onRunStepInit?: () => void;
}

export const SinglePathEmptyState: React.FC<SinglePathEmptyStateProps> = ({
  rootPath,
  onRunStepInit,
}) => {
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
            className="btn-subtle-sm"
            disabled={!onRunStepInit}
            onClick={() => onRunStepInit?.()}
            title="调用 AI /step-init 实盘梳理项目文档、Git 历史与源码，智能初始化 .agents/steps"
          >
            <IconSparkle size={13} />
            <span>通过 AI 智能初始化开发步骤 (/step-init)</span>
          </button>
        </div>
      </div>
    </div>
  );
};
