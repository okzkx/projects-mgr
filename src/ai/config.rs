//! 多供应方 AI Profile 配置模型与原子持久化（严禁在明文配置文件中保存任何 API Key）。

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::ai::cli_probe::DetectedCli;
use crate::storage::atomic::atomic_write_bytes;
use crate::storage::resolve_app_data_dir;

/// AI 供应方通道类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    #[default]
    LocalCli,
    OpenAiCompat,
    Anthropic,
}

impl AiProviderKind {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::LocalCli => "本地 CLI",
            Self::OpenAiCompat => "OpenAI 兼容 API",
            Self::Anthropic => "Anthropic API",
        }
    }

    pub fn is_http(self) -> bool {
        matches!(self, Self::OpenAiCompat | Self::Anthropic)
    }
}

/// CLI 输出流格式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CliStreamFormat {
    #[default]
    PlainText,
    StreamJson,
}

/// API Key 安全引用方式（绝不在此结构内存放明文密钥）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", content = "value", rename_all = "snake_case")]
pub enum SecretRef {
    #[default]
    None,
    /// 引用系统环境变量名（例如 `OPENAI_API_KEY`）
    EnvVar(String),
    /// 引用存于 Windows DPAPI 加密库 `secrets.dat` 内的键名
    DpapiKey(String),
}

impl SecretRef {
    pub fn label_cn(&self) -> String {
        match self {
            Self::None => "未配置凭据".to_string(),
            Self::EnvVar(name) => format!("环境变量 ${name}"),
            Self::DpapiKey(key_id) => format!("DPAPI 本机加密 ({key_id})"),
        }
    }
}

/// 单个大模型 CLI 或 HTTP API Profile（全字段非敏感，可安全落盘至 `%LOCALAPPDATA%\projects-mgr\ai_profiles.json`）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProfile {
    pub id: String,
    pub name: String,
    pub kind: AiProviderKind,
    #[serde(default)]
    pub cli_command: String,
    #[serde(default)]
    pub cli_args_template: Vec<String>,
    #[serde(default)]
    pub cli_stream_format: CliStreamFormat,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub http_proxy: Option<String>,
    #[serde(default)]
    pub secret_ref: SecretRef,
}

fn default_temperature() -> f32 {
    0.2
}

fn default_timeout_secs() -> u64 {
    180
}

impl AiProfile {
    pub fn new_local_cli(id: impl Into<String>, name: impl Into<String>, cmd: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: AiProviderKind::LocalCli,
            cli_command: cmd.into(),
            cli_args_template: args,
            cli_stream_format: CliStreamFormat::PlainText,
            base_url: String::new(),
            model: String::new(),
            temperature: default_temperature(),
            timeout_secs: default_timeout_secs(),
            http_proxy: None,
            secret_ref: SecretRef::None,
        }
    }

    pub fn new_openai_compat(
        id: impl Into<String>,
        name: impl Into<String>,
        base_url: impl Into<String>,
        model: impl Into<String>,
        secret_ref: SecretRef,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: AiProviderKind::OpenAiCompat,
            cli_command: String::new(),
            cli_args_template: Vec::new(),
            cli_stream_format: CliStreamFormat::PlainText,
            base_url: base_url.into(),
            model: model.into(),
            temperature: default_temperature(),
            timeout_secs: 90,
            http_proxy: None,
            secret_ref,
        }
    }

    pub fn new_anthropic(
        id: impl Into<String>,
        name: impl Into<String>,
        base_url: impl Into<String>,
        model: impl Into<String>,
        secret_ref: SecretRef,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: AiProviderKind::Anthropic,
            cli_command: String::new(),
            cli_args_template: Vec::new(),
            cli_stream_format: CliStreamFormat::PlainText,
            base_url: base_url.into(),
            model: model.into(),
            temperature: default_temperature(),
            timeout_secs: 90,
            http_proxy: None,
            secret_ref,
        }
    }
}

/// 持久化在 `%LOCALAPPDATA%\projects-mgr\ai_profiles.json` 的配置总表
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProfilesFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub default_cli_profile_id: Option<String>,
    #[serde(default)]
    pub default_api_profile_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<AiProfile>,
}

fn default_version() -> u32 {
    1
}

impl Default for AiProfilesFile {
    fn default() -> Self {
        Self {
            version: 1,
            default_cli_profile_id: None,
            default_api_profile_id: None,
            profiles: Vec::new(),
        }
    }
}

impl AiProfilesFile {
    pub fn default_cli_profile(&self) -> Option<&AiProfile> {
        if let Some(id) = self.default_cli_profile_id.as_deref()
            && let Some(p) = self
                .profiles
                .iter()
                .find(|p| p.id == id && p.kind == AiProviderKind::LocalCli)
        {
            return Some(p);
        }
        self.profiles
            .iter()
            .find(|p| p.kind == AiProviderKind::LocalCli)
    }

    pub fn default_api_profile(&self) -> Option<&AiProfile> {
        if let Some(id) = self.default_api_profile_id.as_deref()
            && let Some(p) = self.profiles.iter().find(|p| p.id == id && p.kind.is_http())
        {
            return Some(p);
        }
        self.profiles.iter().find(|p| p.kind.is_http())
    }

    pub fn upsert_profile(&mut self, profile: AiProfile) {
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.id == profile.id) {
            *slot = profile;
        } else {
            self.profiles.push(profile);
        }
        self.ensure_defaults();
    }

    pub fn remove_profile(&mut self, id: &str) -> bool {
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != id);
        if self.default_cli_profile_id.as_deref() == Some(id) {
            self.default_cli_profile_id = None;
        }
        if self.default_api_profile_id.as_deref() == Some(id) {
            self.default_api_profile_id = None;
        }
        self.ensure_defaults();
        self.profiles.len() != before
    }

    pub fn ensure_defaults(&mut self) {
        if self.default_cli_profile_id.is_none() {
            self.default_cli_profile_id = self
                .profiles
                .iter()
                .find(|p| p.kind == AiProviderKind::LocalCli)
                .map(|p| p.id.clone());
        }
        if self.default_api_profile_id.is_none() {
            self.default_api_profile_id = self
                .profiles
                .iter()
                .find(|p| p.kind.is_http())
                .map(|p| p.id.clone());
        }
    }
}

/// 根据本机探测出的 CLI 列表生成初始可用 Profile（附带 OpenAI / Anthropic 环境变量参考模板）
pub fn default_profiles_for_detected_clis(detected: &[DetectedCli]) -> AiProfilesFile {
    let mut file = AiProfilesFile::default();
    for cli in detected {
        if !cli.available {
            continue;
        }
        let cmd = cli
            .resolved_path
            .clone()
            .unwrap_or_else(|| cli.binary_name.clone());
        let args = match cli.binary_name.as_str() {
            "agy" => vec!["chat".to_string(), "{prompt}".to_string()],
            "claude" => vec!["-p".to_string(), "{prompt}".to_string()],
            "codex" => vec!["exec".to_string(), "{prompt}".to_string()],
            "gemini" => vec!["-p".to_string(), "{prompt}".to_string()],
            _ => vec!["{prompt}".to_string()],
        };
        file.upsert_profile(AiProfile::new_local_cli(
            format!("cli-{}", cli.binary_name),
            format!("{} CLI", cli.display_name),
            cmd,
            args,
        ));
    }

    file.upsert_profile(AiProfile::new_openai_compat(
        "api-openai-default",
        "OpenAI 兼容接口（环境变量）",
        "https://api.openai.com/v1",
        "gpt-4o-mini",
        SecretRef::EnvVar("OPENAI_API_KEY".to_string()),
    ));
    file.upsert_profile(AiProfile::new_anthropic(
        "api-anthropic-default",
        "Anthropic Claude 接口（环境变量）",
        "https://api.anthropic.com",
        "claude-sonnet-4-20250514",
        SecretRef::EnvVar("ANTHROPIC_API_KEY".to_string()),
    ));
    file.ensure_defaults();
    file
}

/// `ai_profiles.json` 持久化管理器（严格隔离在应用数据目录）
#[derive(Debug, Clone)]
pub struct AiConfigStore {
    data_dir: PathBuf,
    file_path: PathBuf,
    config: AiProfilesFile,
}

impl AiConfigStore {
    pub fn open_in_dir(override_dir: Option<&Path>) -> Result<Self> {
        let data_dir = resolve_app_data_dir(override_dir)?;
        let file_path = data_dir.join("ai_profiles.json");
        let config = if file_path.is_file() {
            match std::fs::read_to_string(&file_path)
                .ok()
                .and_then(|txt| serde_json::from_str::<AiProfilesFile>(&txt).ok())
            {
                Some(mut parsed) => {
                    parsed.ensure_defaults();
                    parsed
                }
                None => AiProfilesFile::default(),
            }
        } else {
            AiProfilesFile::default()
        };
        Ok(Self {
            data_dir,
            file_path,
            config,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn config(&self) -> &AiProfilesFile {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut AiProfilesFile {
        &mut self.config
    }

    pub fn save(&self) -> Result<()> {
        let json = serde_json::to_vec_pretty(&self.config).context("序列化 ai_profiles.json 失败")?;
        atomic_write_bytes(&self.file_path, &json)
    }

    /// 首次空白时基于探测到的本机 CLI 填充默认配置并写盘
    pub fn seed_defaults_if_empty(&mut self, detected: &[DetectedCli]) -> Result<bool> {
        if !self.config.profiles.is_empty() {
            return Ok(false);
        }
        self.config = default_profiles_for_detected_clis(detected);
        self.save()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrips_profiles_and_defaults_without_plaintext_keys() {
        let dir = tempdir().unwrap();
        let mut store = AiConfigStore::open_in_dir(Some(dir.path())).unwrap();
        let detected = vec![DetectedCli {
            binary_name: "claude".to_string(),
            display_name: "Claude Code".to_string(),
            available: true,
            resolved_path: Some(r"C:\Tools\claude.cmd".to_string()),
        }];
        assert!(store.seed_defaults_if_empty(&detected).unwrap());
        assert_eq!(
            store.config().default_cli_profile().map(|p| p.id.as_str()),
            Some("cli-claude")
        );
        assert_eq!(
            store.config().default_api_profile().map(|p| p.id.as_str()),
            Some("api-openai-default")
        );

        let reloaded = AiConfigStore::open_in_dir(Some(dir.path())).unwrap();
        assert_eq!(reloaded.config().profiles.len(), 3);
        let raw_json = std::fs::read_to_string(reloaded.file_path()).unwrap();
        assert!(raw_json.contains("OPENAI_API_KEY"));
        assert!(!raw_json.contains("sk-"));
    }
}
