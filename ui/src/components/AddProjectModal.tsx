import React, { useEffect, useState } from 'react';
import type { HostBridge } from '../host/types';
import { IconFolderOpen, IconX } from './Icons';

interface AddProjectModalProps {
  open: boolean;
  hostBridge: HostBridge;
  onClose: () => void;
  onAddedSingle: (path: string) => Promise<void>;
}

export const AddProjectModal: React.FC<AddProjectModalProps> = ({
  open,
  hostBridge,
  onClose,
  onAddedSingle,
}) => {
  const [singlePath, setSinglePath] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !busy) {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, busy, onClose]);

  if (!open) return null;

  const handlePickSingle = async () => {
    const picked = await hostBridge.pickDirectory('选择本地项目文件夹', singlePath || undefined);
    if (picked) {
      setSinglePath(picked);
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

  return (
    <div
      className="pm-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="添加本地项目"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      <div className="pm-modal">
        <div className="pm-modal-header">
          <span className="pm-modal-title">添加本地项目</span>
          <button
            type="button"
            className="pm-icon-btn"
            onClick={onClose}
            disabled={busy}
            title="关闭"
          >
            <IconX size={13} />
          </button>
        </div>

        <div className="pm-modal-body">
          <form
            onSubmit={handleSubmitSingle}
            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
          >
            <div className="pm-stat-sub">
              输入或选择本地工程文件夹路径；系统会自动识别 Git 仓库与严格{' '}
              <code className="pm-mono">.agents/steps</code> 开发步骤目录。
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

          {error && <div className="pm-inline-error">{error}</div>}
        </div>
      </div>
    </div>
  );
};
