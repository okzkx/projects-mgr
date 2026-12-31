import React, { useEffect, useRef, useState } from 'react';
import type { GitRepoOverviewDto } from '../../types/git';
import { usePresence } from '../../utils/usePresence';
import {
  IconBranch,
  IconCheck,
  IconChevronDown,
  IconChevronRight,
  IconPlus,
  IconRemote,
  IconStash,
  IconTrash,
} from './GitIcons';

interface BranchStashMenuProps {
  overview: GitRepoOverviewDto;
  busy?: boolean;
  onCheckoutBranch: (name: string, isRemote: boolean) => Promise<void>;
  onCreateBranch: (name: string, checkout: boolean) => Promise<void>;
  onDeleteBranch: (name: string) => Promise<void>;
  onStashAction: (
    action: 'push' | 'pop' | 'apply' | 'drop',
    opts?: { index?: number; refName?: string; message?: string; includeUntracked?: boolean },
  ) => Promise<void>;
}

export const BranchStashMenu: React.FC<BranchStashMenuProps> = ({
  overview,
  busy = false,
  onCheckoutBranch,
  onCreateBranch,
  onDeleteBranch,
  onStashAction,
}) => {
  const [open, setOpen] = useState(false);
  const { mounted: popoverMounted, dataState: popoverState } = usePresence(open, 120);
  const [branchFilter, setBranchFilter] = useState('');
  const [newBranchName, setNewBranchName] = useState('');
  const [checkoutOnCreate, setCheckoutOnCreate] = useState(true);
  const [showRemotes, setShowRemotes] = useState(false);
  const [confirmDeleteBranch, setConfirmDeleteBranch] = useState<string | null>(null);
  const [stashMsg, setStashMsg] = useState('');
  const [includeUntracked, setIncludeUntracked] = useState(true);
  const [confirmDropStash, setConfirmDropStash] = useState<string | null>(null);
  const [menuError, setMenuError] = useState<string | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open]);

  const query = branchFilter.trim().toLowerCase();
  const filteredLocalBranches = (overview.localBranches || []).filter((b) =>
    b.name.toLowerCase().includes(query),
  );
  const filteredRemoteBranches = (overview.remoteBranches || []).filter((b) =>
    b.name.toLowerCase().includes(query),
  );

  const handleCreateBranch = async () => {
    const trimmed = newBranchName.trim();
    if (!trimmed) return;
    setMenuError(null);
    try {
      await onCreateBranch(trimmed, checkoutOnCreate);
      setNewBranchName('');
      if (checkoutOnCreate) setOpen(false);
    } catch (err) {
      setMenuError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="branch-stash-wrap" ref={containerRef}>
      <button
        type="button"
        className={`bar-pill branch-pill ${open ? 'is-open' : ''}`}
        onClick={() => {
          setMenuError(null);
          setConfirmDropStash(null);
          setConfirmDeleteBranch(null);
          setOpen((v) => !v);
        }}
        title={
          overview.upstream
            ? `${overview.branch} → ${overview.upstream}（点击管理分支、Worktree 与 Stash）`
            : `${overview.branch}（点击管理分支、Worktree 与 Stash）`
        }
      >
        <IconBranch size={13} />
        <span className="pill-title mono">{overview.branch}</span>
        {overview.isDetached && <span className="micro-tag">DETACHED</span>}
        {(overview.ahead > 0 || overview.behind > 0) && (
          <span className="ab-badge mono">
            {overview.ahead > 0 ? `↑${overview.ahead}` : ''}
            {overview.behind > 0 ? `↓${overview.behind}` : ''}
          </span>
        )}
        {overview.activeOperation && <span className="op-tag">{overview.activeOperation}</span>}
        {overview.stashes.length > 0 && (
          <span className="stash-count" title={`${overview.stashes.length} 个 Stash`}>
            <IconStash size={11} />
            {overview.stashes.length}
          </span>
        )}
        <IconChevronDown size={12} className="pill-caret" />
      </button>

      {popoverMounted && (
        <div
          className="popover branch-popover"
          data-state={popoverState}
          aria-hidden={popoverState === 'exit' || undefined}
          role="dialog"
          aria-label="分支、Worktree 与 Stash"
        >
          <div className="popover-section">
            <div className="popover-label-row">
              <span className="popover-label">本地分支 ({overview.localBranches.length})</span>
            </div>
            <input
              type="text"
              className="text-input"
              value={branchFilter}
              onChange={(e) => setBranchFilter(e.target.value)}
              placeholder="筛选本地或远端分支..."
            />

            <div className="inline-form">
              <input
                type="text"
                className="text-input mono"
                value={newBranchName}
                onChange={(e) => setNewBranchName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void handleCreateBranch();
                  }
                }}
                placeholder="新建分支名..."
              />
              <label className="amend-toggle" title="创建后立即切换到新分支">
                <input
                  type="checkbox"
                  checked={checkoutOnCreate}
                  onChange={(e) => setCheckoutOnCreate(e.target.checked)}
                />
                <span>切换</span>
              </label>
              <button
                type="button"
                className="btn"
                disabled={busy || !newBranchName.trim()}
                onClick={() => void handleCreateBranch()}
              >
                <IconPlus size={11} />
                新建
              </button>
            </div>

            <div className="popover-list">
              {filteredLocalBranches.map((b) => {
                const isConfirmDel = confirmDeleteBranch === b.name;
                return (
                  <div
                    key={b.name}
                    className={`popover-branch-row ${b.isCurrent ? 'is-active' : ''}`}
                  >
                    <button
                      type="button"
                      className="popover-item"
                      disabled={busy}
                      onClick={async () => {
                        if (b.isCurrent) {
                          setOpen(false);
                          return;
                        }
                        setMenuError(null);
                        try {
                          await onCheckoutBranch(b.name, false);
                          setOpen(false);
                        } catch (err) {
                          setMenuError(err instanceof Error ? err.message : String(err));
                        }
                      }}
                    >
                      <div className="popover-item-main">
                        <IconBranch size={12} />
                        <span className="item-name mono" title={b.subject || b.name}>
                          {b.name}
                        </span>
                        {b.isCurrent && <IconCheck size={12} className="check-accent" />}
                        <span className="item-sha mono">{b.sha}</span>
                      </div>
                    </button>

                    {!b.isCurrent && (
                      isConfirmDel ? (
                        <div className="inline-confirm">
                          <button
                            type="button"
                            className="mini-btn danger"
                            disabled={busy}
                            onClick={async () => {
                              setMenuError(null);
                              try {
                                await onDeleteBranch(b.name);
                                setConfirmDeleteBranch(null);
                              } catch (err) {
                                setMenuError(err instanceof Error ? err.message : String(err));
                              }
                            }}
                          >
                            安全删
                          </button>
                          <button
                            type="button"
                            className="mini-btn"
                            onClick={() => setConfirmDeleteBranch(null)}
                          >
                            取消
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          className="icon-btn danger-hover"
                          disabled={busy}
                          title={`安全删除分支 ${b.name}（git branch -d，未合入将拒绝）`}
                          onClick={() => setConfirmDeleteBranch(b.name)}
                        >
                          <IconTrash size={11} />
                        </button>
                      )
                    )}
                  </div>
                );
              })}
              {filteredLocalBranches.length === 0 && (
                <div className="popover-empty">没有匹配的本地分支</div>
              )}
            </div>
          </div>

          {overview.remoteBranches.length > 0 && (
            <div className="popover-section">
              <button
                type="button"
                className="popover-label-row"
                style={{
                  border: 'none',
                  background: 'transparent',
                  padding: 0,
                  cursor: 'pointer',
                  textAlign: 'left',
                }}
                onClick={() => setShowRemotes((v) => !v)}
              >
                <span className="popover-label">
                  远端分支 ({filteredRemoteBranches.length}/{overview.remoteBranches.length})
                </span>
                {showRemotes ? <IconChevronDown size={12} /> : <IconChevronRight size={12} />}
              </button>
              {showRemotes && (
                <div className="popover-list">
                  {filteredRemoteBranches.map((b) => (
                    <div key={b.name} className="popover-branch-row">
                      <button
                        type="button"
                        className="popover-item"
                        disabled={busy}
                        title="检出并跟踪此远端分支"
                        onClick={async () => {
                          setMenuError(null);
                          try {
                            await onCheckoutBranch(b.name, true);
                            setOpen(false);
                          } catch (err) {
                            setMenuError(err instanceof Error ? err.message : String(err));
                          }
                        }}
                      >
                        <div className="popover-item-main">
                          <IconRemote size={11} />
                          <span className="item-name mono">{b.name}</span>
                          <span className="item-sha mono">{b.sha}</span>
                        </div>
                      </button>
                    </div>
                  ))}
                  {filteredRemoteBranches.length === 0 && (
                    <div className="popover-empty">没有匹配的远端分支</div>
                  )}
                </div>
              )}
            </div>
          )}

          {overview.worktrees.length > 0 && (
            <div className="popover-section">
              <div className="popover-label">Worktree ({overview.worktrees.length})</div>
              <div className="popover-list">
                {overview.worktrees.map((wt) => (
                  <div key={wt.path} className="worktree-row" title={wt.path}>
                    <div className="stash-meta">
                      <span className="mono">{wt.branch}</span>
                      {wt.isCurrent && <span className="micro-tag accent">当前</span>}
                      <span className="item-sha mono">{wt.head}</span>
                    </div>
                    <div className="worktree-path mono">{wt.path}</div>
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="popover-section">
            <div className="popover-label-row">
              <span className="popover-label">Stash 暂存栈 ({overview.stashes.length})</span>
              <label className="amend-toggle">
                <input
                  type="checkbox"
                  checked={includeUntracked}
                  onChange={(e) => setIncludeUntracked(e.target.checked)}
                />
                <span>含未跟踪</span>
              </label>
            </div>
            <div className="inline-form">
              <input
                type="text"
                className="text-input"
                value={stashMsg}
                onChange={(e) => setStashMsg(e.target.value)}
                placeholder="Stash 中文备注（可选）"
              />
              <button
                type="button"
                className="btn"
                disabled={busy}
                onClick={async () => {
                  setMenuError(null);
                  try {
                    await onStashAction('push', {
                      message: stashMsg.trim() || undefined,
                      includeUntracked,
                    });
                    setStashMsg('');
                  } catch (err) {
                    setMenuError(err instanceof Error ? err.message : String(err));
                  }
                }}
              >
                保存 Stash
              </button>
            </div>
            {overview.stashes.length > 0 && (
              <div className="popover-list">
                {overview.stashes.map((s) => (
                  <div key={s.ref} className="stash-row">
                    <div className="stash-meta">
                      <span className="mono stash-ref">{s.ref}</span>
                      <span className="stash-msg" title={s.message}>
                        {s.message}
                      </span>
                      <span className="stash-time">{s.relDate}</span>
                    </div>
                    <div className="stash-actions">
                      <button
                        type="button"
                        className="mini-btn"
                        disabled={busy}
                        onClick={async () => {
                          setMenuError(null);
                          try {
                            await onStashAction('pop', { index: s.index, refName: s.ref });
                          } catch (err) {
                            setMenuError(err instanceof Error ? err.message : String(err));
                          }
                        }}
                      >
                        Pop
                      </button>
                      <button
                        type="button"
                        className="mini-btn"
                        disabled={busy}
                        onClick={async () => {
                          setMenuError(null);
                          try {
                            await onStashAction('apply', { index: s.index, refName: s.ref });
                          } catch (err) {
                            setMenuError(err instanceof Error ? err.message : String(err));
                          }
                        }}
                      >
                        Apply
                      </button>
                      {confirmDropStash === s.ref ? (
                        <>
                          <button
                            type="button"
                            className="mini-btn danger"
                            disabled={busy}
                            onClick={async () => {
                              setMenuError(null);
                              try {
                                await onStashAction('drop', { index: s.index, refName: s.ref });
                                setConfirmDropStash(null);
                              } catch (err) {
                                setMenuError(err instanceof Error ? err.message : String(err));
                              }
                            }}
                          >
                            确认删
                          </button>
                          <button
                            type="button"
                            className="mini-btn"
                            onClick={() => setConfirmDropStash(null)}
                          >
                            取消
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="mini-btn"
                          disabled={busy}
                          onClick={() => setConfirmDropStash(s.ref)}
                        >
                          Drop
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {menuError && <div className="popover-error">{menuError}</div>}
        </div>
      )}
    </div>
  );
};
