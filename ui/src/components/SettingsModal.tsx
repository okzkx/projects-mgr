import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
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
import {
  DEFAULT_UI_ZOOM,
  MAX_UI_ZOOM,
  MIN_UI_ZOOM,
  UI_ZOOM_PRESETS,
  UI_ZOOM_STEP,
  clampUiZoom,
  type SharedCacheStatsDto,
  type SidebarSort,
  type ThemeId,
} from '../types/workspace';
import {
  clearAllFrontendSnapshots,
  invalidateProjectFrontendSnapshots,
} from '../utils/topicSnapshotCache';
import { usePresence, useTransientFlag } from '../utils/usePresence';
import {
  IconCheck,
  IconCpu,
  IconDatabase,
  IconPalette,
  IconSettings,
  IconSliders,
  IconSpark,
} from './Icons';

function formatBytesHuman(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export type SettingsModalTab = 'appearance' | 'platform' | 'ai' | 'skills' | 'cache';

export interface SettingsModalProps {
  open: boolean;
  initialTab: SettingsModalTab;
  activeProjectPath: string | null;
  transport: ProjectsMgrTransport;
  hostBridge: HostBridge;
  themeId: ThemeId;
  onChangeTheme: (theme: ThemeId) => void;
  uiZoom: number;
  onChangeZoom: (zoom: number) => void;
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  sidebarWidth: number;
  onChangeSidebarWidth: (width: number) => void;
  sidebarSort: SidebarSort;
  onChangeSidebarSort: (sort: SidebarSort) => void;
  splitOpen: boolean;
  onToggleSplit: () => void;
  chatDrawerOpen: boolean;
  onToggleChatDrawer: () => void;
  onOpenShortcuts: () => void;
  appVersion: string;
  dataDir: string;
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

interface ThemeCardSpec {
  id: ThemeId;
  title: string;
  badge?: string;
  desc: string;
  preview: {
    canvas: string;
    topbar: string;
    rail: string;
    card: string;
    border: string;
    accent: string;
    text: string;
  };
}

const THEME_CARD_SPECS: ThemeCardSpec[] = [
  {
    id: 'light',
    title: '暖纸浅色',
    badge: '默认推荐',
    desc: '暖米画布配象牙白浮卡',
    preview: {
      canvas: '#f8f4d8',
      topbar: '#f2eccd',
      rail: '#f4efd2',
      card: '#fcfcf3',
      border: '#ddd6b8',
      accent: '#1b568e',
      text: '#2c2a24',
    },
  },
  {
    id: 'dark',
    title: '深色模式',
    desc: '低眩光炭黑工作台',
    preview: {
      canvas: '#121418',
      topbar: '#16191f',
      rail: '#16191f',
      card: '#1d2129',
      border: '#282d38',
      accent: '#6ea0ff',
      text: '#ebedf2',
    },
  },
  {
    id: 'clean_white',
    title: '浅白模式',
    desc: '清爽浅白配纯白浮卡',
    preview: {
      canvas: '#f8f9fb',
      topbar: '#f0f3f7',
      rail: '#f2f4f8',
      card: '#ffffff',
      border: '#dce1e9',
      accent: '#1f5fa6',
      text: '#1a1d22',
    },
  },
];

const SIDEBAR_SORT_OPTIONS: { id: SidebarSort; label: string }[] = [
  { id: 'default', label: '默认顺序（置顶优先 + 加入顺序）' },
  { id: 'latest_git_commit', label: '最新 Git 提交（活跃仓库靠前）' },
  { id: 'status_priority', label: '状态优先（冲突 / 未提交 / 进行中靠前）' },
  { id: 'recent_opened', label: '最近打开' },
  { id: 'name_asc', label: '项目名称 A-Z' },
];

const DEFAULT_SIDEBAR_WIDTH = 268;
const MIN_SIDEBAR_WIDTH = 220;
const MAX_SIDEBAR_WIDTH = 420;

function hostKindLabel(kind: HostBridge['hostKind']): string {
  switch (kind) {
    case 'tauri':
      return 'Tauri 独立桌面工作台';
    case 'agy':
      return 'Antigravity (AGY) MCP App 插件';
    case 'dsh':
      return 'DSH 宿主插件';
    case 'codex':
      return 'Codex 宿主插件';
    default:
      return '浏览器预览宿主';
  }
}

function aiModeLabel(mode: HostBridge['aiMode']): string {
  switch (mode) {
    case 'builtin':
      return '内置调度（本地 CLI + Windows DPAPI / HTTP API）';
    case 'host_session':
      return '宿主会话协同（跟随当前对话与上下文胶囊）';
    default:
      return '只读视图（由本地纯 Rust 执行器提供独立动作）';
  }
}

function resolveAvailableTab(requested: SettingsModalTab, showAiTab: boolean): SettingsModalTab {
  if (requested === 'ai' && !showAiTab) {
    return 'platform';
  }
  return requested;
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

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialTab,
  activeProjectPath,
  transport,
  hostBridge,
  themeId,
  onChangeTheme,
  uiZoom,
  onChangeZoom,
  sidebarCollapsed,
  onToggleSidebar,
  sidebarWidth,
  onChangeSidebarWidth,
  sidebarSort,
  onChangeSidebarSort,
  splitOpen,
  onToggleSplit,
  chatDrawerOpen,
  onToggleChatDrawer,
  onOpenShortcuts,
  appVersion,
  dataDir,
  onClose,
  onToast,
}) => {
  const showAiTab = hostBridge.aiMode === 'builtin';
  const [tab, setTab] = useState<SettingsModalTab>(() =>
    resolveAvailableTab(initialTab, showAiTab),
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

  // 原地成功微确认反馈（保存配置 / 更新凭据 / 清空缓存）
  const [profileSavedOk, triggerProfileSaved] = useTransientFlag(1400);
  const [secretSavedOk, triggerSecretSaved] = useTransientFlag(1400);
  const [cacheClearedScope, setCacheClearedScope] = useState<'current' | 'all' | null>(null);
  const cacheClearedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (cacheClearedTimerRef.current !== null) {
        window.clearTimeout(cacheClearedTimerRef.current);
      }
    };
  }, []);

  const safeZoom = clampUiZoom(uiZoom);
  const zoomPercent = Math.round(safeZoom * 100);
  const safeSidebarWidth = Math.min(
    MAX_SIDEBAR_WIDTH,
    Math.max(MIN_SIDEBAR_WIDTH, Math.round(sidebarWidth || DEFAULT_SIDEBAR_WIDTH)),
  );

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
        setCacheClearedScope(scope);
        if (cacheClearedTimerRef.current !== null) {
          window.clearTimeout(cacheClearedTimerRef.current);
        }
        cacheClearedTimerRef.current = window.setTimeout(() => {
          cacheClearedTimerRef.current = null;
          setCacheClearedScope(null);
        }, 1400);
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
    setTab(resolveAvailableTab(initialTab, showAiTab));
    setDiffPreview(null);
    setProbeResult(null);
  }, [initialTab, open, showAiTab]);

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
    } else if (tab === 'cache') {
      void loadCacheStats();
    }
  }, [loadAi, loadCacheStats, loadSkills, open, showAiTab, skillScope, tab]);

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
      triggerProfileSaved();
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
      triggerSecretSaved();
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

  const capabilityRows = useMemo(
    () => [
      { label: '无边框自定义标题栏', enabled: hostBridge.canControlWindow },
      { label: '独立外观主题切换', enabled: hostBridge.canToggleTheme },
      { label: '原生 WebView 缩放', enabled: hostBridge.canZoomUi },
      { label: '系统文件夹选择器', enabled: hostBridge.canPickDirectory },
      { label: '内置模型与 DPAPI 凭据', enabled: hostBridge.aiMode === 'builtin' },
      { label: '宿主侧栏打开源码文件', enabled: Boolean(hostBridge.openHostFile) },
    ],
    [hostBridge],
  );

  const { mounted, dataState } = usePresence(open, 155);
  if (!mounted) return null;

  return (
    <div
      className="pm-modal-backdrop"
      data-state={dataState}
      aria-hidden={dataState === 'exit' || undefined}
      onClick={onClose}
    >
      <div
        className="pm-settings-card"
        data-state={dataState}
        role="dialog"
        aria-modal="true"
        aria-label="开发平台统一设置面板"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="pm-settings-head">
          <div className="pm-settings-head-left">
            <span className="pm-settings-head-icon">
              <IconSettings size={15} />
            </span>
            <strong className="pm-settings-title">设置中心</strong>
            <span className="pm-pill pm-mono">
              {hostBridge.hostKind === 'tauri' ? '独立桌面版' : hostKindLabel(hostBridge.hostKind)}
            </span>
          </div>
          <div className="pm-settings-head-right">
            {hostBridge.shortcutProfile === 'desktop_full' && (
              <kbd className="pm-kbd" title="快捷打开设置中心">
                Ctrl+,
              </kbd>
            )}
            <button type="button" className="pm-btn pm-btn-subtle" onClick={onClose}>
              关闭 Esc
            </button>
          </div>
        </div>

        <div className="pm-settings-shell">
          <aside className="pm-settings-nav" role="tablist" aria-label="设置分类导航">
            <div className="pm-settings-nav-group">通用偏好</div>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'appearance'}
              className={`pm-settings-nav-item ${tab === 'appearance' ? 'is-active' : ''}`}
              onClick={() => setTab('appearance')}
            >
              <IconPalette size={14} className="pm-settings-nav-ico" />
              <span className="pm-settings-nav-text">
                <span className="pm-settings-nav-label">外观与显示</span>
                <span className="pm-settings-nav-sub">主题色板与原生缩放</span>
              </span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={tab === 'platform'}
              className={`pm-settings-nav-item ${tab === 'platform' ? 'is-active' : ''}`}
              onClick={() => setTab('platform')}
            >
              <IconSliders size={14} className="pm-settings-nav-ico" />
              <span className="pm-settings-nav-text">
                <span className="pm-settings-nav-label">工作台与平台</span>
                <span className="pm-settings-nav-sub">排序、布局与宿主能力</span>
              </span>
            </button>

            <div className="pm-settings-nav-group">能力与数据</div>
            {showAiTab && (
              <button
                type="button"
                role="tab"
                aria-selected={tab === 'ai'}
                className={`pm-settings-nav-item ${tab === 'ai' ? 'is-active' : ''}`}
                onClick={() => setTab('ai')}
              >
                <IconCpu size={14} className="pm-settings-nav-ico" />
                <span className="pm-settings-nav-text">
                  <span className="pm-settings-nav-label">模型与 API</span>
                  <span className="pm-settings-nav-sub">本地 CLI 与 DPAPI 密钥</span>
                </span>
              </button>
            )}

            <button
              type="button"
              role="tab"
              aria-selected={tab === 'skills'}
              className={`pm-settings-nav-item ${tab === 'skills' ? 'is-active' : ''}`}
              onClick={() => setTab('skills')}
            >
              <IconSpark size={14} className="pm-settings-nav-ico" />
              <span className="pm-settings-nav-text">
                <span className="pm-settings-nav-label">.agents 技能中心</span>
                <span className="pm-settings-nav-sub">体检、补齐与回滚</span>
              </span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={tab === 'cache'}
              className={`pm-settings-nav-item ${tab === 'cache' ? 'is-active' : ''}`}
              onClick={() => setTab('cache')}
            >
              <IconDatabase size={14} className="pm-settings-nav-ico" />
              <span className="pm-settings-nav-text">
                <span className="pm-settings-nav-label">共享缓存</span>
                <span className="pm-settings-nav-sub">跨宿主磁盘快照管理</span>
              </span>
            </button>
          </aside>

          <div className="pm-settings-content">
            <div key={tab} className="pm-panel-enter pm-settings-tab-body">
            {tab === 'appearance' && (
              <>
                <div className="pm-settings-page-head">
                  <h3 className="pm-settings-page-title">外观与显示</h3>
                  <p className="pm-settings-page-desc">
                    集中切换界面配色方案与桌面端原生 WebView 缩放，所有改动立即生效并自动持久化记忆。
                  </p>
                </div>

                <section className="pm-ai-section">
                  <div className="pm-ai-section-head">
                    <h4 className="pm-ai-section-title">外观主题</h4>
                    <span className="pm-ai-muted">
                      {hostBridge.canToggleTheme ? '桌面端独立控制' : '由插件宿主自动同步'}
                    </span>
                  </div>

                  {hostBridge.canToggleTheme ? (
                    <div className="pm-theme-cards-grid" role="radiogroup" aria-label="外观主题选择">
                      {THEME_CARD_SPECS.map((spec) => {
                        const active = themeId === spec.id;
                        return (
                          <button
                            key={spec.id}
                            type="button"
                            role="radio"
                            aria-checked={active}
                            className={`pm-theme-card ${active ? 'is-active' : ''}`}
                            onClick={() => onChangeTheme(spec.id)}
                          >
                            <div
                              className="pm-theme-thumb"
                              style={{
                                background: spec.preview.canvas,
                                borderColor: spec.preview.border,
                              }}
                            >
                              <div
                                className="pm-theme-thumb-top"
                                style={{
                                  background: spec.preview.topbar,
                                  borderBottomColor: spec.preview.border,
                                }}
                              >
                                <span
                                  className="pm-theme-thumb-dot"
                                  style={{ background: spec.preview.accent }}
                                />
                                <span
                                  className="pm-theme-thumb-bar"
                                  style={{ background: spec.preview.text, opacity: 0.25 }}
                                />
                              </div>
                              <div className="pm-theme-thumb-body">
                                <div
                                  className="pm-theme-thumb-rail"
                                  style={{
                                    background: spec.preview.rail,
                                    borderRightColor: spec.preview.border,
                                  }}
                                />
                                <div className="pm-theme-thumb-main">
                                  <div
                                    className="pm-theme-thumb-card"
                                    style={{
                                      background: spec.preview.card,
                                      borderColor: spec.preview.border,
                                    }}
                                  >
                                    <span
                                      className="pm-theme-thumb-line"
                                      style={{ background: spec.preview.accent, width: '48%' }}
                                    />
                                    <span
                                      className="pm-theme-thumb-line"
                                      style={{
                                        background: spec.preview.text,
                                        opacity: 0.22,
                                        width: '78%',
                                      }}
                                    />
                                  </div>
                                </div>
                              </div>
                            </div>

                            <div className="pm-theme-card-foot">
                              <div className="pm-theme-card-title-row">
                                <strong className="pm-theme-card-title">{spec.title}</strong>
                                {active ? (
                                  <span className="pm-ai-badge is-ready">
                                    <IconCheck size={10} />
                                    使用中
                                  </span>
                                ) : spec.badge ? (
                                  <span className="pm-ai-badge">{spec.badge}</span>
                                ) : null}
                              </div>
                              <div className="pm-theme-card-desc">{spec.desc}</div>
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  ) : (
                    <div className="pm-settings-notice">
                      当前运行在 <strong>{hostKindLabel(hostBridge.hostKind)}</strong> 内，主题已自动跟随宿主配色（当前为
                      <strong>{themeId === 'dark' ? '深色' : '浅色'}</strong>
                      模式），无需手动切换。
                    </div>
                  )}
                </section>

                <section className="pm-ai-section">
                  <div className="pm-ai-section-head">
                    <h4 className="pm-ai-section-title">桌面原生界面缩放（80%–150%）</h4>
                    <span className="pm-ai-muted">
                      {hostBridge.canZoomUi ? 'WebView2 原生高清重绘' : '由插件宿主统一控制'}
                    </span>
                  </div>

                  {hostBridge.canZoomUi ? (
                    <div className="pm-zoom-panel">
                      <div className="pm-zoom-panel-top">
                        <div className="pm-zoom-readout-wrap">
                          <span
                            className={`pm-zoom-readout pm-mono ${
                              zoomPercent !== 100 ? 'is-custom' : ''
                            }`}
                          >
                            {zoomPercent}%
                          </span>
                          <span className="pm-ai-muted">
                            {zoomPercent === 100
                              ? '标准默认比例'
                              : zoomPercent > 100
                                ? '已放大阅读视野'
                                : '已紧凑显示更多内容'}
                          </span>
                        </div>
                        <div className="pm-ai-actions-row">
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={safeZoom <= MIN_UI_ZOOM}
                            onClick={() => onChangeZoom(clampUiZoom(safeZoom - UI_ZOOM_STEP))}
                            title="缩小 10% (Ctrl+-)"
                          >
                            − 缩小
                          </button>
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={safeZoom >= MAX_UI_ZOOM}
                            onClick={() => onChangeZoom(clampUiZoom(safeZoom + UI_ZOOM_STEP))}
                            title="放大 10% (Ctrl+=)"
                          >
                            + 放大
                          </button>
                          <button
                            type="button"
                            className="pm-btn pm-btn-subtle"
                            disabled={zoomPercent === 100}
                            onClick={() => onChangeZoom(DEFAULT_UI_ZOOM)}
                            title="重置为 100% (Ctrl+0)"
                          >
                            重置 100%
                          </button>
                        </div>
                      </div>

                      <div className="pm-zoom-slider-row">
                        <span className="pm-mono pm-ai-muted">80%</span>
                        <input
                          type="range"
                          className="pm-settings-range"
                          aria-label="桌面原生界面缩放滑块"
                          min={80}
                          max={150}
                          step={5}
                          value={zoomPercent}
                          onChange={(e) => onChangeZoom(Number(e.target.value) / 100)}
                        />
                        <span className="pm-mono pm-ai-muted">150%</span>
                      </div>

                      <div className="pm-zoom-presets" role="group" aria-label="快捷缩放比例预设">
                        {UI_ZOOM_PRESETS.map((preset) => {
                          const pct = Math.round(preset * 100);
                          const active = pct === zoomPercent;
                          return (
                            <button
                              key={pct}
                              type="button"
                              className={`pm-zoom-preset-btn pm-mono ${active ? 'is-active' : ''}`}
                              onClick={() => onChangeZoom(preset)}
                            >
                              {pct}%
                            </button>
                          );
                        })}
                      </div>

                      <div className="pm-ai-muted">
                        日常无需反复打开设置：随时可按 <kbd className="pm-kbd">Ctrl+=</kbd>、
                        <kbd className="pm-kbd">Ctrl+-</kbd>、<kbd className="pm-kbd">Ctrl+0</kbd>{' '}
                        或按住 <kbd className="pm-kbd">Ctrl+滚轮</kbd> 实时调节（图片预览区自动避让）。
                      </div>
                    </div>
                  ) : (
                    <div className="pm-settings-notice">
                      当前在嵌入式插件宿主中运行，界面缩放由宿主工作区统一管理，避免双层缩放失真。
                    </div>
                  )}
                </section>
              </>
            )}

            {tab === 'platform' && (
              <>
                <div className="pm-settings-page-head">
                  <h3 className="pm-settings-page-title">工作台与平台</h3>
                  <p className="pm-settings-page-desc">
                    统一调整左侧项目栏、工作区布局偏好，并查看当前运行宿主、快捷键档位与私有数据目录。
                  </p>
                </div>

                <section className="pm-ai-section">
                  <h4 className="pm-ai-section-title">工作台布局与项目栏偏好</h4>

                  <div className="pm-setting-row">
                    <div className="pm-setting-row-meta">
                      <strong className="pm-setting-row-label">左侧项目栏默认排序</strong>
                      <span className="pm-ai-muted">
                        调整左侧监控栏的项目排序方式（置顶项目始终保持最前，切换后自动记忆）。
                      </span>
                    </div>
                    <select
                      className="pm-ai-select pm-setting-control-select"
                      aria-label="左侧项目栏默认排序"
                      value={sidebarSort}
                      onChange={(e) => onChangeSidebarSort(e.target.value as SidebarSort)}
                    >
                      {SIDEBAR_SORT_OPTIONS.map((opt) => (
                        <option key={opt.id} value={opt.id}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="pm-setting-row">
                    <div className="pm-setting-row-meta">
                      <strong className="pm-setting-row-label">左侧多项目监控栏</strong>
                      <span className="pm-ai-muted">
                        控制左侧项目监控栏展开状态及宽度（也可直接拖拽右侧分隔线或按 Ctrl+B 切换）。
                      </span>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={!sidebarCollapsed}
                      aria-label="展开左侧多项目监控栏"
                      className={`pm-switch ${!sidebarCollapsed ? 'is-on' : ''}`}
                      onClick={onToggleSidebar}
                    >
                      <span className="pm-switch-track">
                        <span className="pm-switch-thumb" />
                      </span>
                      <span className="pm-switch-label">{sidebarCollapsed ? '已收起' : '已展开'}</span>
                    </button>
                  </div>

                  {!sidebarCollapsed && (
                    <div className="pm-setting-subrow">
                      <span className="pm-ai-muted">侧栏宽度</span>
                      <input
                        type="range"
                        className="pm-settings-range"
                        aria-label="左侧项目栏宽度"
                        min={MIN_SIDEBAR_WIDTH}
                        max={MAX_SIDEBAR_WIDTH}
                        step={4}
                        value={safeSidebarWidth}
                        onChange={(e) => onChangeSidebarWidth(Number(e.target.value))}
                      />
                      <span className="pm-mono pm-setting-val-chip">{safeSidebarWidth}px</span>
                      <button
                        type="button"
                        className="pm-btn pm-btn-subtle"
                        disabled={safeSidebarWidth === DEFAULT_SIDEBAR_WIDTH}
                        onClick={() => onChangeSidebarWidth(DEFAULT_SIDEBAR_WIDTH)}
                      >
                        恢复默认
                      </button>
                    </div>
                  )}

                  <div className="pm-setting-row">
                    <div className="pm-setting-row-meta">
                      <strong className="pm-setting-row-label">右侧文件分屏对照</strong>
                      <span className="pm-ai-muted">
                        在开发步骤或 Git 变更视图旁并排打开源码阅读与编辑栏。
                      </span>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={splitOpen}
                      aria-label="开启右侧文件分屏对照"
                      className={`pm-switch ${splitOpen ? 'is-on' : ''}`}
                      disabled={!activeProjectPath}
                      onClick={onToggleSplit}
                    >
                      <span className="pm-switch-track">
                        <span className="pm-switch-thumb" />
                      </span>
                      <span className="pm-switch-label">{splitOpen ? '已开启' : '未开启'}</span>
                    </button>
                  </div>

                  {hostBridge.aiMode === 'builtin' && (
                    <div className="pm-setting-row">
                      <div className="pm-setting-row-meta">
                        <strong className="pm-setting-row-label">右侧上下文 AI 对话抽屉</strong>
                        <span className="pm-ai-muted">
                          随时带文件选区、Git Diff 或步骤卡片向本地 CLI / API 提问（快捷键 Ctrl+J）。
                        </span>
                      </div>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={chatDrawerOpen}
                        aria-label="展开右侧上下文 AI 对话抽屉"
                        className={`pm-switch ${chatDrawerOpen ? 'is-on' : ''}`}
                        disabled={!activeProjectPath}
                        onClick={onToggleChatDrawer}
                      >
                        <span className="pm-switch-track">
                          <span className="pm-switch-thumb" />
                        </span>
                        <span className="pm-switch-label">{chatDrawerOpen ? '已展开' : '已收起'}</span>
                      </button>
                    </div>
                  )}
                </section>

                <section className="pm-ai-section">
                  <div className="pm-ai-section-head">
                    <h4 className="pm-ai-section-title">运行平台与宿主环境</h4>
                    <button
                      type="button"
                      className="pm-btn pm-btn-subtle"
                      onClick={() => {
                        onClose();
                        onOpenShortcuts();
                      }}
                    >
                      查看全部快捷键 (Ctrl+/)
                    </button>
                  </div>

                  <div className="pm-platform-kv-grid">
                    <div className="pm-platform-kv">
                      <span className="pm-platform-k">应用名称</span>
                      <strong className="pm-platform-v">开发平台（projects-mgr）</strong>
                    </div>
                    <div className="pm-platform-kv">
                      <span className="pm-platform-k">当前版本</span>
                      <strong className="pm-platform-v pm-mono">v{appVersion || '0.1.0'}</strong>
                    </div>
                    <div className="pm-platform-kv">
                      <span className="pm-platform-k">运行宿主</span>
                      <strong className="pm-platform-v">{hostKindLabel(hostBridge.hostKind)}</strong>
                    </div>
                    <div className="pm-platform-kv">
                      <span className="pm-platform-k">快捷键档位</span>
                      <strong className="pm-platform-v">
                        {hostBridge.shortcutProfile === 'desktop_full'
                          ? '桌面全量档 (desktop_full)'
                          : '宿主安全档 (embedded_safe)'}
                      </strong>
                    </div>
                    <div className="pm-platform-kv pm-platform-kv-wide">
                      <span className="pm-platform-k">AI 协同通道</span>
                      <strong className="pm-platform-v">{aiModeLabel(hostBridge.aiMode)}</strong>
                    </div>
                    <div className="pm-platform-kv pm-platform-kv-wide">
                      <span className="pm-platform-k">开发步骤路径约定</span>
                      <strong className="pm-platform-v pm-mono">
                        严格只认 &lt;项目根&gt;/.agents/steps（不回退扫描历史路径）
                      </strong>
                    </div>
                    <div className="pm-platform-kv pm-platform-kv-wide">
                      <span className="pm-platform-k">私有配置与状态目录</span>
                      <span className="pm-platform-path pm-mono">
                        {dataDir || '默认系统应用数据目录'}
                      </span>
                    </div>
                  </div>

                  <div className="pm-cap-grid" aria-label="当前宿主能力支持矩阵">
                    {capabilityRows.map((cap) => (
                      <span
                        key={cap.label}
                        className={`pm-ai-badge ${cap.enabled ? 'is-ready' : ''}`}
                      >
                        <span>{cap.enabled ? '●' : '○'}</span>
                        <span>{cap.label}</span>
                      </span>
                    ))}
                  </div>
                </section>
              </>
            )}

            {tab === 'ai' && showAiTab && (
              <>
                <div className="pm-settings-page-head">
                  <h3 className="pm-settings-page-title">模型与 API</h3>
                  <p className="pm-settings-page-desc">
                    管理本机大模型 CLI 自动探测、自定义 HTTP API Profile 与 Windows DPAPI 零明文密钥。
                  </p>
                </div>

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
                          className={`pm-btn ${profileSavedOk ? 'pm-action-succeeded' : ''}`}
                          disabled={savingProfile}
                          onClick={() => void handleSaveProfile(false)}
                        >
                          {profileSavedOk ? '✓ 已保存' : '保存配置'}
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
                              className={`pm-btn pm-btn-subtle ${
                                secretSavedOk ? 'pm-action-succeeded' : ''
                              }`}
                              disabled={savingProfile}
                              onClick={() => void handleSaveSecret()}
                            >
                              {secretSavedOk ? '✓ 凭据已更新' : '更新安全凭据'}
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
                <div className="pm-settings-page-head">
                  <h3 className="pm-settings-page-title">.agents 技能中心</h3>
                  <p className="pm-settings-page-desc">
                    扫描用户全局或项目级 .agents/skills，支持缺失一键补齐、更新前逐行 Diff 与自动备份回滚。
                  </p>
                </div>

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
                                <div className="pm-ai-muted" style={{ color: 'var(--warning)' }}>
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
                              <span className="pm-ai-muted" style={{ color: 'var(--warning)' }}>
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

            {tab === 'cache' && (
              <>
                <div className="pm-settings-page-head">
                  <h3 className="pm-settings-page-title">共享缓存</h3>
                  <p className="pm-settings-page-desc">
                    Tauri 桌面客户端、Antigravity 插件与 CLI 共用此本机磁盘缓存，实现专题与项目秒开。
                  </p>
                </div>

                <section className="pm-ai-section">
                  <div className="pm-ai-section-head">
                    <h4 className="pm-ai-section-title">跨平台共享缓存统计与清理</h4>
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
                          className={`pm-btn pm-btn-subtle ${
                            cacheClearedScope === 'current' ? 'pm-action-succeeded' : ''
                          }`}
                          disabled={cacheClearing}
                          onClick={() => void handleClearCache('current')}
                          title={`仅清理当前项目（${activeProjectPath}）的共享缓存分片`}
                        >
                          {cacheClearedScope === 'current' ? '✓ 已清空当前项目' : '清空当前项目缓存'}
                        </button>
                      )}
                      <button
                        type="button"
                        className={`pm-btn pm-btn-subtle ${
                          cacheClearedScope === 'all' ? 'pm-action-succeeded' : ''
                        }`}
                        disabled={cacheClearing}
                        onClick={() => void handleClearCache('all')}
                        title="清空本机所有项目的跨平台共享缓存，下次打开自动重建"
                      >
                        {cacheClearing
                          ? '清理中...'
                          : cacheClearedScope === 'all'
                            ? '✓ 已清空全部'
                            : '清空全部缓存'}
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
                      仅保存可随时重新推导的开发步骤、Git 追踪与目录角标只读快照，绝不写入项目目录或缓存任何密钥。
                    </div>
                  </div>
                </section>
              </>
            )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
