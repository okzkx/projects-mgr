#!/usr/bin/env node
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';

function getDataDir() {
  const fromEnv = (process.env.PLUGIN_DATA || process.env.PROJECTS_MGR_DATA_DIR || '').trim();
  if (fromEnv) return path.resolve(fromEnv);
  return path.join(os.homedir(), '.gemini', 'config', 'projects-mgr-data');
}

async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) {
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString('utf8').trim();
}

async function readConvMap(mapPath) {
  let map = { latest: null, byConversation: {} };
  try {
    const existing = JSON.parse(await fs.readFile(mapPath, 'utf8'));
    if (existing && typeof existing === 'object') {
      map = {
        latest: existing.latest || null,
        byConversation:
          existing.byConversation && typeof existing.byConversation === 'object'
            ? existing.byConversation
            : {},
      };
    }
  } catch {
    // 首次创建映射文件
  }
  return map;
}

async function main() {
  const raw = await readStdin();
  if (!raw) {
    process.stdout.write('{}');
    return;
  }

  let payload;
  try {
    payload = JSON.parse(raw);
  } catch {
    process.stdout.write('{}');
    return;
  }

  const conversationId =
    typeof payload.conversationId === 'string' ? payload.conversationId.trim() : '';
  const workspacePaths = Array.isArray(payload.workspacePaths)
    ? payload.workspacePaths.filter((p) => typeof p === 'string' && p.trim())
    : [];
  const cwd = typeof payload.cwd === 'string' ? payload.cwd.trim() : '';
  const workspacePath = workspacePaths[0] || cwd;

  if (workspacePath) {
    const dataDir = getDataDir();
    const mapPath = path.join(dataDir, 'conv-workspaces.json');
    const map = await readConvMap(mapPath);
    const now = Date.now();
    const record = {
      conversationId,
      workspacePath: path.resolve(workspacePath),
      workspacePaths: workspacePaths.map((p) => path.resolve(p)),
      updatedAt: now,
    };

    map.latest = record;
    if (conversationId) {
      map.byConversation[conversationId] = record;
    }

    const entries = Object.entries(map.byConversation);
    if (entries.length > 200) {
      entries.sort((a, b) => (b[1]?.updatedAt || 0) - (a[1]?.updatedAt || 0));
      map.byConversation = Object.fromEntries(entries.slice(0, 200));
    }

    await fs.mkdir(dataDir, { recursive: true }).catch(() => {});
    const tmpPath = `${mapPath}.${process.pid}.tmp`;
    await fs
      .writeFile(tmpPath, JSON.stringify(map, null, 2), 'utf8')
      .then(() => fs.rename(tmpPath, mapPath))
      .catch(async () => {
        await fs.writeFile(mapPath, JSON.stringify(map, null, 2), 'utf8').catch(() => {});
        await fs.rm(tmpPath, { force: true }).catch(() => {});
      });
  }

  process.stdout.write('{}');
}

main().catch(() => {
  process.stdout.write('{}');
});
