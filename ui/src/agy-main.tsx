import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { App as McpApp } from '@modelcontextprotocol/ext-apps';
import { AgyHostBridge } from './host/agyHostBridge';
import type { HostBridge } from './host/types';
import { ProjectsMgrWorkbench } from './ProjectsMgrWorkbench';
import { McpAppTransport } from './transport/mcpAppTransport';
import type { ProjectsMgrTransport } from './transport/types';
import type { ActiveTopic } from './types/workspace';

interface OpenLaunchHints {
  initialProject: string | null;
  initialTopic?: ActiveTopic;
  initialOpenFile: string | null;
  initialOverview?: boolean;
  liveNavNonce: number;
}

interface PreviewInjection {
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  initialProject?: string | null;
  initialTopic?: ActiveTopic;
  initialOpenFile?: string | null;
  initialOverview?: boolean;
}

declare global {
  interface Window {
    __PROJECTS_MGR_AGY_PREVIEW__?: PreviewInjection;
  }
}

function parseTopicAndOverview(raw: unknown): {
  topic?: ActiveTopic;
  overview?: boolean;
} {
  if (typeof raw !== 'string') return {};
  const t = raw.trim().toLowerCase();
  if (t === 'overview') return { overview: true };
  if (t === 'steps' || t === 'git' || t === 'files') {
    return { topic: t, overview: false };
  }
  return {};
}

function extractHintsFromRecord(
  rec: Record<string, unknown> | undefined | null,
  prev: OpenLaunchHints,
  bumpNonce: boolean,
): OpenLaunchHints {
  if (!rec || typeof rec !== 'object') return prev;
  const projRaw = rec.initialProject ?? rec.projectPath ?? rec.rootPath;
  const initialProject =
    typeof projRaw === 'string' && projRaw.trim().length > 0
      ? projRaw.trim()
      : prev.initialProject;
  const openRaw = rec.openFile;
  const initialOpenFile =
    typeof openRaw === 'string' && openRaw.trim().length > 0
      ? openRaw.trim()
      : prev.initialOpenFile;
  const parsedTopic = parseTopicAndOverview(rec.initialTopic ?? rec.topic);

  return {
    initialProject,
    initialTopic: parsedTopic.topic ?? prev.initialTopic,
    initialOpenFile,
    initialOverview:
      parsedTopic.overview !== undefined ? parsedTopic.overview : prev.initialOverview,
    liveNavNonce: bumpNonce ? prev.liveNavNonce + 1 : prev.liveNavNonce,
  };
}

const AgyAppShell: React.FC = () => {
  const preview = typeof window !== 'undefined' ? window.__PROJECTS_MGR_AGY_PREVIEW__ : undefined;

  const [ready, setReady] = useState<{
    transport: ProjectsMgrTransport;
    hostBridge: HostBridge;
  } | null>(() =>
    preview
      ? {
          transport: preview.transport,
          hostBridge: preview.hostBridge,
        }
      : null,
  );
  const [connectError, setConnectError] = useState<string | null>(null);
  const [hints, setHints] = useState<OpenLaunchHints>(() => ({
    initialProject: preview?.initialProject ?? null,
    initialTopic: preview?.initialTopic,
    initialOpenFile: preview?.initialOpenFile ?? null,
    initialOverview: preview?.initialOverview,
    liveNavNonce: 0,
  }));

  useEffect(() => {
    if (preview) return;

    let disposed = false;
    let bridge: AgyHostBridge | null = null;
    let pendingHostCtx: ReturnType<McpApp['getHostContext']> | null = null;

    const app = new McpApp(
      {
        name: 'Projects Mgr',
        version: '0.1.0',
      },
      {},
    );

    // 严格遵守 SEP-1865 握手顺序：在 app.connect() 之前注册全部宿主事件处理器
    app.ontoolinput = (params) => {
      if (disposed) return;
      const args = params?.arguments as Record<string, unknown> | undefined;
      if (!args) return;
      setHints((prev) => extractHintsFromRecord(args, prev, false));
    };

    app.ontoolresult = (result) => {
      if (disposed) return;
      const sc = result?.structuredContent as Record<string, unknown> | undefined;
      if (!sc) return;
      setHints((prev) => extractHintsFromRecord(sc, prev, true));
    };

    app.onhostcontextchanged = (ctx) => {
      if (disposed) return;
      if (bridge) {
        bridge.applyHostContext(ctx);
      } else {
        pendingHostCtx = ctx;
      }
    };

    const isStandaloneWindow =
      typeof window !== 'undefined' && window.parent === window;

    let timeoutId: number | null = null;
    if (isStandaloneWindow) {
      timeoutId = window.setTimeout(() => {
        if (!disposed) {
          setConnectError(
            '当前页面直接运行在独立浏览器标签页中，未连接到 Antigravity MCP Apps 宿主。请在 Antigravity 中点击左侧「Projects Mgr」或输入指令打开本插件。',
          );
        }
      }, 2500);
    }

    void app
      .connect()
      .then(() => {
        if (timeoutId !== null) window.clearTimeout(timeoutId);
        if (disposed) return;
        const transport = new McpAppTransport(app);
        const hostBridge = new AgyHostBridge(app);
        bridge = hostBridge;
        if (pendingHostCtx) {
          hostBridge.applyHostContext(pendingHostCtx);
          pendingHostCtx = null;
        }
        setReady({ transport, hostBridge });
      })
      .catch((err) => {
        if (timeoutId !== null) window.clearTimeout(timeoutId);
        if (disposed) return;
        setConnectError(
          `连接 Antigravity MCP Apps 宿主失败：${err instanceof Error ? err.message : String(err)}`,
        );
      });

    return () => {
      disposed = true;
      if (timeoutId !== null) window.clearTimeout(timeoutId);
    };
  }, [preview]);

  if (connectError) {
    return (
      <div
        style={{
          width: '100%',
          height: '100%',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          padding: 24,
          boxSizing: 'border-box',
          background: '#f7f7f8',
          color: '#1f2328',
          fontFamily:
            '"Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", system-ui, sans-serif',
        }}
      >
        <div
          style={{
            maxWidth: 460,
            padding: 20,
            borderRadius: 10,
            border: '1px solid #d8dee4',
            background: '#ffffff',
            lineHeight: 1.6,
            fontSize: 13,
          }}
        >
          <div style={{ fontWeight: 700, fontSize: 15, marginBottom: 8 }}>
            Projects Mgr · AGY MCP App
          </div>
          <div>{connectError}</div>
        </div>
      </div>
    );
  }

  if (!ready) {
    return (
      <div
        style={{
          width: '100%',
          height: '100%',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          fontSize: 13,
          color: 'var(--color-text-secondary, #59636e)',
          background: 'var(--color-background-primary, transparent)',
          fontFamily:
            '"Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", system-ui, sans-serif',
        }}
      >
        正在连接 Projects Mgr 本地 Rust 服务...
      </div>
    );
  }

  return (
    <ProjectsMgrWorkbench
      transport={ready.transport}
      hostBridge={ready.hostBridge}
      initialProject={hints.initialProject}
      initialTopic={hints.initialTopic}
      initialOpenFile={hints.initialOpenFile}
      initialOverview={hints.initialOverview}
      liveNavNonce={hints.liveNavNonce}
    />
  );
};

const rootEl = document.getElementById('root');
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <AgyAppShell />
    </React.StrictMode>,
  );
}
