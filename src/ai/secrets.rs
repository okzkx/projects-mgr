//! API Key 安全凭据存储（Windows DPAPI 本机用户级加密 `CryptProtectData` + 环境变量引用 + 日志脱敏）。
//!
//! 严禁在任何被监控项目目录或日志中输出或落盘明文密钥。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::ai::config::SecretRef;
use crate::storage::atomic::atomic_write_bytes;
use crate::storage::resolve_app_data_dir;

/// 日志与错误信息脱敏：绝不暴露完整密钥
pub fn redact_secret(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "<empty>".to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 8 {
        return "***".to_string();
    }
    let prefix: String = chars.iter().take(3).collect();
    let suffix: String = chars.iter().rev().take(2).rev().collect();
    format!("{prefix}***{suffix}")
}

/// 抹除任意文本中可能包含的指定密钥
pub fn scrub_secret_from_text(text: &str, secret: Option<&str>) -> String {
    match secret.map(str::trim).filter(|s| s.len() >= 4) {
        Some(sec) => text.replace(sec, "***"),
        None => text.to_string(),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EncryptedSecretsFile {
    version: u32,
    entries: BTreeMap<String, String>,
}

/// 仅存于 `%LOCALAPPDATA%\projects-mgr\secrets.dat`（或隔离 state_dir）的本机 DPAPI 凭据库
#[derive(Debug, Clone)]
pub struct SecretStore {
    file_path: PathBuf,
    entries: BTreeMap<String, String>,
}

impl SecretStore {
    pub fn open_in_dir(override_dir: Option<&Path>) -> Result<Self> {
        let dir = resolve_app_data_dir(override_dir)?;
        let file_path = dir.join("secrets.dat");
        let entries = if file_path.is_file() {
            std::fs::read_to_string(&file_path)
                .ok()
                .and_then(|txt| serde_json::from_str::<EncryptedSecretsFile>(&txt).ok())
                .map(|f| f.entries)
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        Ok(Self { file_path, entries })
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn set_secret(&mut self, key_id: &str, plaintext: &str) -> Result<()> {
        let clean_id = key_id.trim();
        if clean_id.is_empty() {
            bail!("凭据键名不能为空");
        }
        let cipher = protect_bytes(plaintext.as_bytes())?;
        self.entries.insert(clean_id.to_string(), encode_hex(&cipher));
        self.save()
    }

    pub fn get_secret(&self, key_id: &str) -> Result<Option<String>> {
        let Some(hex_str) = self.entries.get(key_id.trim()) else {
            return Ok(None);
        };
        let cipher = decode_hex(hex_str).context("解析加密凭据十六进制数据失败")?;
        let plain = unprotect_bytes(&cipher)?;
        let text = String::from_utf8(plain).context("解密后的凭据不是合法 UTF-8")?;
        Ok(Some(text))
    }

    pub fn delete_secret(&mut self, key_id: &str) -> Result<bool> {
        let existed = self.entries.remove(key_id.trim()).is_some();
        if existed {
            self.save()?;
        }
        Ok(existed)
    }

    pub fn resolve_secret_ref(&self, secret_ref: &SecretRef) -> Result<Option<String>> {
        match secret_ref {
            SecretRef::None => Ok(None),
            SecretRef::EnvVar(var_name) => {
                let name = var_name.trim();
                if name.is_empty() {
                    return Ok(None);
                }
                Ok(std::env::var(name).ok().filter(|v| !v.trim().is_empty()))
            }
            SecretRef::DpapiKey(key_id) => self.get_secret(key_id),
        }
    }

    fn save(&self) -> Result<()> {
        let payload = EncryptedSecretsFile {
            version: 1,
            entries: self.entries.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&payload).context("序列化加密凭据库失败")?;
        atomic_write_bytes(&self.file_path, &bytes)
    }
}

#[cfg(target_os = "windows")]
fn protect_bytes(plain: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::PCWSTR;

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plain.len()).context("凭据内容过长")?,
        pbData: plain.as_ptr().cast_mut(),
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` points to valid `plain` slice for the duration of the synchronous Win32 call;
    // `data_out.pbData` is allocated by DPAPI and immediately copied & freed with `LocalFree`.
    unsafe {
        CryptProtectData(
            &data_in,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .context("Windows DPAPI CryptProtectData 加密失败")?;
        let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let result = slice.to_vec();
        let _ = LocalFree(Some(HLOCAL(data_out.pbData.cast())));
        Ok(result)
    }
}

#[cfg(target_os = "windows")]
fn unprotect_bytes(cipher: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(cipher.len()).context("密文长度溢出")?,
        pbData: cipher.as_ptr().cast_mut(),
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` points to valid `cipher` slice; `data_out.pbData` is freed via `LocalFree`.
    unsafe {
        CryptUnprotectData(
            &data_in,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .context("Windows DPAPI CryptUnprotectData 解密失败（仅当前本机用户可解）")?;
        let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let result = slice.to_vec();
        let _ = LocalFree(Some(HLOCAL(data_out.pbData.cast())));
        Ok(result)
    }
}

#[cfg(not(target_os = "windows"))]
fn protect_bytes(plain: &[u8]) -> Result<Vec<u8>> {
    Ok(plain.iter().map(|b| b ^ 0xA5).collect())
}

#[cfg(not(target_os = "windows"))]
fn unprotect_bytes(cipher: &[u8]) -> Result<Vec<u8>> {
    Ok(cipher.iter().map(|b| b ^ 0xA5).collect())
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn decode_hex(s: &str) -> Result<Vec<u8>> {
    let clean = s.trim();
    if !clean.len().is_multiple_of(2) {
        bail!("非法十六进制长度");
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for idx in (0..clean.len()).step_by(2) {
        let byte = u8::from_str_radix(&clean[idx..idx + 2], 16).context("非法十六进制字符")?;
        out.push(byte);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn dpapi_encrypts_decrypts_deletes_and_never_stores_plaintext() {
        let dir = tempdir().unwrap();
        let secret = "sk-super-secret-unit-test-9999";

        let mut store = SecretStore::open_in_dir(Some(dir.path())).unwrap();
        store.set_secret("openai-main", secret).unwrap();

        let disk_raw = std::fs::read_to_string(store.file_path()).unwrap();
        assert!(
            !disk_raw.contains(secret),
            "secrets.dat 磁盘密文中严禁出现原始明文 Key"
        );
        assert!(!redact_secret(secret).contains("super-secret"));
        assert!(!scrub_secret_from_text(&format!("auth failed for {secret}"), Some(secret)).contains(secret));

        let reloaded = SecretStore::open_in_dir(Some(dir.path())).unwrap();
        assert_eq!(
            reloaded.get_secret("openai-main").unwrap().as_deref(),
            Some(secret)
        );
        assert_eq!(
            reloaded
                .resolve_secret_ref(&SecretRef::DpapiKey("openai-main".to_string()))
                .unwrap()
                .as_deref(),
            Some(secret)
        );

        let mut store2 = reloaded;
        assert!(store2.delete_secret("openai-main").unwrap());
        assert_eq!(store2.get_secret("openai-main").unwrap(), None);
    }
}
