import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ProjectsMgrTransport } from '../transport/types';
import type {
  AiChatStoreDto,
  AiProfileDto,
  AiReplyLinkDto,
  ChatContextChipInput,
} from '../types/ai';
import type { NavigationTarget } from '../types/files';
import { usePresence } from '../utils/usePresence';

const MAX_CHIP_BUDGET = 12_000;

interface AiChatDrawerProps {
  open: boolean;
  projectPath: string;
  projectName: string;
  width: number;
  transport: ProjectsMgrTransport;
  pendingChips: ChatContextChipInput[];
  onRemoveChip: (id: string) => void;
  onClearChips: () => void;
  onResizeWidth: (w: number) => void;
  onResizeCommit: (w: number) => void;
  onResizingChange?: (resizing: boolean) => void;
  onClose: () => void;
  onNavigateTarget: (target: NavigationTarget) => void;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

const CHIP_TAG_MAP: Record<ChatContextChipInput['kind'], string> = {
  file: '文件',
  code_selection: '选区',
  git_diff: 'Diff',
  git_commit: '提交',
  step_segment: '步骤',
  fix_item: '修复',
};

export const AiChatDrawer: React.FC<AiChatDrawerProps> = ({
  open,
  projectPath,
  projectName,
  width,
  transport,
  pendingChips,
  onRemoveChip,
  onClearChips,
  onResizeWidth,
  onResizeCommit,
  onResizingChange,
  onClose,
  onNavigateTarget,
  onToast,
}) => {
  const { mounted, dataState } = usePresence(open, 175);
  const [store, setStore] = useState<AiChatStoreDto | null>(null);
  const [profiles, setProfiles] = useState<AiProfileDto[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState<string>('');
  const [input, setInput] = useState('');
  const [dragging, setDragging] = useState(false);

  // 当前流式回复状态
  const [activeRunId, setActiveRunId] = useState<string | null>(null);
  const [streamText, setStreamText] = useState('');
  const [streamStage, setStreamStage] = useState<string | null>(null);
  const [streamLinks, setStreamLinks] = useState<AiReplyLinkDto[]>([]);
  const [sending, setSending] = useState(false);

  const listRef = useRef<HTMLDivElement | null>(null);
  const activeRunIdRef = useRef<string | null>(null);
  activeRunIdRef.current = activeRunId;
  const projectPathRef = useRef(projectPath);
  projectPathRef.current = projectPath;

  const loadChat = useCallback(async () => {
    try {
      const data = await transport.aiChatLoad(projectPath);
      setStore(data);
    } catch (err) {
      onToast(`加载项目 AI 对话失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    }
  }, [onToast, projectPath, transport]);

  // 切换项目或展开抽屉时严格按项目隔离加载会话（收起态零无谓 IPC）
  useEffect(() => {
    if (!open) return;
    setActiveRunId(null);
    setStreamText('');
    setStreamStage(null);
    setStreamLinks([]);
    setSending(false);
    void loadChat();
  }, [loadChat, open]);

  // 加载可用模型 Profile 下拉
  useEffect(() => {
    if (!open) return;
    void transport
      .aiGetOverview()
      .then((ov) => {
        setProfiles(ov.profiles);
        setSelectedProfileId(
          (prev) =>
            prev || ov.defaultApiProfileId || ov.defaultCliProfileId || ov.profiles[0]?.id || '',
        );
      })
      .catch(() => {});
  }, [open, transport]);

  // 订阅流式回复事件
  useEffect(() => {
    const unsub = transport.subscribeAiStream((ev) => {
      if (!activeRunIdRef.current || ev.run_id !== activeRunIdRef.current) return;
      if (ev.stream_kind === 'stage') {
        setStreamStage(ev.text);
      } else if (ev.stream_kind === 'chunk') {
        setStreamText((prev) => prev + (ev.text ?? ''));
      } else if (ev.stream_kind === 'finished') {
        const finalReply = ev.text ?? '';
        setSending(false);
        setActiveRunId(null);
        setStreamStage(null);
        setStreamText('');
        setStreamLinks([]);
        if (finalReply.trim()) {
          void transport
            .aiExtractReplyLinks(projectPathRef.current, finalReply)
            .then(setStreamLinks)
            .catch(() => {});
        }
        // 后台线程写盘完成后刷新持久化会话（含校验后的反向跳转链接）
        window.setTimeout(() => {
          void transport
            .aiChatLoad(projectPathRef.current)
            .then((fresh) => {
              setStore(fresh);
              setStreamLinks([]);
            })
            .catch(() => {});
        }, 120);
      } else if (ev.stream_kind === 'failed') {
        setSending(false);
        setActiveRunId(null);
        setStreamStage(null);
        onToast(`AI 回复失败：${ev.text ?? '未知错误'}`, { tone: 'error' });
      } else if (ev.stream_kind === 'cancelled') {
        setSending(false);
        setActiveRunId(null);
        setStreamStage(null);
        setStreamText('');
        onToast('已中止本次 AI 对话');
      }
    });
    return unsub;
  }, [onToast, transport]);

  const activeSession = useMemo(() => {
    if (!store) return null;
    return (
      store.sessions.find((s) => s.id === store.activeSessionId) ?? store.sessions[0] ?? null
    );
  }, [store]);

  useEffect(() => {
    if (listRef.current) {
      listRef.current.scrollTop = listRef.current.scrollHeight;
    }
  }, [activeSession?.messages.length, streamText]);

  const totalChipChars = useMemo(
    () => pendingChips.reduce((acc, c) => acc + c.content.length, 0),
    [pendingChips],
  );

  const handleStartResize = (e: React.MouseEvent) => {
    e.preventDefault();
    setDragging(true);
    onResizingChange?.(true);
    const startX = e.clientX;
    const startW = width;
    let latestW = startW;
    const onMove = (mv: MouseEvent) => {
      latestW = Math.min(560, Math.max(280, startW + (startX - mv.clientX)));
      onResizeWidth(latestW);
    };
    const onUp = () => {
      setDragging(false);
      onResizingChange?.(false);
      onResizeCommit(latestW);
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  const handleSend = async () => {
    const trimmed = input.trim();
    if (!trimmed || sending) return;
    setSending(true);
    setStreamText('');
    setStreamStage('正在连接模型...');
    setStreamLinks([]);
    try {
      const res = await transport.aiChatSend({
        repoPath: projectPath,
        message: trimmed,
        chips: pendingChips,
        profileId: selectedProfileId || null,
      });
      setStore(res.store);
      setActiveRunId(res.runId);
      setInput('');
      onClearChips();
      if (res.truncated) {
        onToast('上下文超过 12,000 字符上限，已温和截断保护 Token 预算');
      }
    } catch (err) {
      setSending(false);
      setStreamStage(null);
      onToast(`发送失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    }
  };

  if (!mounted) return null;

  return (
    <aside
      className="pm-chat-drawer"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      style={{ width }}
      aria-label="项目上下文 AI 对话抽屉"
    >
      <div
        className={`pm-chat-resizer ${dragging ? 'is-dragging' : ''}`}
        onMouseDown={handleStartResize}
        title="左右拖拽调整 AI 对话抽屉宽度"
      />

      <div className="pm-chat-head">
        <div className="pm-chat-head-row">
          <strong style={{ fontSize: 12.5 }}>AI 上下文对话 · {projectName}</strong>
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            onClick={onClose}
            title="收起对话抽屉 (Ctrl+J)"
          >
            收起
          </button>
        </div>

        <div className="pm-chat-head-row">
          <select
            className="pm-ai-select"
            style={{ flex: 1, minWidth: 0 }}
            value={activeSession?.id ?? ''}
            onChange={(e) => {
              const sid = e.target.value;
              if (!sid) return;
              void transport.aiChatSelectSession(projectPath, sid).then(setStore).catch(() => {});
            }}
            aria-label="切换历史会话"
          >
            {(store?.sessions ?? []).map((s) => (
              <option key={s.id} value={s.id}>
                {s.title} ({s.messages.length})
              </option>
            ))}
          </select>
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            disabled={sending}
            onClick={() => void transport.aiChatNewSession(projectPath).then(setStore)}
            title="新建独立会话"
          >
            新建
          </button>
          <button
            type="button"
            className="pm-btn pm-btn-subtle"
            disabled={sending}
            onClick={() => void transport.aiChatClearSession(projectPath).then(setStore)}
            title="清空当前会话消息"
          >
            清空
          </button>
        </div>

        {profiles.length > 0 && (
          <select
            className="pm-ai-select"
            value={selectedProfileId}
            onChange={(e) => setSelectedProfileId(e.target.value)}
            aria-label="选择 AI 模型通道"
          >
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} ({p.kindLabel})
              </option>
            ))}
          </select>
        )}
      </div>

      <div className="pm-chat-messages" ref={listRef}>
        {!activeSession || activeSession.messages.length === 0 ? (
          <div className="pm-ai-muted" style={{ padding: 10, lineHeight: 1.6 }}>
            会话按当前项目路径哈希独立隔离存储，切换项目绝不串联。
            <br />
            在开发步骤、Git Diff 或文件预览中点击 <strong>+ AI</strong>{' '}
            可一键带入上下文胶囊，AI 回复中的真实代码行号、提交哈希与步骤编号将自动转为一键反向跳转胶囊。
          </div>
        ) : (
          activeSession.messages.map((msg) => (
            <div
              key={msg.id}
              className={`pm-chat-msg ${msg.role === 'user' ? 'is-user' : 'is-assistant'}`}
            >
              <div className="pm-chat-msg-head">
                <strong>{msg.role === 'user' ? '我' : 'AI 助手'}</strong>
                <span>{msg.timestamp}</span>
              </div>
              {msg.contextLabels.length > 0 && (
                <div className="pm-chat-chips-tray">
                  {msg.contextLabels.map((lbl, idx) => (
                    <span key={`${msg.id}-ctx-${idx}`} className="pm-ai-badge">
                      {lbl}
                    </span>
                  ))}
                </div>
              )}
              <div className="pm-chat-msg-text">{msg.text}</div>
              {msg.replyLinks.length > 0 && (
                <div className="pm-chat-links">
                  {msg.replyLinks.map((lnk, idx) => (
                    <button
                      key={`${msg.id}-lnk-${idx}`}
                      type="button"
                      className="pm-chat-link-chip pm-mono"
                      onClick={() => onNavigateTarget(lnk.target)}
                      title={`已校验本地真实存在，点击反向跳转：${lnk.label}`}
                    >
                      <span>{lnk.tag}</span>
                      <span>{lnk.label}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))
        )}

        {sending && (
          <div className="pm-chat-msg is-assistant">
            <div className="pm-chat-msg-head">
              <strong>AI 助手 · {streamStage || '流式生成中...'}</strong>
              {activeRunId && (
                <button
                  type="button"
                  className="pm-chat-chip-x"
                  onClick={() => void transport.aiCancelRun(activeRunId)}
                >
                  中止
                </button>
              )}
            </div>
            <div className="pm-chat-msg-text">
              {streamText || '正在思考并组织回答...'}
            </div>
            {streamLinks.length > 0 && (
              <div className="pm-chat-links">
                {streamLinks.map((lnk, idx) => (
                  <button
                    key={`stream-lnk-${idx}`}
                    type="button"
                    className="pm-chat-link-chip pm-mono"
                    onClick={() => onNavigateTarget(lnk.target)}
                  >
                    <span>{lnk.tag}</span>
                    <span>{lnk.label}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      <div className="pm-chat-composer">
        {pendingChips.length > 0 && (
          <>
            <div className="pm-chat-chips-tray">
              {pendingChips.map((chip) => (
                <span key={chip.id} className="pm-chat-chip" title={chip.detail}>
                  <span className="pm-mono">
                    [{CHIP_TAG_MAP[chip.kind]}] {chip.label}
                  </span>
                  <button
                    type="button"
                    className="pm-chat-chip-x"
                    onClick={() => onRemoveChip(chip.id)}
                    aria-label={`移除上下文 ${chip.label}`}
                  >
                    ×
                  </button>
                </span>
              ))}
              <button type="button" className="pm-chat-chip-x" onClick={onClearChips}>
                清空胶囊
              </button>
            </div>
            <div className="pm-ai-muted">
              已附带 {pendingChips.length} 条上下文（约 {totalChipChars.toLocaleString()} /{' '}
              {MAX_CHIP_BUDGET.toLocaleString()} 字符
              {totalChipChars > MAX_CHIP_BUDGET ? '，发送时将温和截断' : ''}）
            </div>
          </>
        )}

        <textarea
          className="pm-ai-textarea"
          rows={3}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void handleSend();
            }
          }}
          placeholder="输入问题（Enter 发送，Shift+Enter 换行）..."
        />

        <div className="pm-chat-head-row">
          <span className="pm-ai-muted">仅存于独立数据目录 chats/</span>
          <div className="pm-ai-actions-row">
            {sending && activeRunId ? (
              <button
                type="button"
                className="pm-btn pm-btn-subtle"
                onClick={() => void transport.aiCancelRun(activeRunId)}
              >
                中止回复
              </button>
            ) : (
              <button
                type="button"
                className="pm-btn"
                disabled={!input.trim() || sending}
                onClick={() => void handleSend()}
              >
                发送
              </button>
            )}
          </div>
        </div>
      </div>
    </aside>
  );
};
