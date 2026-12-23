//! 零子进程毫秒级确定性指纹计算器（SHA-256）：
//! - Git 双层快速指纹：直接读取 `.git`（兼容普通仓库、worktree 与外置 `--separate-git-dir` 文件指针），
//!   不拉起任何 `git.exe` 子进程，亚毫秒级合成历史/分支/标签指纹（`history_fp`）与工作区索引指纹（`worktree_fp`）；
//! - 开发步骤确定性指纹：基于 `<项目根>/.agents/steps`（及路线图声明的 `notes_root`）计算跨进程、跨编译版本稳定的 SHA-256。

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::files::assert_inside_root;
use crate::steps::frontmatter::split_and_parse_frontmatter;

/// Git 双层快速指纹（零子进程计算）
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFastFingerprint {
    pub is_repo: bool,
    /// 历史、分支、远端跟踪引用与标签指纹（提交/切分支/新建删分支/打 tag/fetch 会立即变化；纯工作区未暂存编辑或仅 git add 不误改）
    pub history_fp: String,
    /// 工作区与索引指纹（在 history_fp 基础上叠加 `.git/index` 尾校验和与元数据、`refs/stash` 及合并/变基等活动操作标记）
    pub worktree_fp: String,
}

/// 解析仓库对应的 `(git_dir, common_dir)`，兼容普通 `.git` 目录、worktree `.git` 指针文件及 `--separate-git-dir`
pub fn resolve_git_dirs(repo_root: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut cur = Some(repo_root);
    let mut depth = 0usize;
    while let Some(dir) = cur {
        let dot_git = dir.join(".git");
        if dot_git.is_dir() {
            let common = resolve_common_dir(&dot_git);
            return Some((dot_git, common));
        }
        if dot_git.is_file()
            && let Ok(content) = fs::read_to_string(&dot_git)
            && let Some(resolved) = parse_gitdir_pointer(dir, &content)
            && resolved.is_dir()
        {
            let common = resolve_common_dir(&resolved);
            return Some((resolved, common));
        }
        depth += 1;
        if depth >= 6 {
            break;
        }
        cur = dir.parent();
    }
    None
}

fn parse_gitdir_pointer(base_dir: &Path, content: &str) -> Option<PathBuf> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("gitdir:")
            .or_else(|| trimmed.strip_prefix("GITDIR:"))
        {
            let raw = rest.trim().trim_matches('"');
            if raw.is_empty() {
                return None;
            }
            let p = PathBuf::from(raw);
            return Some(if p.is_absolute() { p } else { base_dir.join(p) });
        }
    }
    None
}

fn resolve_common_dir(git_dir: &Path) -> PathBuf {
    let common_file = git_dir.join("commondir");
    if let Ok(raw) = fs::read_to_string(&common_file) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            let candidate = if p.is_absolute() { p } else { git_dir.join(p) };
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    git_dir.to_path_buf()
}

/// 纯文件系统计算 Git 双层快速指纹（零 `git.exe` 子进程）
pub fn compute_git_fast_fingerprint(repo_root: &Path) -> GitFastFingerprint {
    let Some((git_dir, common_dir)) = resolve_git_dirs(repo_root) else {
        return GitFastFingerprint {
            is_repo: false,
            history_fp: "non-git".to_string(),
            worktree_fp: "non-git".to_string(),
        };
    };

    let mut hist_hasher = Sha256::new();
    hist_hasher.update(b"git-hist-v1\0");

    // 1. HEAD 文本与指向的具体 ref 内容
    let head_path = git_dir.join("HEAD");
    if let Ok(head_bytes) = fs::read(&head_path) {
        hist_hasher.update(b"HEAD:");
        hist_hasher.update(&head_bytes);
        hist_hasher.update(b"\0");
        if let Ok(head_str) = std::str::from_utf8(&head_bytes)
            && let Some(ref_name) = head_str.trim().strip_prefix("ref:")
        {
            let ref_rel = ref_name.trim();
            if !ref_rel.is_empty() {
                feed_small_file_or_meta(&mut hist_hasher, "HEAD_REF_COMMON", &common_dir.join(ref_rel), 128);
                if git_dir != common_dir {
                    feed_small_file_or_meta(&mut hist_hasher, "HEAD_REF_LOCAL", &git_dir.join(ref_rel), 128);
                }
            }
        }
    } else {
        hist_hasher.update(b"HEAD:missing\0");
    }

    // 2. packed-refs（分支/标签打包引用）
    feed_small_file_or_meta(&mut hist_hasher, "PACKED_REFS", &common_dir.join("packed-refs"), 512 * 1024);

    // 3. refs/heads、refs/remotes、refs/tags（读取小 ref 文件内容防止同毫秒连续提交碰撞）
    for sub in ["refs/heads", "refs/remotes", "refs/tags"] {
        let dir = common_dir.join(sub);
        let mut ref_files: Vec<(String, PathBuf)> = Vec::new();
        collect_files_rel(&dir, &dir, &mut ref_files);
        ref_files.sort_by(|a, b| a.0.cmp(&b.0));
        hist_hasher.update(sub.as_bytes());
        hist_hasher.update(b":");
        for (rel, abs) in ref_files {
            feed_small_file_or_meta(&mut hist_hasher, &rel, &abs, 128);
        }
        hist_hasher.update(b"\0");
    }

    // 4. FETCH_HEAD 元数据（感知 fetch 更新）
    feed_file_meta_only(&mut hist_hasher, "FETCH_HEAD", &git_dir.join("FETCH_HEAD"));

    let history_fp = format_sha256_prefix(&hist_hasher.finalize(), 16);

    // 工作区指纹以 history_fp 为基底，再叠加 index、stash 与活动合并/变基标记
    let mut wt_hasher = Sha256::new();
    wt_hasher.update(b"git-wt-v1\0");
    wt_hasher.update(history_fp.as_bytes());
    wt_hasher.update(b"\0");

    // 5. `.git/index` 元数据 + 尾部 20 字节 SHA-1 校验和（毫秒级感知任意暂存变化）
    feed_git_index_fingerprint(&mut wt_hasher, &git_dir.join("index"));

    // 6. stash 引用与日志
    feed_small_file_or_meta(&mut wt_hasher, "STASH_REF", &common_dir.join("refs/stash"), 128);
    feed_file_meta_only(&mut wt_hasher, "STASH_LOG", &common_dir.join("logs/refs/stash"));

    // 7. 活动操作标记（合并/拣选/回退/变基/二分）
    for marker in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "AUTO_MERGE",
    ] {
        feed_small_file_or_meta(&mut wt_hasher, marker, &git_dir.join(marker), 128);
    }
    for dir_marker in ["rebase-merge", "rebase-apply"] {
        let p = git_dir.join(dir_marker);
        wt_hasher.update(dir_marker.as_bytes());
        if p.is_dir() {
            wt_hasher.update(b":dir:");
            feed_file_meta_only(&mut wt_hasher, "msgnum", &p.join("msgnum"));
            feed_file_meta_only(&mut wt_hasher, "end", &p.join("end"));
            feed_file_meta_only(&mut wt_hasher, "head-name", &p.join("head-name"));
        } else {
            wt_hasher.update(b":none");
        }
        wt_hasher.update(b"\0");
    }

    let worktree_fp = format_sha256_prefix(&wt_hasher.finalize(), 16);

    GitFastFingerprint {
        is_repo: true,
        history_fp,
        worktree_fp,
    }
}

/// 路线图候选文件名（与 `src/steps/parser.rs` 保持一致）
const ROADMAP_CANDIDATES: &[&str] = &[
    "学习目标实现步骤.md",
    "开发目标实现步骤.md",
    "ROADMAP.md",
    "README.md",
];

/// 计算 `<项目根>/.agents/steps`（含路线图声明的 `notes_root`）的确定性 SHA-256 指纹（跨进程/跨编译版本稳定）
pub fn compute_steps_fingerprint(project_root: &Path) -> String {
    let steps_dir = project_root.join(".agents").join("steps");
    if !steps_dir.is_dir() {
        return "no-steps".to_string();
    }

    let mut entries: Vec<(String, u64, u128)> = Vec::new();
    collect_steps_meta_entries(&steps_dir, &steps_dir, "", &mut entries);

    // 若路线图 Frontmatter 声明了 `notes_root` 且严格位于项目根内，同步纳入其 `.md` 文件元数据
    if let Some(notes_dir) = resolve_declared_notes_root(project_root, &steps_dir) {
        collect_steps_meta_entries(&notes_dir, &notes_dir, "notes_root/", &mut entries);
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    hasher.update(b"steps-fp-v1\0");
    for (rel, len, mtime_nanos) in entries {
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(len.to_le_bytes());
        hasher.update(mtime_nanos.to_le_bytes());
    }
    format_sha256_prefix(&hasher.finalize(), 16)
}

/// 将任意 `.agents/steps` 目录直接算为确定性 `u64` 签名（替代不稳定的 `DefaultHasher`）
pub fn compute_steps_dir_sha256_u64(steps_dir: &Path) -> u64 {
    let mut entries: Vec<(String, u64, u128)> = Vec::new();
    collect_steps_meta_entries(steps_dir, steps_dir, "", &mut entries);
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    hasher.update(b"steps-dir-u64-v1\0");
    for (rel, len, mtime_nanos) in entries {
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(len.to_le_bytes());
        hasher.update(mtime_nanos.to_le_bytes());
    }
    let digest = hasher.finalize();
    u64::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ])
}

fn resolve_declared_notes_root(project_root: &Path, steps_dir: &Path) -> Option<PathBuf> {
    let rm_path = ROADMAP_CANDIDATES
        .iter()
        .map(|name| steps_dir.join(name))
        .find(|p| p.is_file())?;
    let content = fs::read_to_string(&rm_path).ok()?;
    let (fm, _) = split_and_parse_frontmatter(&content);
    let decl = fm.get("notes_root")?.trim();
    if decl.is_empty() {
        return None;
    }
    let joined = steps_dir.join(decl);
    let rel_candidate = joined
        .strip_prefix(project_root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| decl.to_string());
    let safe_dir = assert_inside_root(project_root, &rel_candidate).ok()?;
    if safe_dir.is_dir() && safe_dir != steps_dir {
        Some(safe_dir)
    } else {
        None
    }
}

fn collect_steps_meta_entries(
    root: &Path,
    dir: &Path,
    prefix: &str,
    out: &mut Vec<(String, u64, u128)>,
) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "_assets" || name == ".git" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_steps_meta_entries(root, &path, prefix, out);
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let rel = path
                .strip_prefix(root)
                .ok()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or(name);
            let mtime_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            out.push((format!("{prefix}{rel}"), meta.len(), mtime_nanos));
        }
    }
}

fn collect_files_rel(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_rel(root, &p, out);
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .ok()
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            out.push((rel, p));
        }
    }
}

fn feed_file_meta_only(hasher: &mut Sha256, label: &str, path: &Path) {
    hasher.update(label.as_bytes());
    if let Ok(meta) = fs::metadata(path) {
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.update(b":1:");
        hasher.update(meta.len().to_le_bytes());
        hasher.update(mtime.to_le_bytes());
    } else {
        hasher.update(b":0");
    }
    hasher.update(b"\0");
}

fn feed_small_file_or_meta(hasher: &mut Sha256, label: &str, path: &Path, max_inline_bytes: u64) {
    hasher.update(label.as_bytes());
    if let Ok(meta) = fs::metadata(path) {
        let len = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.update(b":1:");
        hasher.update(len.to_le_bytes());
        hasher.update(mtime.to_le_bytes());
        if len <= max_inline_bytes
            && let Ok(bytes) = fs::read(path)
        {
            hasher.update(b":");
            hasher.update(&bytes);
        }
    } else {
        hasher.update(b":0");
    }
    hasher.update(b"\0");
}

/// 读取 `.git/index` 的体积、mtime 以及尾部 20 字节校验和（零全文件读取即可精准感知暂存变化）
fn feed_git_index_fingerprint(hasher: &mut Sha256, index_path: &Path) {
    hasher.update(b"INDEX");
    if let Ok(mut file) = File::open(index_path)
        && let Ok(meta) = file.metadata()
    {
        let len = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.update(b":1:");
        hasher.update(len.to_le_bytes());
        hasher.update(mtime.to_le_bytes());
        if len >= 20 && file.seek(SeekFrom::End(-20)).is_ok() {
            let mut tail = [0u8; 20];
            if file.read_exact(&mut tail).is_ok() {
                hasher.update(tail);
            }
        }
    } else {
        hasher.update(b":0");
    }
    hasher.update(b"\0");
}

fn format_sha256_prefix(digest: &[u8], byte_count: usize) -> String {
    let take = byte_count.min(digest.len());
    let mut out = String::with_capacity(take * 2);
    for b in &digest[..take] {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    fn run_git(dir: &Path, args: &[&str]) {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let status = cmd.status().expect("执行 git 失败");
        assert!(status.success(), "git {:?} 执行失败", args);
    }

    #[test]
    fn git_fast_fingerprint_tracks_commits_branches_tags_staging_and_worktrees() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("repo");
        fs::create_dir_all(&repo).unwrap();

        // 1. 非 Git 目录
        let non_git = compute_git_fast_fingerprint(&repo);
        assert!(!non_git.is_repo);

        // 2. 初始化并首提交
        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "user.name", "Tester"]);
        fs::write(repo.join("a.txt"), "v1\n").unwrap();
        run_git(&repo, &["add", "a.txt"]);
        run_git(&repo, &["commit", "-m", "init"]);

        let fp_init = compute_git_fast_fingerprint(&repo);
        assert!(fp_init.is_repo);
        assert_eq!(fp_init, compute_git_fast_fingerprint(&repo));

        // 3. 纯工作区未暂存编辑不应误改 history_fp
        fs::write(repo.join("a.txt"), "v1 modified unstaged\n").unwrap();
        let fp_unstaged = compute_git_fast_fingerprint(&repo);
        assert_eq!(fp_unstaged.history_fp, fp_init.history_fp);

        // 4. git add 暂存应立刻改变 worktree_fp，但保持 history_fp 不变
        run_git(&repo, &["add", "a.txt"]);
        let fp_staged = compute_git_fast_fingerprint(&repo);
        assert_eq!(fp_staged.history_fp, fp_init.history_fp);
        assert_ne!(fp_staged.worktree_fp, fp_init.worktree_fp);

        // 5. 新提交应同时改变 history_fp 与 worktree_fp
        run_git(&repo, &["commit", "-m", "second"]);
        let fp_commit2 = compute_git_fast_fingerprint(&repo);
        assert_ne!(fp_commit2.history_fp, fp_init.history_fp);
        assert_ne!(fp_commit2.worktree_fp, fp_staged.worktree_fp);

        // 6. 切分支应改变 history_fp
        run_git(&repo, &["switch", "-c", "feat/demo"]);
        let fp_branch = compute_git_fast_fingerprint(&repo);
        assert_ne!(fp_branch.history_fp, fp_commit2.history_fp);

        // 7. 打 tag 应改变 history_fp
        run_git(&repo, &["tag", "v0.1.0"]);
        let fp_tag = compute_git_fast_fingerprint(&repo);
        assert_ne!(fp_tag.history_fp, fp_branch.history_fp);

        // 8. worktree 目录（.git 为文件指针）同样准确识别
        let wt_dir = tmp.path().join("repo-wt");
        run_git(
            &repo,
            &["worktree", "add", &wt_dir.to_string_lossy(), "main"],
        );
        let fp_wt = compute_git_fast_fingerprint(&wt_dir);
        assert!(fp_wt.is_repo);
        assert_ne!(fp_wt.history_fp, fp_tag.history_fp);
    }

    #[test]
    fn steps_sha256_fingerprint_is_deterministic_and_detects_edits_and_notes_root() {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("steps-repo");
        fs::create_dir_all(&repo).unwrap();
        assert_eq!(compute_steps_fingerprint(&repo), "no-steps");

        let steps_dir = repo.join(".agents").join("steps");
        let docs_dir = repo.join(".agents").join("docs");
        fs::create_dir_all(&steps_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let roadmap = steps_dir.join("学习目标实现步骤.md");
        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nnotes_root: ../docs\n---\n# 路线图\n",
        )
        .unwrap();
        fs::write(docs_dir.join("note.md"), "# 调研笔记\n").unwrap();

        let fp1 = compute_steps_fingerprint(&repo);
        let fp1_again = compute_steps_fingerprint(&repo);
        assert_eq!(fp1, fp1_again);
        assert_ne!(fp1, "no-steps");

        // 修改步骤文档
        fs::write(
            &roadmap,
            "---\nschema: agy-steps/v1\nnotes_root: ../docs\n---\n# 路线图更新了更多内容\n",
        )
        .unwrap();
        let fp2 = compute_steps_fingerprint(&repo);
        assert_ne!(fp2, fp1);

        // 修改 notes_root 下文档也能感知
        fs::write(docs_dir.join("note.md"), "# 调研笔记追加新段落内容\n").unwrap();
        let fp3 = compute_steps_fingerprint(&repo);
        assert_ne!(fp3, fp2);
    }

    #[test]
    fn detects_real_repo_separate_git_dir_fast() {
        let self_repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let start = std::time::Instant::now();
        let fp = compute_git_fast_fingerprint(self_repo);
        let elapsed_ms = start.elapsed().as_millis();
        assert!(fp.is_repo, "应兼容本仓库外置 .git 指针文件");
        assert_eq!(fp.history_fp.len(), 32);
        assert_eq!(fp.worktree_fp.len(), 32);
        assert!(
            elapsed_ms < 200,
            "零子进程 Git 指纹应毫秒级完成，实测 {elapsed_ms}ms"
        );
    }
}
