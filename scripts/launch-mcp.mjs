#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));
const pluginRoot = path.resolve(scriptsDir, '..');
const binaryName = process.platform === 'win32' ? 'projects-mgr-mcp.exe' : 'projects-mgr-mcp';

const candidates = [
  path.join(pluginRoot, 'target', 'release', binaryName),
  path.join(pluginRoot, 'bin', binaryName),
  path.join(pluginRoot, 'target', 'debug', binaryName),
];

const binaryPath = candidates.find((p) => existsSync(p));

if (!binaryPath) {
  process.stderr.write(
    `[projects-mgr] 未找到已编译的纯 Rust 无头 MCP 二进制（已检查：${candidates.join(', ')}）。\n` +
      `请先在仓库根目录运行：pwsh -NoProfile -File scripts/link-agy-plugin.ps1 或 cargo build --release --bin projects-mgr-mcp\n`,
  );
  process.exit(1);
}

const forwardedArgs = process.argv.slice(2);
const hasMcpFlag = forwardedArgs.includes('--mcp');
const childArgs = hasMcpFlag ? forwardedArgs : ['--mcp', ...forwardedArgs];

const child = spawn(binaryPath, childArgs, {
  stdio: 'inherit',
  windowsHide: true,
});

child.on('error', (err) => {
  process.stderr.write(`[projects-mgr] 启动纯 Rust MCP 服务失败：${err.message}\n`);
  process.exit(1);
});

const forwardSignal = (signal) => {
  if (!child.killed) {
    try {
      child.kill(signal);
    } catch {
      // 子进程已退出时静默忽略
    }
  }
};

process.on('SIGINT', () => forwardSignal('SIGINT'));
process.on('SIGTERM', () => forwardSignal('SIGTERM'));

child.on('exit', (code) => {
  process.exit(code === 0 ? 0 : (code ?? 1));
});
