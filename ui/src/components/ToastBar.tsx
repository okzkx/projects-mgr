import React from 'react';
import { IconX } from './Icons';

export interface ToastItem {
  id: number;
  message: string;
  tone?: 'info' | 'error';
  actionLabel?: string;
  onAction?: () => void;
  closing?: boolean;
}

interface ToastBarProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

export const ToastBar: React.FC<ToastBarProps> = ({ toasts, onDismiss }) => {
  if (toasts.length === 0) return null;
  return (
    <div className="pm-toast-stack" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div
          key={t.id}
          className="pm-toast-shell"
          data-state={t.closing ? 'exit' : 'open'}
          aria-hidden={t.closing || undefined}
        >
          <div className="pm-toast-shell-inner">
            <div className={`pm-toast ${t.tone === 'error' ? 'is-error' : ''}`}>
              <span>{t.message}</span>
              {t.actionLabel && t.onAction && (
                <button
                  type="button"
                  className="pm-toast-action"
                  onClick={() => {
                    t.onAction?.();
                    onDismiss(t.id);
                  }}
                >
                  {t.actionLabel}
                </button>
              )}
              <button
                type="button"
                className="pm-card-op-btn"
                onClick={() => onDismiss(t.id)}
                title="关闭提示"
              >
                <IconX size={11} />
              </button>
            </div>
          </div>
        </div>
      ))}
    </div>
  );
};
