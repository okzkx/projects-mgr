import React, { useEffect, useState } from 'react';
import type { HostBridge } from './host/types';
import type { ProjectsMgrTransport } from './transport/types';
import type { ActiveTopic, BootstrapDto } from './types/workspace';

export interface ProjectsMgrWorkbenchProps {
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  initialProject?: string | null;
  initialTopic?: ActiveTopic;
}

export const ProjectsMgrWorkbench: React.FC<ProjectsMgrWorkbenchProps> = ({
  transport,
  hostBridge,
  initialProject,
  initialTopic,
}) => {
  const [bootstrap, setBootstrap] = useState<BootstrapDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void transport
      .getBootstrap()
      .then((data) => {
        if (!active) return;
        setBootstrap(data);
        const activeProj =
          initialProject ?? data.ui_state.last_selected_project ?? data.workspace.last_project;
        if (activeProj) {
          const name = activeProj.split(/[\\/]/).filter(Boolean).pop() || activeProj;
          void hostBridge.setWindowTitle(`${name} · projects-mgr`);
        }
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : String(err));
      });
    return () => {
      active = false;
    };
  }, [hostBridge, initialProject, transport]);

  return (
    <div
      className="pm-root"
      data-theme={bootstrap?.ui_state.theme_id ?? 'light'}
      data-topic={initialTopic ?? bootstrap?.ui_state.active_topic ?? 'steps'}
      style={{ width: '100%', height: '100%', padding: 16, boxSizing: 'border-box' }}
    >
      {error ? (
        <div>初始化失败：{error}</div>
      ) : !bootstrap ? (
        <div>正在连接 projects-mgr 纯 Rust 服务...</div>
      ) : (
        <div>
          <h3>projects-mgr v{bootstrap.version}</h3>
          <p>已监控项目：{bootstrap.workspace.projects.length} 个</p>
        </div>
      )}
    </div>
  );
};
