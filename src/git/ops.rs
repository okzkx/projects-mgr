//! Git 本地工作区写操作：暂存、取消暂存、安全放弃更改（未跟踪受根目录防越界约束）与 UTF-8 无 BOM 临时文件提交/Amend。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};

use crate::files::assert_inside_root;
use crate::git::runner::{GitRunOptions, run_git_raw, run_git_text};

static TEMP_MSG_COUNTER: AtomicU64 = AtomicU64::new(1);

/// RAII 临时文件守护：确保无论提交成功还是失败都会清理临时提交说明文件
struct TempCommitMsgFile(PathBuf);

impl TempCommitMsgFile {
    fn create(message: &str) -> Result<Self> {
        let seq = TEMP_MSG_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("projects-mgr-commit-{pid}-{seq}.txt"));
        // 严格以 UTF-8 无 BOM 字节写出，彻底避免 Windows 命令行转码乱码
        fs::write(&path, message.as_bytes())
            .with_context(|| format!("写入临时提交说明文件失败：{}", path.display()))?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempCommitMsgFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// 暂存指定相对路径文件列表（支持新增、修改与删除）
pub fn stage_files(repo_dir: &Path, paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = vec!["add", "--"];
    for p in paths {
        args.push(p.as_str());
    }
    run_git_text(repo_dir, &args, false)?;
    Ok(())
}

/// 暂存工作区全部改动（含新增与删除）
pub fn stage_all(repo_dir: &Path) -> Result<()> {
    run_git_text(repo_dir, &["add", "-A"], false)?;
    Ok(())
}

/// 取消暂存指定文件（自动兼容尚无首次提交的 unborn HEAD 仓库）
pub fn unstage_files(repo_dir: &Path, paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = vec!["reset", "HEAD", "--"];
    for p in paths {
        args.push(p.as_str());
    }
    let out = run_git_raw(repo_dir, &args, GitRunOptions::write())?;
    if out.success() {
        return Ok(());
    }
    // 兼容无提交的空仓库：回退使用 git rm --cached
    let mut fallback: Vec<&str> = vec!["rm", "--cached", "-r", "--"];
    for p in paths {
        fallback.push(p.as_str());
    }
    run_git_text(repo_dir, &fallback, false)?;
    Ok(())
}

/// 取消暂存全部已暂存文件
pub fn unstage_all(repo_dir: &Path) -> Result<()> {
    let out = run_git_raw(repo_dir, &["reset", "HEAD"], GitRunOptions::write())?;
    if out.success() {
        return Ok(());
    }
    run_git_text(repo_dir, &["rm", "--cached", "-r", "."], false)?;
    Ok(())
}

/// 放弃已跟踪文件的本地工作区修改（调用前界面必须先做二次确认）
pub fn discard_tracked_files(repo_dir: &Path, paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = vec!["checkout", "--"];
    for p in paths {
        args.push(p.as_str());
    }
    run_git_text(repo_dir, &args, false)?;
    Ok(())
}

/// 删除指定未跟踪文件或目录（严格通过 `assert_inside_root` 锁死在仓库根目录以内）
pub fn discard_untracked_files(repo_dir: &Path, paths: &[String]) -> Result<()> {
    for rel in paths {
        let abs = assert_inside_root(repo_dir, rel)?;
        if !abs.exists() {
            continue;
        }
        if abs.is_dir() {
            fs::remove_dir_all(&abs)
                .with_context(|| format!("删除未跟踪目录失败：{}", abs.display()))?;
        } else {
            fs::remove_file(&abs)
                .with_context(|| format!("删除未跟踪文件失败：{}", abs.display()))?;
        }
    }
    Ok(())
}

/// 通过 UTF-8 无 BOM 临时文件执行 `git commit -F`（支持普通提交与 Amend），提交后自动删除临时文件
pub fn create_commit(repo_dir: &Path, message: &str, amend: bool) -> Result<String> {
    let normalized = message.replace("\r\n", "\n");
    if normalized.trim().is_empty() {
        bail!("提交说明不能为空，请先填写简短清晰的提交摘要");
    }
    let temp = TempCommitMsgFile::create(&normalized)?;
    let temp_str = temp.path().to_string_lossy().to_string();

    let mut args: Vec<&str> = vec!["commit", "-F", temp_str.as_str()];
    if amend {
        args.push("--amend");
    }
    let stdout = run_git_text(repo_dir, &args, false)?;
    Ok(stdout.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::status::get_working_status;
    use tempfile::tempdir;

    #[test]
    fn stage_unstage_discard_and_utf8_commit_amend_work_end_to_end() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        run_git_text(root, &["init"], false).unwrap();
        run_git_text(root, &["config", "user.email", "dev@example.com"], false).unwrap();
        run_git_text(root, &["config", "user.name", "Dev"], false).unwrap();

        fs::write(root.join("note.txt"), "v1\n").unwrap();
        stage_files(root, &["note.txt".to_string()]).unwrap();
        let st = get_working_status(root).unwrap();
        assert_eq!(st.staged.len(), 1);

        // 在 unborn HEAD 下取消暂存也能顺利回退
        unstage_files(root, &["note.txt".to_string()]).unwrap();
        let st = get_working_status(root).unwrap();
        assert!(st.staged.is_empty());
        assert_eq!(st.untracked.len(), 1);

        // 暂存并用多行中文提交
        stage_all(root).unwrap();
        create_commit(root, "feat(demo): 首次中文提交\n\n这里是第二段中文详细说明。", false)
            .unwrap();
        let log1 = run_git_text(root, &["log", "-1", "--pretty=%B"], true).unwrap();
        assert!(log1.contains("首次中文提交"));
        assert!(log1.contains("这里是第二段中文详细说明"));

        // Amend 修改提交说明
        create_commit(root, "feat(demo): 修正后的中文提交标题", true).unwrap();
        let log2 = run_git_text(root, &["log", "-1", "--pretty=%B"], true).unwrap();
        assert_eq!(log2.trim(), "feat(demo): 修正后的中文提交标题");

        // 放弃已跟踪修改与删除未跟踪文件
        fs::write(root.join("note.txt"), "dirty\n").unwrap();
        fs::write(root.join("trash.txt"), "remove me\n").unwrap();
        discard_tracked_files(root, &["note.txt".to_string()]).unwrap();
        discard_untracked_files(root, &["trash.txt".to_string()]).unwrap();

        assert_eq!(fs::read_to_string(root.join("note.txt")).unwrap().trim(), "v1");
        assert!(!root.join("trash.txt").exists());
        // 越界删除必须被拦截
        assert!(discard_untracked_files(root, &["../escape.txt".to_string()]).is_err());
    }
}
