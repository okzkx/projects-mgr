import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type { HostBridge } from '../host/types';
import type { ProjectsMgrTransport } from '../transport/types';
import type {
  AiOverviewDto,
  AiProbeResultDto,
  AiProfileDto,
  AiProviderKind,
  CliStreamFormat,
} from '../types/ai';
import type {
  SkillScope,
  SkillsScanReportDto,
  SkillUpdatePreviewDto,
} from '../types/skills';
import type { SharedCacheStatsDto } from '../types/workspace';
import {
  clearAllFrontendSnapshots,
  invalidateProjectFrontendSnapshots,
} from '../utils/topicSnapshotCache';

function formatBytesHuman(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export type SettingsModalTab = 'ai' | 'skills' | 'cache';

interface SettingsSkillsModalProps {
  open: boolean;
  initialTab: SettingsModalTab;
  activeProjectPath: string | null;
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  onClose: () => void;
  onToast: (message: string, opts?: { tone?: 'info' | 'error' }) => void;
}

interface ProfileFormState {
  id: string;
  name: string;
  kind: AiProviderKind;
  cliCommand: string;
  cliArgsText: string;
  cliStreamFormat: CliStreamFormat;
  baseUrl: string;
  model: string;
  temperature: string;
  timeoutSecs: string;
  httpProxy: string;
}

function formFromProfile(p: AiProfileDto): ProfileFormState {
  return {
    id: p.id,
    name: p.name,
    kind: p.kind,
    cliCommand: p.cliCommand,
    cliArgsText: p.cliArgsTemplate.join(' '),
    cliStreamFormat: p.cliStreamFormat,
    baseUrl: p.baseUrl,
    model: p.model,
    temperature: String(p.temperature),
    timeoutSecs: String(p.timeoutSecs),
    httpProxy: p.httpProxy ?? '',
  };
}

function emptyNewForm(): ProfileFormState {
  return {
    id: `custom-${Date.now().toString(36)}`,
    name: '新自定义模型',
    kind: 'open_ai_compat',
    cliCommand: '',
    cliArgsText: '{prompt}',
    cliStreamFormat: 'plain_text',
    baseUrl: 'https://api.openai.com/v1',
    model: 'gpt-4o-mini',
    temperature: '0.2',
    timeoutSecs: '90',
    httpProxy: '',
  };
}

export const SettingsSkillsModal: React.FC<SettingsSkillsModalProps> = ({
  open,
  initialTab,
  activeProjectPath,
  transport,
  hostBridge,
  onClose,
  onToast,
}) => {
  const showAiTab = hostBridge.aiMode === 'builtin';
  const [tab, setTab] = useState<SettingsModalTab>(
    initialTab === 'cache' ? 'cache' : showAiTab ? initialTab : 'skills',
  );

  // AI 配置状态
  const [aiOverview, setAiOverview] = useState<AiOverviewDto | null>(null);
  const [aiLoading, setAiLoading] = useState(false);
  const [selectedProfileId, setSelectedProfileId] = useState<string | null>(null);
  const [form, setForm] = useState<ProfileFormState>(emptyNewForm);
  const [secretMode, setSecretMode] = useState<'none' | 'env_var' | 'dpapi_key'>('none');
  const [secretInput, setSecretInput] = useState('');
  const [savingProfile, setSavingProfile] = useState(false);
  const [probing, setProbing] = useState(false);
  const [probeResult, setProbeResult] = useState<AiProbeResultDto | null>(null);

  // 技能中心状态
  const [skillScope, setSkillScope] = useState<SkillScope>('user_global');
  const [skillReport, setSkillReport] = useState<SkillsScanReportDto | null>(null);
  const [skillLoading, setSkillLoading] = useState(false);
  const [skillBusy, setSkillBusy] = useState(false);
  const [diffPreview, setDiffPreview] = useState<SkillUpdatePreviewDto | null>(null);
  const [newSkillOpen, setNewSkillOpen] = useState(false);
  const [newSkillName, setNewSkillName] = useState('');
  const [newSkillSummary, setNewSkillSummary] = useState('');
  const [newSkillTrigger, setNewSkillTrigger] = useState('');

  // 跨宿主共享缓存状态
  const [cacheStats, setCacheStats] = useState<SharedCacheStatsDto | null>(null);
  const [cacheLoading, setCacheLoading] = useState(false);
  const [cacheClearing, setCacheClearing] = useState(false);

  const loadCacheStats = useCallback(async () => {
    setCacheLoading(true);
    try {
      const st = await transport.getCacheStats();
      setCacheStats(st);
    } catch {
      // 忽略偶发读取失败
    } finally {
      setCacheLoading(false);
    }
  }, [transport]);

  const handleClearCache = useCallback(
    async (scope: 'current' | 'all') => {
      setCacheClearing(true);
      try {
        const target = scope === 'current' ? activeProjectPath : null;
        const next = await transport.clearCache(target);
        setCacheStats(next);
        if (target) {
          invalidateProjectFrontendSnapshots(target);
          onToast('已清空当前项目的跨平台共享缓存与前端快照');
        } else {
          clearAllFrontendSnapshots();
          onToast('已清空全部跨平台共享缓存与前端快照');
        }
      } catch (err) {
        onToast(`清空共享缓存失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      } finally {
        setCacheClearing(false);
      }
    },
    [activeProjectPath, onToast, transport],
  );

  useEffect(() => {
    if (!open) return;
    setTab(initialTab === 'cache' ? 'cache' : showAiTab ? initialTab : 'skills');
    setDiffPreview(null);
    setProbeResult(null);
    void loadCacheStats();
  }, [initialTab, loadCacheStats, open, showAiTab]);

  const loadAi = useCallback(async () => {
    if (!showAiTab) return;
    setAiLoading(true);
    try {
      const ov = await transport.aiGetOverview();
      setAiOverview(ov);
      const firstId =
        selectedProfileId && ov.profiles.some((p) => p.id === selectedProfileId)
          ? selectedProfileId
          : (ov.defaultApiProfileId ?? ov.defaultCliProfileId ?? ov.profiles[0]?.id ?? null);
      setSelectedProfileId(firstId);
      const active = ov.profiles.find((p) => p.id === firstId);
      if (active) {
        setForm(formFromProfile(active));
        setSecretMode(
          active.secretMode === 'env_var' || active.secretMode === 'dpapi_key'
            ? active.secretMode
            : 'none',
        );
        setSecretInput(active.envVarName ?? '');
      }
    } catch (err) {
      onToast(`加载 AI 配置失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setAiLoading(false);
    }
  }, [onToast, selectedProfileId, showAiTab, transport]);

  const loadSkills = useCallback(
    async (scope: SkillScope) => {
      setSkillLoading(true);
      try {
        const rep = await transport.skillsScan({
          repoPath: activeProjectPath,
          scope,
        });
        setSkillReport(rep);
      } catch (err) {
        onToast(`扫描 .agents/skills 失败：${err instanceof Error ? err.message : String(err)}`, {
          tone: 'error',
        });
      } finally {
        setSkillLoading(false);
      }
    },
    [activeProjectPath, onToast, transport],
  );

  useEffect(() => {
    if (!open) return;
    if (tab === 'ai' && showAiTab) {
      void loadAi();
    } else if (tab === 'skills') {
      void loadSkills(skillScope);
    }
  }, [loadAi, loadSkills, open, showAiTab, skillScope, tab]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        if (diffPreview) {
          setDiffPreview(null);
        } else {
          onClose();
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [diffPreview, onClose, open]);

  const selectedProfile = useMemo(
    () => aiOverview?.profiles.find((p) => p.id === selectedProfileId) ?? null,
    [aiOverview, selectedProfileId],
  );

  const handleSelectProfile = (p: AiProfileDto) => {
    setSelectedProfileId(p.id);
    setForm(formFromProfile(p));
    setSecretMode(
      p.secretMode === 'env_var' || p.secretMode === 'dpapi_key' ? p.secretMode : 'none',
    );
    setSecretInput(p.envVarName ?? '');
    setProbeResult(null);
  };

  const handleSaveProfile = async (setAsDefault = false) => {
    setSavingProfile(true);
    setProbeResult(null);
    try {
      const args = form.cliArgsText
        .split(/\s+/)
        .map((s) => s.trim())
        .filter(Boolean);
      const ov = await transport.aiSaveProfile({
        id: form.id.trim(),
        name: form.name.trim(),
        kind: form.kind,
        cliCommand: form.cliCommand.trim(),
        cliArgsTemplate: args,
        cliStreamFormat: form.cliStreamFormat,
        baseUrl: form.baseUrl.trim(),
        model: form.model.trim(),
        temperature: Number.parseFloat(form.temperature) || 0.2,
        timeoutSecs: Number.parseInt(form.timeoutSecs, 10) || 120,
        httpProxy: form.httpProxy.trim() || null,
        setAsDefault,
      });
      setAiOverview(ov);
      setSelectedProfileId(form.id.trim());
      onToast(setAsDefault ? '已保存 Profile 并设为默认' : '已保存 AI Profile');
    } catch (err) {
      onToast(`保存失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSavingProfile(false);
    }
  };

  const handleSaveSecret = async () => {
    if (!selectedProfileId) return;
    setSavingProfile(true);
    try {
      const ov = await transport.aiSetProfileSecret({
        profileId: selectedProfileId,
        mode: secretMode,
        value: secretMode === 'none' ? null : secretInput.trim(),
      });
      setAiOverview(ov);
      if (secretMode === 'dpapi_key') {
        setSecretInput('');
      }
      onToast(
        secretMode === 'dpapi_key'
          ? '已通过 Windows DPAPI 加密保存 API Key（绝不落明文）'
          : secretMode === 'env_var'
            ? '已绑定环境变量凭据'
            : '已清除该 Profile 的凭据',
      );
    } catch (err) {
      onToast(`保存凭据失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setSavingProfile(false);
    }
  };

  const handleDeleteProfile = async () => {
    if (!selectedProfileId) return;
    setSavingProfile(true);
    try {
      const ov = await transport.aiDeleteProfile(selectedProfileId);
      setAiOverview(ov);
      const next = ov.profiles[0] ?? null;
      if (next) {
        handleSelectProfile(next);
      } else {
        setSelectedProfileId(null);
        setForm(emptyNewForm());
      }
      onToast('已删除该 Profile 及关联加密凭据');
    } catch (err) {
      onToast(`删除失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSavingProfile(false);
    }
  };

  const handleProbe = async () => {
    if (!selectedProfileId) return;
    setProbing(true);
    setProbeResult(null);
    try {
      const res = await transport.aiProbeProfile(selectedProfileId);
      setProbeResult(res);
    } catch (err) {
      setProbeResult({
        ok: false,
        latencyMs: 0,
        summary: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setProbing(false);
    }
  };

  const handleInstallAllMissing = async () => {
    setSkillBusy(true);
    try {
      const res = await transport.skillsInstallAllMissing({
        repoPath: activeProjectPath,
        scope: skillScope,
      });
      setSkillReport(res.report);
      onToast(
        res.installedNames.length > 0
          ? `已一键补齐 ${res.installedNames.length} 个核心技能：${res.installedNames.join('、')}`
          : '当前作用域已无缺失的核心技能',
      );
    } catch (err) {
      onToast(`补齐失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSkillBusy(false);
    }
  };

  const handleInstallOne = async (skillName: string) => {
    setSkillBusy(true);
    try {
      const rep = await transport.skillsInstallOne({
        repoPath: activeProjectPath,
        scope: skillScope,
        skillName,
      });
      setSkillReport(rep);
      onToast(`已安装核心技能 ${skillName}`);
    } catch (err) {
      onToast(`安装失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSkillBusy(false);
    }
  };

  const handlePreviewUpdate = async (skillName: string) => {
    setSkillBusy(true);
    try {
      const preview = await transport.skillsPreviewUpdate({
        repoPath: activeProjectPath,
        scope: skillScope,
        skillName,
      });
      setDiffPreview(preview);
    } catch (err) {
      onToast(`生成更新 Diff 预览失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setSkillBusy(false);
    }
  };

  const handleConfirmApplyUpdate = async () => {
    if (!diffPreview) return;
    setSkillBusy(true);
    try {
      const res = await transport.skillsApplyUpdate({
        repoPath: activeProjectPath,
        scope: skillScope,
        skillName: diffPreview.skillName,
      });
      setSkillReport(res.report);
      setDiffPreview(null);
      onToast(`已更新 ${res.skillName}（旧版已自动备份：${res.backupLabel}）`);
    } catch (err) {
      onToast(`更新失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSkillBusy(false);
    }
  };

  const handleRollbackSkill = async (skillName: string) => {
    setSkillBusy(true);
    try {
      const res = await transport.skillsRollback({
        repoPath: activeProjectPath,
        scope: skillScope,
        skillName,
      });
      setSkillReport(res.report);
      onToast(`已从备份 ${res.backupLabel} 逐字节还原 ${res.skillName}`);
    } catch (err) {
      onToast(`回滚失败：${err instanceof Error ? err.message : String(err)}`, { tone: 'error' });
    } finally {
      setSkillBusy(false);
    }
  };

  const handleCreateCustomSkill = async (e: React.FormEvent) => {
    e.preventDefault();
    setSkillBusy(true);
    try {
      const rep = await transport.skillsCreateCustom({
        repoPath: activeProjectPath,
        scope: skillScope,
        name: newSkillName.trim(),
        summaryCn: newSkillSummary.trim(),
        triggerHint: newSkillTrigger.trim(),
      });
      setSkillReport(rep);
      setNewSkillName('');
      setNewSkillSummary('');
      setNewSkillTrigger('');
      setNewSkillOpen(false);
      onToast('已创建自定义 Skill 骨架');
    } catch (err) {
      onToast(`新建技能失败：${err instanceof Error ? err.message : String(err)}`, {
        tone: 'error',
      });
    } finally {
      setSkillBusy(false);
    }
  };

  if (!open) return null;

  return (
    <div className="pm-modal-backdrop" onClick={onClose}>
      <div
        className="pm-ai-modal-card"
        role="dialog"
        aria-modal="true"
        aria-label="AI 协同设置与技能中心"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="pm-ai-modal-head">
          <div className="pm-ai-tabs" role="tablist">
            {showAiTab && (
              <button
                type="button"
                role="tab"
                aria-selected={tab === 'ai'}
                className={`pm-ai-tab ${tab === 'ai' ? 'is-active' : ''}`}
                onClick={() => setTab('ai')}
              >
                模型与 API（本地 CLI / DPAPI）
              </button>
            )}
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'skills'}
              className={`pm-ai-tab ${tab === 'skills' ? 'is-active' : ''}`}
              onClick={() => setTab('skills')}
            >
              .agents 技能中心
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'cache'}
              className={`pm-ai-tab ${tab === 'cache' ? 'is-active' : ''}`}
              onClick={() => {
                setTab('cache');
                void loadCacheStats();
              }}
            >
              共享缓存
            </button>
          </div>
          <button type="button" className="pm-btn pm-btn-subtle" onClick={onClose}>
            关闭 Esc
          </button>
        </div>

        <div className="pm-ai-modal-body">
          {tab === 'ai' && showAiTab && (
            <>
              <section className="pm-ai-section">
                <div className="pm-ai-section-head">
                  <h4 className="pm-ai-section-title">本机大模型 CLI 自动探测</h4>
                  <button
                    type="button"
                    className="pm-btn pm-btn-subtle"
                    disabled={aiLoading}
                    onClick={() => void loadAi()}
                  >
                    重新探测
                  </button>
                </div>
                <div className="pm-ai-cli-strip">
                  {(aiOverview?.detectedClis ?? []).map((cli) => (
                    <span
                      key={cli.binaryName}
                      className={`pm-ai-cli-pill ${cli.available ? 'is-ok' : 'is-miss'}`}
                      title={cli.resolvedPath ?? '未在 PATH 中找到'}
                    >
                      <span>{cli.available ? '●' : '○'}</span>
                      <span>{cli.displayName}</span>
                    </span>
                  ))}
                </div>
              </section>

              <section className="pm-ai-section">
                <div className="pm-ai-section-head">
                  <h4 className="pm-ai-section-title">供应方 Profile 与零明文凭据配置</h4>
                  <button
                    type="button"
                    className="pm-btn pm-btn-subtle"
                    onClick={() => {
                      const fresh = emptyNewForm();
                      setSelectedProfileId(fresh.id);
                      setForm(fresh);
                      setSecretMode('none');
                      setSecretInput('');
                      setProbeResult(null);
                    }}
                  >
                    + 新建 Profile
                  </button>
                </div>

                <div className="pm-ai-profile-grid">
                  <div className="pm-ai-profile-list">
                    {(aiOverview?.profiles ?? []).map((p) => {
                      const isDefCli = aiOverview?.defaultCliProfileId === p.id;
                      const isDefApi = aiOverview?.defaultApiProfileId === p.id;
                      return (
                        <button
                          key={p.id}
                          type="button"
                          className={`pm-ai-profile-item ${selectedProfileId === p.id ? 'is-selected' : ''}`}
                          onClick={() => handleSelectProfile(p)}
                        >
                          <div style={{ display: 'flex', justifyContent: 'space-between', gap: 6 }}>
                            <strong style={{ fontSize: 12.5 }}>{p.name}</strong>
                            {(isDefCli || isDefApi) && (
                              <span className="pm-ai-badge is-ready">默认</span>
                            )}
                          </div>
                          <span className="pm-ai-muted">
                            {p.kindLabel} · {p.kind === 'local_cli' ? p.cliCommand : p.model || '未填模型'}
                          </span>
                        </button>
                      );
                    })}
                  </div>

                  <div className="pm-ai-profile-editor">
                    <div className="pm-ai-form-row">
                      <label className="pm-ai-field">
                        <span>名称</span>
                        <input
                          className="pm-ai-input"
                          value={form.name}
                          onChange={(e) => setForm((f) => ({ ...f, name: e.target.value }))}
                        />
                      </label>
                      <label className="pm-ai-field">
                        <span>通道类型</span>
                        <select
                          className="pm-ai-select"
                          value={form.kind}
                          onChange={(e) =>
                            setForm((f) => ({ ...f, kind: e.target.value as AiProviderKind }))
                          }
                        >
                          <option value="local_cli">本地 CLI</option>
                          <option value="open_ai_compat">OpenAI 兼容 API</option>
                          <option value="anthropic">Anthropic API</option>
                        </select>
                      </label>
                    </div>

                    {form.kind === 'local_cli' ? (
                      <div className="pm-ai-form-row">
                        <label className="pm-ai-field">
                          <span>CLI 可执行命令 / 路径</span>
                          <input
                            className="pm-ai-input pm-mono"
                            value={form.cliCommand}
                            onChange={(e) =>
                              setForm((f) => ({ ...f, cliCommand: e.target.value }))
                            }
                            placeholder="例如 claude / codex / gemini / agy"
                          />
                        </label>
                        <label className="pm-ai-field">
                          <span>参数模板（含 {'{prompt}'} 占位符）</span>
                          <input
                            className="pm-ai-input pm-mono"
                            value={form.cliArgsText}
                            onChange={(e) =>
                              setForm((f) => ({ ...f, cliArgsText: e.target.value }))
                            }
                            placeholder="-p {prompt}"
                          />
                        </label>
                      </div>
                    ) : (
                      <div className="pm-ai-form-row">
                        <label className="pm-ai-field">
                          <span>Base URL</span>
                          <input
                            className="pm-ai-input pm-mono"
                            value={form.baseUrl}
                            onChange={(e) => setForm((f) => ({ ...f, baseUrl: e.target.value }))}
                            placeholder="https://api.openai.com/v1"
                          />
                        </label>
                        <label className="pm-ai-field">
                          <span>模型名称</span>
                          <input
                            className="pm-ai-input pm-mono"
                            value={form.model}
                            onChange={(e) => setForm((f) => ({ ...f, model: e.target.value }))}
                            placeholder="gpt-4o-mini / claude-sonnet-4-20250514"
                          />
                        </label>
                      </div>
                    )}

                    <div className="pm-ai-form-row">
                      <label className="pm-ai-field">
                        <span>超时（秒）</span>
                        <input
                          className="pm-ai-input pm-mono"
                          value={form.timeoutSecs}
                          onChange={(e) =>
                            setForm((f) => ({ ...f, timeoutSecs: e.target.value }))
                          }
                        />
                      </label>
                      <label className="pm-ai-field">
                        <span>HTTP 代理（可选）</span>
                        <input
                          className="pm-ai-input pm-mono"
                          value={form.httpProxy}
                          onChange={(e) => setForm((f) => ({ ...f, httpProxy: e.target.value }))}
                          placeholder="http://127.0.0.1:7890"
                        />
                      </label>
                    </div>

                    <div className="pm-ai-actions-row">
                      <button
                        type="button"
                        className="pm-btn"
                        disabled={savingProfile}
                        onClick={() => void handleSaveProfile(false)}
                      >
                        保存配置
                      </button>
                      <button
                        type="button"
                        className="pm-btn pm-btn-subtle"
                        disabled={savingProfile}
                        onClick={() => void handleSaveProfile(true)}
                      >
                        保存并设为默认
                      </button>
                      {selectedProfile && (
                        <>
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={probing}
                            onClick={() => void handleProbe()}
                          >
                            {probing ? '探活中...' : '一键连通性测试'}
                          </button>
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={savingProfile}
                            onClick={() => void handleDeleteProfile()}
                          >
                            删除
                          </button>
                        </>
                      )}
                    </div>

                    {probeResult && (
                      <div
                        className={`pm-ai-badge ${probeResult.ok ? 'is-ready' : 'is-missing'}`}
                        style={{ alignSelf: 'flex-start' }}
                      >
                        {probeResult.ok ? '✓' : '✕'} {probeResult.summary}
                      </div>
                    )}

                    {form.kind !== 'local_cli' && selectedProfile && (
                      <div className="pm-ai-section" style={{ marginTop: 4 }}>
                        <div className="pm-ai-section-head">
                          <span style={{ fontSize: 12, fontWeight: 600 }}>
                            API Key 安全凭据（仅存 Windows DPAPI 或引用环境变量）
                          </span>
                          <span
                            className={`pm-ai-badge ${selectedProfile.secretConfigured ? 'is-ready' : 'is-missing'}`}
                          >
                            {selectedProfile.secretConfigured
                              ? `已就绪 · ${selectedProfile.secretLabel}`
                              : selectedProfile.secretLabel}
                          </span>
                        </div>
                        <div className="pm-ai-form-row">
                          <select
                            className="pm-ai-select"
                            value={secretMode}
                            onChange={(e) => {
                              const next = e.target.value as 'none' | 'env_var' | 'dpapi_key';
                              setSecretMode(next);
                              setSecretInput(
                                next === 'env_var' ? (selectedProfile.envVarName ?? 'OPENAI_API_KEY') : '',
                              );
                            }}
                          >
                            <option value="env_var">引用系统环境变量（推荐）</option>
                            <option value="dpapi_key">Windows DPAPI 本机用户级加密保存</option>
                            <option value="none">不配置 / 清除凭据</option>
                          </select>
                          {secretMode !== 'none' && (
                            <input
                              type={secretMode === 'dpapi_key' ? 'password' : 'text'}
                              className="pm-ai-input pm-mono"
                              value={secretInput}
                              onChange={(e) => setSecretInput(e.target.value)}
                              placeholder={
                                secretMode === 'env_var'
                                  ? '环境变量名，如 OPENAI_API_KEY'
                                  : '输入新 API Key（保存后不回显明文）'
                              }
                            />
                          )}
                        </div>
                        <div className="pm-ai-actions-row">
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={savingProfile}
                            onClick={() => void handleSaveSecret()}
                          >
                            更新安全凭据
                          </button>
                          <span className="pm-ai-muted">
                            凭据密文仅保存在独立数据目录 secrets.dat，绝不写入项目仓库或日志。
                          </span>
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              </section>

              {(aiOverview?.recentLogs.length ?? 0) > 0 && (
                <section className="pm-ai-section">
                  <h4 className="pm-ai-section-title">最近脱敏运行记录</h4>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    {aiOverview!.recentLogs.slice(0, 5).map((log, idx) => (
                      <div key={`${log.timestamp}-${idx}`} className="pm-ai-muted pm-mono">
                        [{log.status}] {log.profileName} ({log.elapsedMs}ms) · {log.outputPreview}
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}

          {tab === 'skills' && (
            <>
              <section className="pm-ai-section">
                <div className="pm-ai-section-head">
                  <div className="pm-ai-actions-row">
                    <button
                      type="button"
                      className={`pm-ai-tab ${skillScope === 'user_global' ? 'is-active' : ''}`}
                      onClick={() => {
                        setSkillScope('user_global');
                        setDiffPreview(null);
                      }}
                    >
                      用户全局 ~/.agents/skills
                    </button>
                    <button
                      type="button"
                      className={`pm-ai-tab ${skillScope === 'project_local' ? 'is-active' : ''}`}
                      disabled={!activeProjectPath}
                      onClick={() => {
                        setSkillScope('project_local');
                        setDiffPreview(null);
                      }}
                    >
                      当前项目 .agents/skills
                    </button>
                  </div>

                  <div className="pm-ai-actions-row">
                    <button
                      type="button"
                      className="pm-btn"
                      disabled={skillBusy || skillLoading || (skillReport?.summary.missingCount ?? 0) === 0}
                      onClick={() => void handleInstallAllMissing()}
                    >
                      一键补齐全部缺失 ({skillReport?.summary.missingCount ?? 0})
                    </button>
                    <button
                      type="button"
                      className="pm-btn pm-btn-subtle"
                      onClick={() => setNewSkillOpen((v) => !v)}
                    >
                      + 新建自定义 Skill
                    </button>
                    <button
                      type="button"
                      className="pm-btn pm-btn-subtle"
                      disabled={skillLoading}
                      onClick={() => void loadSkills(skillScope)}
                    >
                      重新扫描
                    </button>
                  </div>
                </div>

                {skillReport && (
                  <div className="pm-ai-muted pm-mono">
                    扫描目录：{skillReport.rootDir} · 已就绪 {skillReport.summary.readyCount} · 缺失{' '}
                    {skillReport.summary.missingCount} · 可更新 {skillReport.summary.updatableCount}{' '}
                    · 本地已自定义 {skillReport.summary.customizedCount} · 其他自定义{' '}
                    {skillReport.summary.customCount}
                  </div>
                )}

                {newSkillOpen && (
                  <form className="pm-ai-section" onSubmit={(e) => void handleCreateCustomSkill(e)}>
                    <div className="pm-ai-form-row">
                      <label className="pm-ai-field">
                        <span>英文短横线名称（如 code-check）</span>
                        <input
                          className="pm-ai-input pm-mono"
                          value={newSkillName}
                          onChange={(e) => setNewSkillName(e.target.value)}
                          required
                        />
                      </label>
                      <label className="pm-ai-field">
                        <span>触发场景提示（可选）</span>
                        <input
                          className="pm-ai-input"
                          value={newSkillTrigger}
                          onChange={(e) => setNewSkillTrigger(e.target.value)}
                          placeholder="例如：提交前执行团队规范检查"
                        />
                      </label>
                    </div>
                    <label className="pm-ai-field">
                      <span>一句话中文用途说明</span>
                      <input
                        className="pm-ai-input"
                        value={newSkillSummary}
                        onChange={(e) => setNewSkillSummary(e.target.value)}
                        required
                      />
                    </label>
                    <div className="pm-ai-actions-row">
                      <button type="submit" className="pm-btn" disabled={skillBusy}>
                        创建 SKILL.md 骨架
                      </button>
                      <button
                        type="button"
                        className="pm-btn pm-btn-subtle"
                        onClick={() => setNewSkillOpen(false)}
                      >
                        取消
                      </button>
                    </div>
                  </form>
                )}
              </section>

              {diffPreview && (
                <section className="pm-skill-diff-box">
                  <div className="pm-skill-diff-head">
                    <div>
                      <strong>
                        更新前逐行 Diff 预览：{diffPreview.skillName} (内置 v
                        {diffPreview.bundledVersion})
                      </strong>
                      <div className="pm-ai-muted">
                        +{diffPreview.totalAdditions} / -{diffPreview.totalDeletions} 行
                        {diffPreview.localIsCustomized
                          ? ' · 检测到本地已自定义，确认更新前将自动完整备份旧版，可随时一键回滚'
                          : ' · 确认后自动备份并升级'}
                      </div>
                    </div>
                    <div className="pm-ai-actions-row">
                      <button
                        type="button"
                        className="pm-btn"
                        disabled={skillBusy}
                        onClick={() => void handleConfirmApplyUpdate()}
                      >
                        先自动备份并确认更新
                      </button>
                      <button
                        type="button"
                        className="pm-btn pm-btn-subtle"
                        onClick={() => setDiffPreview(null)}
                      >
                        取消
                      </button>
                    </div>
                  </div>
                  <div className="pm-skill-diff-lines">
                    {diffPreview.files.length === 0 ? (
                      <div style={{ padding: 12 }} className="pm-ai-muted">
                        本地内容与内置新版完全一致，无需更新。
                      </div>
                    ) : (
                      diffPreview.files.map((file) => (
                        <div key={file.relPath}>
                          <div className="pm-skill-diff-line is-hunk">
                            <strong>
                              {file.relPath} ({file.changeLabel} +{file.additions}/-{file.deletions})
                            </strong>
                          </div>
                          {file.hunks.map((hunk, hi) => (
                            <React.Fragment key={`${file.relPath}-h-${hi}`}>
                              <div className="pm-skill-diff-line is-hunk">{hunk.header}</div>
                              {hunk.lines.map((line, li) => (
                                <div
                                  key={`${file.relPath}-${hi}-${li}`}
                                  className={`pm-skill-diff-line ${
                                    line.kind === 'added'
                                      ? 'is-added'
                                      : line.kind === 'removed'
                                        ? 'is-removed'
                                        : ''
                                  }`}
                                >
                                  <span className="pm-skill-diff-ln">{line.oldLine ?? ''}</span>
                                  <span className="pm-skill-diff-ln">{line.newLine ?? ''}</span>
                                  <span>
                                    {line.kind === 'added'
                                      ? '+'
                                      : line.kind === 'removed'
                                        ? '-'
                                        : ' '}
                                  </span>
                                  <span>{line.content}</span>
                                </div>
                              ))}
                            </React.Fragment>
                          ))}
                        </div>
                      ))
                    )}
                  </div>
                </section>
              )}

              <section className="pm-ai-section">
                <h4 className="pm-ai-section-title">核心工作流技能清单（四态体检）</h4>
                {skillLoading && !skillReport ? (
                  <div className="pm-ai-muted">正在只读扫描技能目录...</div>
                ) : (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                    {(skillReport?.coreSkills ?? []).map((sk) => {
                      const badgeCls =
                        sk.status === 'ready'
                          ? 'is-ready'
                          : sk.status === 'missing'
                            ? 'is-missing'
                            : sk.status === 'updatable'
                              ? 'is-updatable'
                              : 'is-customized';
                      return (
                        <div key={sk.name} className="pm-skill-card">
                          <div className="pm-skill-meta">
                            <div className="pm-skill-title-row">
                              <strong className="pm-mono">{sk.name}</strong>
                              <span className={`pm-ai-badge ${badgeCls}`}>{sk.statusLabel}</span>
                              <span className="pm-ai-muted pm-mono">
                                内置 v{sk.bundledVersion} · {sk.triggerHint}
                              </span>
                            </div>
                            <div className="pm-ai-muted">{sk.summaryCn}</div>
                            {sk.parseWarning && (
                              <div className="pm-ai-muted" style={{ color: 'var(--pm-warning)' }}>
                                容错提示：{sk.parseWarning}
                              </div>
                            )}
                          </div>

                          <div className="pm-ai-actions-row">
                            {sk.status === 'missing' ? (
                              <button
                                type="button"
                                className="pm-btn"
                                disabled={skillBusy}
                                onClick={() => void handleInstallOne(sk.name)}
                              >
                                一键安装
                              </button>
                            ) : sk.status === 'updatable' || sk.status === 'locally_customized' ? (
                              <button
                                type="button"
                                className="pm-btn pm-btn-subtle"
                                disabled={skillBusy}
                                onClick={() => void handlePreviewUpdate(sk.name)}
                              >
                                查看 Diff 更新
                              </button>
                            ) : null}

                            {sk.latestBackupLabel && (
                              <button
                                type="button"
                                className="pm-btn pm-btn-subtle"
                                disabled={skillBusy}
                                onClick={() => void handleRollbackSkill(sk.name)}
                                title={`最近备份时间：${sk.latestBackupLabel}`}
                              >
                                回滚备份
                              </button>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>

              {(skillReport?.customSkills.length ?? 0) > 0 && (
                <section className="pm-ai-section">
                  <h4 className="pm-ai-section-title">
                    其他自定义技能（{skillReport!.customSkills.length}）
                  </h4>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                    {skillReport!.customSkills.map((cs) => (
                      <div key={cs.name} className="pm-skill-card">
                        <div className="pm-skill-meta">
                          <strong className="pm-mono">{cs.name}</strong>
                          <span className="pm-ai-muted">{cs.description}</span>
                          {cs.parseWarning && (
                            <span className="pm-ai-muted" style={{ color: 'var(--pm-warning)' }}>
                              {cs.parseWarning}
                            </span>
                          )}
                        </div>
                        <span className="pm-ai-muted pm-mono">{cs.files.length} 个文件</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}

          {/* 跨平台共享缓存状态与清理（桌面端与 AGY 插件共见） */}
          {tab === 'cache' && (
          <section className="pm-ai-section">
            <div className="pm-ai-section-head">
              <h4 className="pm-ai-section-title">跨平台共享缓存（客户端 / AGY 插件 / CLI 共用）</h4>
              <div className="pm-ai-actions-row">
                <button
                  type="button"
                  className="pm-btn pm-btn-subtle"
                  disabled={cacheLoading || cacheClearing}
                  onClick={() => void loadCacheStats()}
                >
                  {cacheLoading ? '统计中...' : '刷新统计'}
                </button>
                {activeProjectPath && (
                  <button
                    type="button"
                    className="pm-btn pm-btn-subtle"
                    disabled={cacheClearing}
                    onClick={() => void handleClearCache('current')}
                    title={`仅清理当前项目（${activeProjectPath}）的共享缓存分片`}
                  >
                    清空当前项目缓存
                  </button>
                )}
                <button
                  type="button"
                  className="pm-btn pm-btn-subtle"
                  disabled={cacheClearing}
                  onClick={() => void handleClearCache('all')}
                  title="清空本机所有项目的跨平台共享缓存，下次打开自动重建"
                >
                  {cacheClearing ? '清理中...' : '清空全部缓存'}
                </button>
              </div>
            </div>
            <div className="pm-ai-muted" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div>
                缓存位置：
                <span className="pm-mono" style={{ userSelect: 'text' }}>
                  {cacheStats?.cacheDir ?? '读取中...'}
                </span>
              </div>
              <div>
                已缓存项目：<strong className="pm-mono">{cacheStats?.repoCount ?? 0}</strong> 个
                {' · '}分片条目：<strong className="pm-mono">{cacheStats?.entryCount ?? 0}</strong> 份
                {' · '}总占用体积：
                <strong className="pm-mono">
                  {formatBytesHuman(cacheStats?.totalBytes ?? 0)}
                </strong>
                {' · '}冷启动摘要快照：
                <span>{cacheStats?.hasSummariesCache ? '已就绪' : '尚未生成'}</span>
              </div>
              <div>
                Tauri 桌面客户端、Antigravity（AGY）插件与 CLI 均直接共用此本机公共缓存，仅保存可随时重新推导的开发步骤、Git 追踪与目录角标只读快照，绝不写入项目目录或缓存任何密钥。
              </div>
            </div>
          </section>
          )}
        </div>
      </div>
    </div>
  );
};
