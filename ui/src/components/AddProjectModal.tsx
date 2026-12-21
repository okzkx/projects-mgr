import React, { useEffect, useState } from 'react';
import type { HostBridge } from '../host/types';
import type { ProjectsMgrTransport } from '../transport/types';
import {
  pathCompareKey,
  type LegacyImportPreview,
  type ScannedProjectCandidate,
} from '../types/workspace';
import { IconFolderOpen, IconX } from './Icons';

interface AddProjectModalProps {
  open: boolean;
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  initialLegacyPreview: LegacyImportPreview | null;
  onClose: () => void;
  onAddedSingle: (path: string) => Promise<void>;
  onAddedBatch: (paths: string[]) => Promise<void>;
  onImportedLegacy: () => Promise<void>;
}

type ModalTab = 'single' | 'scan' | 'legacy';

export const AddProjectModal: React.FC<AddProjectModalProps> = ({
  open,
  transport,
  hostBridge,
  initialLegacyPreview,
  onClose,
  onAddedSingle,
  onAddedBatch,
  onImportedLegacy,
}) => {
  const [tab, setTab] = useState<ModalTab>('single');
  const [singlePath, setSinglePath] = useState('');
  const [scanDir, setScanDir] = useState('');
  const [scanned, setScanned] = useState<ScannedProjectCandidate[] | null>(null);
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(() => new Set());
  const [legacyPreview, setLegacyPreview] = useState<LegacyImportPreview | null>(
    initialLegacyPreview,
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    void transport
      .previewLegacyImport()
      .then((res) => setLegacyPreview(res))
      .catch(() => {});
  }, [open, transport]);

  if (!open) return null;

  const handlePickSingle = async () => {
    const picked = await hostBridge.pickDirectory('选择本地项目文件夹', singlePath || undefined);
    if (picked) {
      setSinglePath(picked);
      setError(null);
    }
  };

  const handlePickScan = async () => {
    const picked = await hostBridge.pickDirectory('选择要扫描的父目录', scanDir || undefined);
    if (picked) {
      setScanDir(picked);
      setError(null);
    }
  };

  const handleSubmitSingle = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!singlePath.trim() || busy) return;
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

  const handleRunScan = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!scanDir.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const list = await transport.scanParentDirectory(scanDir.trim());
      setScanned(list);
      const nextSel = new Set<string>();
      for (const item of list) {
        if (!item.already_added) {
          nextSel.add(pathCompareKey(item.path));
        }
      }
      setSelectedKeys(nextSel);
      if (list.length === 0) {
        setError('该父目录下未发现任何可加入的子项目目录');
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleBatchAdd = async () => {
    if (!scanned || busy) return;
    const paths = scanned
      .filter((c) => !c.already_added && selectedKeys.has(pathCompareKey(c.path)))
      .map((c) => c.path);
    if (paths.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await onAddedBatch(paths);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleImportLegacy = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await onImportedLegacy();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const unaddedScanned = (scanned ?? []).filter((c) => !c.already_added);

  return (
    <div
      className="pm-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="添加或导入本地项目"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="pm-modal">
        <div className="pm-modal-header">
          <span className="pm-modal-title">添加与导入本地项目</span>
          <button type="button" className="pm-icon-btn" onClick={onClose} title="关闭">
            <IconX size={13} />
          </button>
        </div>

        <div className="pm-modal-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'single'}
            className={`pm-modal-tab ${tab === 'single' ? 'is-active' : ''}`}
            onClick={() => {
              setTab('single');
              setError(null);
            }}
          >
            添加目录
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'scan'}
            className={`pm-modal-tab ${tab === 'scan' ? 'is-active' : ''}`}
            onClick={() => {
              setTab('scan');
              setError(null);
            }}
          >
            扫描父目录（两层）
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'legacy'}
            className={`pm-modal-tab ${tab === 'legacy' ? 'is-active' : ''}`}
            onClick={() => {
              setTab('legacy');
              setError(null);
            }}
          >
            导入旧插件清单
            {legacyPreview && legacyPreview.candidates.length > 0
              ? ` (${legacyPreview.candidates.length})`
              : ''}
          </button>
        </div>

        <div className="pm-modal-body">
          {tab === 'single' && (
            <form onSubmit={handleSubmitSingle} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div className="pm-stat-sub">
                输入或选择本地工程文件夹路径；系统会自动识别 Git 仓库与严格 `.agents/steps` 开发步骤目录。
              </div>
              <div className="pm-input-row">
                <input
                  type="text"
                  className="pm-text-input pm-mono"
                  value={singlePath}
                  autoFocus
                  onChange={(e) => setSinglePath(e.target.value)}
                  placeholder="例如：F:\okzkx\projects-mgr"
                />
                {hostBridge.canPickDirectory && (
                  <button
                    type="button"
                    className="pm-btn"
                    onClick={() => void handlePickSingle()}
                    disabled={busy}
                  >
                    <IconFolderOpen size={13} />
                    <span>选择...</span>
                  </button>
                )}
                <button
                  type="submit"
                  className="pm-btn pm-btn-primary"
                  disabled={busy || !singlePath.trim()}
                >
                  {busy ? '加入中...' : '加入监控'}
                </button>
              </div>
            </form>
          )}

          {tab === 'scan' && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <form className="pm-input-row" onSubmit={handleRunScan}>
                <input
                  type="text"
                  className="pm-text-input pm-mono"
                  value={scanDir}
                  onChange={(e) => setScanDir(e.target.value)}
                  placeholder="输入工作区父目录，如 F:\okzkx"
                />
                {hostBridge.canPickDirectory && (
                  <button
                    type="button"
                    className="pm-btn"
                    onClick={() => void handlePickScan()}
                    disabled={busy}
                  >
                    <IconFolderOpen size={13} />
                    <span>选择...</span>
                  </button>
                )}
                <button
                  type="submit"
                  className="pm-btn pm-btn-primary"
                  disabled={busy || !scanDir.trim()}
                >
                  {busy ? '扫描中...' : '开始扫描'}
                </button>
              </form>

              {scanned && scanned.length > 0 && (
                <>
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'space-between',
                      fontSize: 12,
                    }}
                  >
                    <span>
                      发现 {scanned.length} 个目录（{unaddedScanned.length} 个尚未加入）
                    </span>
                    {unaddedScanned.length > 0 && (
                      <button
                        type="button"
                        className="pm-btn"
                        onClick={() => {
                          if (selectedKeys.size === unaddedScanned.length) {
                            setSelectedKeys(new Set());
                          } else {
                            setSelectedKeys(
                              new Set(unaddedScanned.map((c) => pathCompareKey(c.path))),
                            );
                          }
                        }}
                      >
                        {selectedKeys.size === unaddedScanned.length ? '全不选' : '全选未加入'}
                      </button>
                    )}
                  </div>

                  <div className="pm-scan-list">
                    {scanned.map((item) => {
                      const key = pathCompareKey(item.path);
                      const checked = item.already_added || selectedKeys.has(key);
                      return (
                        <label
                          key={item.path}
                          className={`pm-scan-row ${item.already_added ? 'is-added' : ''}`}
                          title={item.path}
                        >
                          <input
                            type="checkbox"
                            disabled={item.already_added}
                            checked={checked}
                            onChange={() => {
                              setSelectedKeys((prev) => {
                                const next = new Set(prev);
                                if (next.has(key)) next.delete(key);
                                else next.add(key);
                                return next;
                              });
                            }}
                          />
                          <span style={{ fontWeight: 600 }}>{item.name}</span>
                          {item.parent_hint && (
                            <span className="pm-parent-hint pm-mono">{item.parent_hint}</span>
                          )}
                          {item.is_git_repo && <span className="pm-pill">Git</span>}
                          {item.has_steps_dir && <span className="pm-pill is-accent">步骤</span>}
                          {item.already_added && <span className="pm-pill">已监控</span>}
                        </label>
                      );
                    })}
                  </div>

                  {unaddedScanned.length > 0 && (
                    <button
                      type="button"
                      className="pm-btn pm-btn-primary"
                      disabled={busy || selectedKeys.size === 0}
                      onClick={() => void handleBatchAdd()}
                    >
                      {busy ? '批量加入中...' : `批量加入选中的 ${selectedKeys.size} 个项目`}
                    </button>
                  )}
                </>
              )}
            </div>
          )}

          {tab === 'legacy' && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div className="pm-stat-sub">
                只读扫描本机旧版 <code>agy-projects</code> 与 <code>agy-steps</code> 的清单文件，合并去重导入，绝不修改源文件。
              </div>
              {legacyPreview && legacyPreview.candidates.length > 0 ? (
                <>
                  <div className="pm-stat-sub">
                    检测到来源：{legacyPreview.sources_found.join('、') || '本机插件'}，可导入{' '}
                    <strong>{legacyPreview.candidates.length}</strong> 个有效本地目录
                    {legacyPreview.skipped_missing > 0
                      ? `（已忽略 ${legacyPreview.skipped_missing} 个失效路径）`
                      : ''}
                    。
                  </div>
                  <div className="pm-scan-list">
                    {legacyPreview.candidates.map((c) => (
                      <div key={c.path} className="pm-scan-row">
                        <span style={{ fontWeight: 600 }}>{c.name}</span>
                        <span className="pm-mono" style={{ color: 'var(--fg-muted)', fontSize: 11 }}>
                          {c.path}
                        </span>
                      </div>
                    ))}
                  </div>
                  <button
                    type="button"
                    className="pm-btn pm-btn-primary"
                    disabled={busy}
                    onClick={() => void handleImportLegacy()}
                  >
                    {busy ? '导入中...' : `一键只读导入 ${legacyPreview.candidates.length} 个项目`}
                  </button>
                </>
              ) : (
                <div className="pm-slot-note">
                  本机未检测到可导入的旧版插件项目清单，或其中目录均已失效。
                </div>
              )}
            </div>
          )}

          {error && <div className="pm-inline-error">{error}</div>}
        </div>
      </div>
    </div>
  );
};
