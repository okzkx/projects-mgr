import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { HostBridge } from '../host/types';
import type { ProjectsMgrTransport } from '../transport/types';
import type { GitCloneJobDto } from '../types/workspace';
import { usePresence, useSlidingIndicator } from '../utils/usePresence';
import {
  IconChevronRight,
  IconFolderOpen,
  IconGitClone,
  IconPlus,
  IconX,
} from './Icons';

export type AddProjectModalMode = 'local' | 'clone';

const LAST_CLONE_PARENT_KEY = 'pm_last_clone_parent_dir';

interface AddProjectModalProps {
  open: boolean;
  initialMode?: AddProjectModalMode;
  defaultCloneParentDir?: string;
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  onClose: () => void;
  onAddedSingle: (path: string) => Promise<void>;
  onClonedProject: (job: GitCloneJobDto) => Promise<void>;
}

/** 从 HTTPS / SSH / 本地仓库地址推导默认目录名（与纯 Rust 后端规则保持一致） */
function deriveFolderNameFromUrl(rawUrl: string): string {
  const trimmed = rawUrl.trim().replace(/^["']|["']$/g, '').trim();
  if (!trimmed) return '';
  const withoutQuery = trimmed.split(/[?#]/)[0] ?? '';
  const withoutSlash = withoutQuery.replace(/[\\/]+$/, '');
  if (!withoutSlash) return '';
  const parts = withoutSlash.split(/[\\/:]/).filter(Boolean);
  const last = parts[parts.length - 1] ?? '';
  const stripped = last.replace(/\.git$/i, '').trim();
  if (!stripped || stripped === '.' || stripped === '..') return '';
  return stripped.replace(/[<>:"|?*]/g, '');
}

function joinPreviewPath(parentDir: string, folderName: string): string {
  const cleanParent = parentDir.trim().replace(/[\\/]+$/, '');
  const cleanFolder = folderName.trim();
  if (!cleanParent || !cleanFolder) return '';
  const sep = cleanParent.includes('\\') || /^[a-zA-Z]:/.test(cleanParent) ? '\\' : '/';
  return `${cleanParent}${sep}${cleanFolder}`;
}

function readStoredCloneParent(): string {
  try {
    return window.localStorage.getItem(LAST_CLONE_PARENT_KEY)?.trim() ?? '';
  } catch {
    return '';
  }
}

function saveStoredCloneParent(dir: string): void {
  try {
    if (dir.trim()) {
      window.localStorage.setItem(LAST_CLONE_PARENT_KEY, dir.trim());
    }
  } catch {
    // 忽略无 localStorage 权限的嵌入式沙箱
  }
}

export const AddProjectModal: React.FC<AddProjectModalProps> = ({
  open,
  initialMode = 'local',
  defaultCloneParentDir = '',
  transport,
  hostBridge,
  onClose,
  onAddedSingle,
  onClonedProject,
}) => {
  const [mode, setMode] = useState<AddProjectModalMode>(initialMode);

  // 添加本地项目状态
  const [singlePath, setSinglePath] = useState('');
  const [busy, setBusy] = useState(false);
  const [picking, setPicking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // 克隆 Git 仓库状态
  const [cloneUrl, setCloneUrl] = useState('');
  const [parentDir, setParentDir] = useState('');
  const [folderName, setFolderName] = useState('');
  const [folderNameTouched, setFolderNameTouched] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [branch, setBranch] = useState('');
  const [shallowClone, setShallowClone] = useState(false);
  const [recurseSubmodules, setRecurseSubmodules] = useState(false);
  const [autoAdd, setAutoAdd] = useState(true);
  const [cloneJob, setCloneJob] = useState<GitCloneJobDto | null>(null);
  const [cancellingClone, setCancellingClone] = useState(false);

  const localInputRef = useRef<HTMLInputElement | null>(null);
  const cloneUrlInputRef = useRef<HTMLInputElement | null>(null);
  const logBoxRef = useRef<HTMLPreElement | null>(null);
  const tabsRailRef = useRef<HTMLDivElement | null>(null);
  const pickControllerRef = useRef<AbortController | null>(null);
  const handledJobDoneRef = useRef<string | null>(null);
  const isMountedRef = useRef(true);
  const wasOpenRef = useRef(false);
  const isCloningRef = useRef(false);

  const isCloning = cloneJob?.status === 'running';
  isCloningRef.current = isCloning;
  const modalBusy = busy || isCloning;

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  const derivedFolder = useMemo(() => deriveFolderNameFromUrl(cloneUrl), [cloneUrl]);
  const effectiveFolderName = folderNameTouched ? folderName.trim() : derivedFolder;
  const previewTargetPath = useMemo(
    () => joinPreviewPath(parentDir, effectiveFolderName),
    [effectiveFolderName, parentDir],
  );

  // 仅在弹窗由关闭转为打开的边沿初始化页签与智能默认父目录，避免克隆结束瞬间被误切回本地页签
  useEffect(() => {
    const justOpened = open && !wasOpenRef.current;
    wasOpenRef.current = open;
    if (!open) {
      pickControllerRef.current?.abort();
      pickControllerRef.current = null;
      setPicking(false);
      return;
    }
    if (!justOpened) return;
    setMode(initialMode);
    setError(null);
    setCancellingClone(false);
    if (!isCloningRef.current) {
      setCloneJob(null);
      handledJobDoneRef.current = null;
    }
    setParentDir((prev) => {
      if (prev.trim()) return prev;
      return readStoredCloneParent() || defaultCloneParentDir || '';
    });
  }, [defaultCloneParentDir, initialMode, open]);

  // 切换模式时聚焦主输入框
  useEffect(() => {
    if (!open) return;
    const timer = window.setTimeout(() => {
      if (mode === 'local') {
        localInputRef.current?.focus();
      } else {
        cloneUrlInputRef.current?.focus();
      }
    }, 20);
    return () => window.clearTimeout(timer);
  }, [mode, open]);

  // 未手动修改目标文件夹名时，随 URL 自动同步
  useEffect(() => {
    if (!folderNameTouched) {
      setFolderName(derivedFolder);
    }
  }, [derivedFolder, folderNameTouched]);

  // 卸载清理文件夹选择请求
  useEffect(() => {
    return () => {
      pickControllerRef.current?.abort();
      pickControllerRef.current = null;
    };
  }, []);

  // Esc 关闭（运行中不误关）
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !modalBusy) {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [modalBusy, onClose, open]);

  // 日志自动滚到底部
  useEffect(() => {
    if (logBoxRef.current) {
      logBoxRef.current.scrollTop = logBoxRef.current.scrollHeight;
    }
  }, [cloneJob?.logLines.length]);

  // 轮询后台非阻塞克隆任务（260ms 刷新阶段与进度条）
  useEffect(() => {
    if (!cloneJob || cloneJob.status !== 'running') return;
    let pollStopped = false;
    const jobId = cloneJob.jobId;

    const timer = window.setInterval(() => {
      void transport
        .cloneRepoStatus(jobId)
        .then((next) => {
          if (pollStopped || !isMountedRef.current) return;
          setCloneJob(next);
          if (next.status !== 'running') {
            pollStopped = true;
            window.clearInterval(timer);
            setCancellingClone(false);
            if (next.status === 'succeeded' && handledJobDoneRef.current !== next.jobId) {
              handledJobDoneRef.current = next.jobId;
              void onClonedProject(next)
                .then(() => {
                  if (isMountedRef.current) {
                    setCloneUrl('');
                    setFolderName('');
                    setFolderNameTouched(false);
                    setBranch('');
                    setCloneJob(null);
                    onClose();
                  }
                })
                .catch((err) => {
                  if (isMountedRef.current) {
                    setError(err instanceof Error ? err.message : String(err));
                  }
                });
            } else if (next.status === 'failed') {
              setError(next.error || '克隆仓库失败');
            }
          }
        })
        .catch((err) => {
          if (!pollStopped && isMountedRef.current) {
            setError(err instanceof Error ? err.message : String(err));
          }
        });
    }, 260);

    return () => {
      pollStopped = true;
      window.clearInterval(timer);
    };
  }, [cloneJob, onClonedProject, onClose, transport]);

  const { mounted, dataState } = usePresence(open, 155);
  const tabIndicator = useSlidingIndicator(tabsRailRef, '.pm-modal-seg-btn.is-active', [
    mode,
    mounted,
  ]);
  if (!mounted) return null;

  const handlePickFolder = async (target: 'local' | 'cloneParent') => {
    if (modalBusy) return;
    if (picking && hostBridge.hostKind === 'tauri') return;

    pickControllerRef.current?.abort();
    const controller = new AbortController();
    pickControllerRef.current = controller;
    setPicking(true);
    setError(null);

    try {
      const title = target === 'local' ? '选择本地项目文件夹' : '选择仓库存放父目录';
      const defaultPath =
        target === 'local' ? singlePath.trim() || undefined : parentDir.trim() || undefined;
      const picked = await hostBridge.pickDirectory(title, defaultPath, controller.signal);
      if (controller.signal.aborted) return;
      if (picked) {
        if (target === 'local') {
          setSinglePath(picked);
          window.setTimeout(() => localInputRef.current?.focus(), 0);
        } else {
          setParentDir(picked);
          saveStoredCloneParent(picked);
        }
        setError(null);
      }
    } catch (err) {
      if (!controller.signal.aborted) {
        setError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (pickControllerRef.current === controller) {
        pickControllerRef.current = null;
        setPicking(false);
      }
    }
  };

  const handleSubmitSingle = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!singlePath.trim() || modalBusy) return;
    setBusy(true);
    setError(null);
    try {
      await onAddedSingle(singlePath.trim());
      setSinglePath('');
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSubmitClone = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cloneUrl.trim() || !parentDir.trim() || modalBusy) return;
    setBusy(true);
    setError(null);
    handledJobDoneRef.current = null;
    try {
      saveStoredCloneParent(parentDir.trim());
      const started = await transport.cloneRepoStart({
        url: cloneUrl.trim(),
        parentDir: parentDir.trim(),
        folderName: effectiveFolderName || null,
        branch: branch.trim() || null,
        depth: shallowClone ? 1 : null,
        recurseSubmodules,
        autoAdd,
      });
      setCloneJob(started);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCancelClone = async () => {
    if (!cloneJob || cloneJob.status !== 'running' || cancellingClone) return;
    setCancellingClone(true);
    try {
      const next = await transport.cloneRepoCancel(cloneJob.jobId);
      setCloneJob(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setCancellingClone(false);
    }
  };

  const progressPct = Math.max(0, Math.min(100, cloneJob?.progressPct ?? 0));

  return (
    <div
      className="pm-modal-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      role="dialog"
      aria-modal="true"
      aria-label={mode === 'local' ? '添加本地项目' : '克隆 Git 仓库'}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !modalBusy) onClose();
      }}
    >
      <div className="pm-modal pm-add-modal" data-state={dataState}>
        <div className="pm-modal-header">
          <div className="pm-modal-head-left">
            <span className="pm-modal-title">
              {mode === 'local' ? '添加本地项目' : '克隆 Git 仓库'}
            </span>
          </div>
          <button
            type="button"
            className="pm-icon-btn"
            onClick={onClose}
            disabled={modalBusy}
            title={modalBusy ? '正在克隆中，请先取消或等待完成' : '关闭 (Esc)'}
            aria-label="关闭窗口"
          >
            <IconX size={13} />
          </button>
        </div>

        <div className="pm-modal-tabs-bar">
          <div
            ref={tabsRailRef}
            className={`pm-modal-tabs-rail ${tabIndicator.visible ? 'has-indicator' : ''}`}
            role="tablist"
            aria-label="添加项目方式"
          >
            {tabIndicator.visible && (
              <span
                className={`pm-tab-indicator ${tabIndicator.animated ? 'is-animated' : ''}`}
                style={{
                  width: tabIndicator.width,
                  transform: `translateX(${tabIndicator.left}px)`,
                }}
                aria-hidden="true"
              />
            )}
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'local'}
              className={`pm-modal-seg-btn ${mode === 'local' ? 'is-active' : ''}`}
              disabled={isCloning}
              onClick={() => {
                setError(null);
                setMode('local');
              }}
            >
              <IconPlus size={12} />
              <span>添加本地项目</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'clone'}
              className={`pm-modal-seg-btn ${mode === 'clone' ? 'is-active' : ''}`}
              disabled={isCloning}
              onClick={() => {
                setError(null);
                setMode('clone');
              }}
            >
              <IconGitClone size={12} />
              <span>克隆 Git 仓库</span>
            </button>
          </div>
        </div>

        <div className="pm-modal-body">
          <div key={mode} className="pm-panel-enter">
          {mode === 'local' ? (
            <form className="pm-modal-form" onSubmit={handleSubmitSingle}>
              <div className="pm-stat-sub">
                输入或选择本地工程文件夹路径；系统会自动识别 Git 仓库与严格{' '}
                <code className="pm-mono">.agents/steps</code> 开发步骤目录。
              </div>
              <div className="pm-input-row">
                <input
                  ref={localInputRef}
                  type="text"
                  className="pm-text-input pm-mono"
                  value={singlePath}
                  onChange={(e) => setSinglePath(e.target.value)}
                  placeholder="例如：F:\okzkx\projects-mgr"
                />
                {hostBridge.canPickDirectory && (
                  <button
                    type="button"
                    className="pm-btn"
                    onClick={() => void handlePickFolder('local')}
                    disabled={modalBusy}
                    title={
                      picking
                        ? '系统文件夹选择窗口已打开，点击可将其置前'
                        : '打开系统窗口选择本地文件夹'
                    }
                  >
                    <IconFolderOpen size={13} />
                    <span>{picking ? '选择中...' : '选择文件夹'}</span>
                  </button>
                )}
                <button
                  type="submit"
                  className="pm-btn pm-btn-primary"
                  disabled={modalBusy || !singlePath.trim()}
                >
                  {busy ? '加入中...' : '加入监控'}
                </button>
              </div>
            </form>
          ) : (
            <form className="pm-modal-form" onSubmit={handleSubmitClone}>
              <div className="pm-stat-sub">
                支持 HTTPS、SSH（如 <code className="pm-mono">git@github.com:org/repo.git</code>
                ）或本地裸仓库路径；克隆完成后默认自动加入监控并打开。
              </div>

              <label className="pm-form-field">
                <span className="pm-form-label">Git 仓库地址</span>
                <input
                  ref={cloneUrlInputRef}
                  type="text"
                  className="pm-text-input pm-mono"
                  value={cloneUrl}
                  disabled={isCloning}
                  onChange={(e) => setCloneUrl(e.target.value)}
                  placeholder="https://github.com/org/repo.git 或 git@github.com:org/repo.git"
                />
              </label>

              <div className="pm-form-field">
                <span className="pm-form-label">存放父目录</span>
                <div className="pm-input-row">
                  <input
                    type="text"
                    className="pm-text-input pm-mono"
                    value={parentDir}
                    disabled={isCloning}
                    onChange={(e) => setParentDir(e.target.value)}
                    placeholder="例如：F:\okzkx"
                  />
                  {hostBridge.canPickDirectory && (
                    <button
                      type="button"
                      className="pm-btn"
                      onClick={() => void handlePickFolder('cloneParent')}
                      disabled={modalBusy}
                      title={
                        picking
                          ? '系统文件夹选择窗口已打开，点击可将其置前'
                          : '选择克隆仓库的存放父目录'
                      }
                    >
                      <IconFolderOpen size={13} />
                      <span>{picking ? '选择中...' : '选择目录'}</span>
                    </button>
                  )}
                </div>
              </div>

              <label className="pm-form-field">
                <span className="pm-form-label">
                  目标文件夹名
                  {folderNameTouched && derivedFolder && folderName.trim() !== derivedFolder && (
                    <button
                      type="button"
                      className="pm-inline-link"
                      disabled={isCloning}
                      onClick={() => {
                        setFolderNameTouched(false);
                        setFolderName(derivedFolder);
                      }}
                    >
                      恢复默认 ({derivedFolder})
                    </button>
                  )}
                </span>
                <input
                  type="text"
                  className="pm-text-input pm-mono"
                  value={folderName}
                  disabled={isCloning}
                  onChange={(e) => {
                    setFolderNameTouched(true);
                    setFolderName(e.target.value);
                  }}
                  placeholder={derivedFolder || '粘贴仓库地址后自动推导'}
                />
              </label>

              {previewTargetPath && (
                <div className="pm-clone-preview pm-mono" title={previewTargetPath}>
                  <span className="pm-clone-preview-tag">落盘位置</span>
                  <span className="pm-clone-preview-path">{previewTargetPath}</span>
                </div>
              )}

              {/* 高级选项：Grid 0fr <-> 1fr 平滑展开 */}
              <div className="pm-clone-adv-wrap">
                <button
                  type="button"
                  className="pm-clone-adv-trigger"
                  aria-expanded={advancedOpen}
                  disabled={isCloning}
                  onClick={() => setAdvancedOpen((v) => !v)}
                >
                  <IconChevronRight
                    size={12}
                    className={`pm-collapsible-chevron ${advancedOpen ? 'is-open' : ''}`}
                  />
                  <span>高级选项（分支、浅克隆、子模块）</span>
                </button>
                <div className="pm-collapsible-body" data-open={advancedOpen ? 'true' : 'false'}>
                  <div className="pm-collapsible-inner">
                    <div className="pm-clone-adv-panel">
                      <label className="pm-form-field">
                        <span className="pm-form-label">指定分支或标签（留空则使用默认分支）</span>
                        <input
                          type="text"
                          className="pm-text-input pm-mono"
                          value={branch}
                          disabled={isCloning}
                          onChange={(e) => setBranch(e.target.value)}
                          placeholder="例如：main / develop / v1.0.0"
                        />
                      </label>
                      <div className="pm-clone-checks">
                        <label className="pm-check-inline">
                          <input
                            type="checkbox"
                            checked={shallowClone}
                            disabled={isCloning}
                            onChange={(e) => setShallowClone(e.target.checked)}
                          />
                          <span>浅克隆（仅拉取最近 1 笔提交，大仓库更快）</span>
                        </label>
                        <label className="pm-check-inline">
                          <input
                            type="checkbox"
                            checked={recurseSubmodules}
                            disabled={isCloning}
                            onChange={(e) => setRecurseSubmodules(e.target.checked)}
                          />
                          <span>递归初始化并拉取子模块（--recurse-submodules）</span>
                        </label>
                        <label className="pm-check-inline">
                          <input
                            type="checkbox"
                            checked={autoAdd}
                            disabled={isCloning}
                            onChange={(e) => setAutoAdd(e.target.checked)}
                          />
                          <span>克隆完成后自动加入监控并打开该项目</span>
                        </label>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              {cloneJob && (
                <div className={`pm-clone-progress-card is-${cloneJob.status}`}>
                  <div className="pm-clone-progress-head">
                    <span className="pm-clone-phase">{cloneJob.phase}</span>
                    <span className="pm-mono pm-clone-pct">
                      {cloneJob.status === 'running'
                        ? `${progressPct}%`
                        : cloneJob.status === 'succeeded'
                          ? '100%'
                          : cloneJob.status === 'cancelled'
                            ? '已取消'
                            : '失败'}
                    </span>
                  </div>
                  <div className="pm-clone-bar">
                    <div
                      className={`pm-clone-bar-fill is-${cloneJob.status}`}
                      style={{ width: `${cloneJob.status === 'succeeded' ? 100 : progressPct}%` }}
                    />
                  </div>
                  {cloneJob.logLines.length > 0 && (
                    <pre className="pm-clone-log pm-mono" ref={logBoxRef}>
                      {cloneJob.logLines.join('\n')}
                    </pre>
                  )}
                </div>
              )}

              <div className="pm-modal-footer-row">
                {isCloning ? (
                  <button
                    type="button"
                    className="pm-btn pm-btn-danger-outline"
                    disabled={cancellingClone}
                    onClick={() => void handleCancelClone()}
                  >
                    {cancellingClone ? '正在取消...' : '取消克隆'}
                  </button>
                ) : (
                  <button
                    type="button"
                    className="pm-btn pm-btn-subtle"
                    disabled={busy}
                    onClick={onClose}
                  >
                    取消
                  </button>
                )}
                <button
                  type="submit"
                  className="pm-btn pm-btn-primary"
                  disabled={modalBusy || !cloneUrl.trim() || !parentDir.trim()}
                >
                  <IconGitClone size={12} />
                  <span>{isCloning ? '正在克隆...' : busy ? '启动中...' : '开始克隆'}</span>
                </button>
              </div>
            </form>
          )}
          </div>

          {error && <div className="pm-inline-error">{error}</div>}
        </div>
      </div>
    </div>
  );
};
