import React from 'react';
import { createRoot } from 'react-dom/client';
import './desktop-host.css';
import { TauriHostBridge } from './host/tauriHostBridge';
import { ProjectsMgrWorkbench } from './ProjectsMgrWorkbench';
import { TauriTransport } from './transport/tauriTransport';

const transport = new TauriTransport();
const hostBridge = new TauriHostBridge();

const rootEl = document.getElementById('root');
if (rootEl) {
  createRoot(rootEl).render(
    <React.StrictMode>
      <ProjectsMgrWorkbench transport={transport} hostBridge={hostBridge} />
    </React.StrictMode>,
  );
}
