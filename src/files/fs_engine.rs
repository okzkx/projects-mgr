//! 安全项目目录引擎：严格限制路径在项目根以内、按需单层列目录、新建/重命名与系统定位。

use std::cmp::Ordering;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// 单个目录树节点的轻量元数据
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntryNode {
    pub name: String,
    /// 以 `/` 分隔的相对项目根路径（如 `src/ui/sidebar.rs`）
    pub rel_path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub is_hidden: bool,
    pub ext: Option<String>,
}

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// 校验单个新建/重命名文件名是否合法（拦截 Windows 非法字符、路径分隔符与保留设备名）
pub fn validate_entry_name(raw_name: &str) -> Result<String> {
    let name = raw_name.trim();
    if name.is_empty() {
        bail!("名称不能为空");
    }
    if name == "." || name == ".." {
        bail!("名称不能为 '.' 或 '..'");
    }
    if name.ends_with('.') || name.ends_with(' ') {
        bail!("Windows 文件名不能以句点或空格结尾");
    }
    for ch in name.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            bail!("名称包含非法字符：{ch:?}");
        }
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
        bail!("名称使用了 Windows 系统保留字：{name}");
    }
    Ok(name.to_string())
}

/// 严格校验目标路径必须位于 `root` 项目根目录之内（防止 `../`、盘符跳出与符号链接越界）
pub fn assert_inside_root(root: &Path, rel_or_abs: &str) -> Result<PathBuf> {
    let canonical_root = fs::canonicalize(root)
        .with_context(|| format!("项目根目录不存在或不可访问：{}", root.display()))?;

    let trimmed = rel_or_abs.trim();
    if trimmed.is_empty() || trimmed == "." {
        return Ok(canonical_root);
    }

    let candidate_input = Path::new(trimmed);
    let combined = if candidate_input.is_absolute() {
        candidate_input.to_path_buf()
    } else {
        // 先做词法组件检查，拒绝在相对路径里出现 Prefix / RootDir 逃逸
        let mut built = canonical_root.clone();
        for comp in candidate_input.components() {
            match comp {
                Component::Normal(part) => built.push(part),
                Component::CurDir => {}
                Component::ParentDir => {
                    if !built.pop() || !built.starts_with(&canonical_root) {
                        bail!("路径越界：不允许访问项目根目录之外的路径（{trimmed}）");
                    }
                }
                Component::RootDir | Component::Prefix(_) => {
                    bail!("路径越界：相对路径包含根前缀（{trimmed}）");
                }
            }
        }
        built
    };

    // 若路径本身存在，直接 canonicalize 校验符号链接真实目标仍在根内
    if combined.exists() {
        let resolved = fs::canonicalize(&combined)
            .with_context(|| format!("解析路径失败：{}", combined.display()))?;
        if !resolved.starts_with(&canonical_root) {
            bail!("路径越界：目标指向项目根目录之外（{trimmed}）");
        }
        return Ok(resolved);
    }

    // 若目标尚未创建，向上找到最近存在的祖先做 canonicalize 校验，再把未创建后缀拼回
    let mut existing_ancestor = combined.as_path();
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    while !existing_ancestor.exists() {
        let Some(name) = existing_ancestor.file_name() else {
            bail!("路径越界或无效父目录：{trimmed}");
        };
        missing_tail.push(name.to_os_string());
        let Some(parent) = existing_ancestor.parent() else {
            bail!("路径越界或无效父目录：{trimmed}");
        };
        existing_ancestor = parent;
    }

    let mut resolved = fs::canonicalize(existing_ancestor)
        .with_context(|| format!("解析父目录失败：{}", existing_ancestor.display()))?;
    if !resolved.starts_with(&canonical_root) {
        bail!("路径越界：父目录位于项目根目录之外（{trimmed}）");
    }
    for segment in missing_tail.into_iter().rev() {
        resolved.push(segment);
    }
    if !resolved.starts_with(&canonical_root) {
        bail!("路径越界：目标路径逃逸出项目根目录（{trimmed}）");
    }
    Ok(resolved)
}

/// 将已校验在根内的绝对路径转为 `/` 分隔的相对路径
pub fn to_rel_posix_path(root: &Path, abs: &Path) -> Result<String> {
    let canonical_root = fs::canonicalize(root)?;
    let target = if abs.exists() {
        fs::canonicalize(abs)?
    } else {
        abs.to_path_buf()
    };
    let rel = target
        .strip_prefix(&canonical_root)
        .with_context(|| format!("路径 {} 不在根目录 {} 内", target.display(), canonical_root.display()))?;
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();
    Ok(parts.join("/"))
}

/// 按需懒加载单层目录（文件夹在前，自然名称升序）
pub fn list_directory(root: &Path, rel_dir: &str, show_hidden: bool) -> Result<Vec<DirEntryNode>> {
    let dir_path = assert_inside_root(root, rel_dir)?;
    if !dir_path.is_dir() {
        bail!("目标不是文件夹：{}", dir_path.display());
    }

    let prefix = to_rel_posix_path(root, &dir_path)?;
    let mut items = Vec::new();
    let rd = fs::read_dir(&dir_path)
        .with_context(|| format!("读取目录失败：{}", dir_path.display()))?;

    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_hidden = is_hidden_entry(&name);
        if !show_hidden && is_hidden {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let is_dir = meta.is_dir();
        let size_bytes = if is_dir { 0 } else { meta.len() };
        let ext = if is_dir {
            None
        } else {
            Path::new(&name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
        };
        let rel_path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        items.push(DirEntryNode {
            name,
            rel_path,
            is_dir,
            size_bytes,
            is_hidden,
            ext,
        });
    }

    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| natural_cmp_ignore_case(&a.name, &b.name))
    });

    Ok(items)
}

/// 在项目内新建空白文件或空文件夹（禁止重名覆盖，严格校验根边界）
pub fn create_workspace_entry(
    root: &Path,
    parent_rel: &str,
    raw_name: &str,
    is_dir: bool,
) -> Result<PathBuf> {
    let name = validate_entry_name(raw_name)?;
    let parent = assert_inside_root(root, parent_rel)?;
    if !parent.is_dir() {
        bail!("父路径不是文件夹：{parent_rel}");
    }
    let target_rel = if parent_rel.trim().is_empty() {
        name.clone()
    } else {
        format!("{}/{name}", parent_rel.trim().trim_end_matches('/'))
    };
    let target = assert_inside_root(root, &target_rel)?;
    if target.exists() {
        bail!("目标已存在，不能重复创建：{name}");
    }
    if is_dir {
        fs::create_dir(&target)
            .with_context(|| format!("创建文件夹失败：{}", target.display()))?;
    } else {
        fs::File::create(&target)
            .with_context(|| format!("创建文件失败：{}", target.display()))?;
    }
    Ok(target)
}

/// 在项目同级目录内安全重命名文件或文件夹（禁止跨目录移动与覆盖已有同名项）
pub fn rename_workspace_entry(root: &Path, old_rel: &str, raw_new_name: &str) -> Result<PathBuf> {
    let new_name = validate_entry_name(raw_new_name)?;
    let old_abs = assert_inside_root(root, old_rel)?;
    if !old_abs.exists() {
        bail!("待重命名目标不存在：{old_rel}");
    }
    let canonical_root = fs::canonicalize(root)?;
    if old_abs == canonical_root {
        bail!("不允许重命名项目根目录本身");
    }
    let parent = old_abs
        .parent()
        .context("无法定位目标父目录")?;
    let new_abs = parent.join(&new_name);
    if !new_abs.starts_with(&canonical_root) {
        bail!("重命名目标越界");
    }
    if new_abs.exists() {
        // 允许仅修改大小写（如 readme.md -> README.md）
        let same_ci = old_abs
            .to_string_lossy()
            .eq_ignore_ascii_case(&new_abs.to_string_lossy());
        if !same_ci {
            bail!("同级已存在同名项：{new_name}");
        }
    }
    fs::rename(&old_abs, &new_abs).with_context(|| {
        format!(
            "重命名失败：{} -> {}",
            old_abs.display(),
            new_abs.display()
        )
    })?;
    Ok(new_abs)
}

/// 解析源码落点引用（支持 `src/lib.rs`、`src/lib.rs:42`、`src/lib.rs:42:5`、`src/lib.rs#L10`、`src/lib.rs#L10-L20`），
/// 严格校验目标位于 `project_root` 内部且真实存在文件；越界或外部链接直接返回 `None`。
pub fn parse_code_location_ref(raw: &str, project_root: &Path) -> Option<(String, Option<usize>)> {
    let mut text = raw.trim().trim_matches('`').trim();
    if text.is_empty()
        || text.starts_with("http://")
        || text.starts_with("https://")
        || text.starts_with("mailto:")
    {
        return None;
    }

    let mut line: Option<usize> = None;

    // 1. 解析 `#L10` / `#L10-L20`
    if let Some((path_part, frag)) = text.split_once('#') {
        text = path_part.trim();
        let frag_clean = frag.trim().trim_start_matches(['L', 'l']);
        let num_str: String = frag_clean
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(n) = num_str.parse::<usize>()
            && n > 0
        {
            line = Some(n);
        }
    }

    // 2. 解析末尾 `:42` 或 `:42:5`（避免误剥离 Windows 盘符 `C:\`）
    if line.is_none()
        && let Some((head, tail)) = text.rsplit_once(':')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit())
    {
        let mut candidate_path = head;
        let mut parsed_line = tail.parse::<usize>().ok();
        if let Some((head2, line_str)) = head.rsplit_once(':')
            && !line_str.is_empty()
            && line_str.chars().all(|c| c.is_ascii_digit())
            && !head2.is_empty()
        {
            candidate_path = head2;
            parsed_line = line_str.parse::<usize>().ok();
        }
        if !candidate_path.is_empty() && candidate_path.len() > 1 {
            text = candidate_path.trim();
            line = parsed_line.filter(|&n| n > 0);
        }
    }

    let rel_clean = text.replace('\\', "/");
    let rel_clean = rel_clean.trim_start_matches("./");
    if rel_clean.is_empty() {
        return None;
    }

    let abs = assert_inside_root(project_root, rel_clean).ok()?;
    if !abs.is_file() {
        return None;
    }
    let posix = to_rel_posix_path(project_root, &abs).ok()?;
    Some((posix, line))
}

/// 在系统文件管理器中直接打开目录（若目标为文件，则打开其父目录并高亮选中）
pub fn open_in_explorer(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("目标路径不存在：{}", path.display());
    }
    if !path.is_dir() {
        return reveal_in_explorer(path);
    }
    #[cfg(target_os = "windows")]
    {
        let clean = crate::model::normalize_project_path(&path.to_string_lossy());
        let mut cmd = Command::new("explorer.exe");
        cmd.arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn().context("打开系统资源管理器失败")?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("打开访达失败")?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("打开文件管理器失败")?;
        Ok(())
    }
}

/// 在系统文件管理器中打开父目录并高亮定位目标文件或文件夹
pub fn reveal_in_explorer(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("目标路径不存在：{}", path.display());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let clean = crate::model::normalize_project_path(&path.to_string_lossy());
        let mut cmd = Command::new("explorer.exe");
        // explorer /select,"<path>" 需要原始参数格式防止 Rust 自动转义破坏引号
        cmd.raw_arg(format!("/select,\"{clean}\""))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn().context("启动资源管理器失败")?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("在访达中定位失败")?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let dir = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        Command::new("xdg-open")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("启动文件管理器失败")?;
        Ok(())
    }
}

/// 解析用于在终端中打开的有效工作目录（若为文件则取其父目录）
pub fn resolve_terminal_dir(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        bail!("目标路径不存在：{}", path.display());
    }
    if path.is_dir() {
        return Ok(path.to_path_buf());
    }
    let parent = path.parent().context("无法解析目标文件的父目录")?;
    if !parent.is_dir() {
        bail!("父目录不存在或不可访问：{}", parent.display());
    }
    Ok(parent.to_path_buf())
}

/// 在系统终端中打开指定目录（若传入文件则自动在其所在目录打开）
pub fn open_in_terminal(path: &Path) -> Result<()> {
    let dir = resolve_terminal_dir(path)?;
    #[cfg(target_os = "windows")]
    {
        use std::io::ErrorKind;
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

        let clean = crate::model::normalize_project_path(&dir.to_string_lossy());

        // 优先使用 Windows Terminal，不可用时依次安全回退 pwsh / powershell / cmd
        match Command::new("wt.exe")
            .arg("-d")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => return Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(_) => {}
        }

        let fallbacks: &[(&str, &[&str])] = &[
            ("pwsh.exe", &["-NoExit"]),
            ("powershell.exe", &["-NoExit"]),
            ("cmd.exe", &[]),
        ];
        let mut last_err = None;
        for (prog, args) in fallbacks {
            let mut cmd = Command::new(prog);
            cmd.args(*args)
                .current_dir(&clean)
                .creation_flags(CREATE_NEW_CONSOLE)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            match cmd.spawn() {
                Ok(_) => return Ok(()),
                Err(err) => last_err = Some(err),
            }
        }
        bail!(
            "启动系统终端失败：{}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "未找到可用终端程序".to_string())
        )
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Terminal"])
            .arg(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("启动 macOS 终端失败")?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let candidates = ["x-terminal-emulator", "gnome-terminal", "konsole", "alacritty", "kitty"];
        for prog in candidates {
            if Command::new(prog)
                .current_dir(&dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        bail!("未找到可用的系统终端模拟器")
    }
}

/// 使用系统默认关联程序打开文件（供二进制或超大文件外部打开）
pub fn open_with_system_default(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("目标文件不存在：{}", path.display());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let clean = crate::model::normalize_project_path(&path.to_string_lossy());
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", &clean])
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn().context("调用系统默认程序打开失败")?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        bail!("当前平台暂未实现默认程序打开")
    }
}

fn is_hidden_entry(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("Thumbs.db")
}

/// 轻量自然名称排序（按数字片段数值比较，其余忽略大小写，如 `2-foo` 排在 `10-bar` 前面）
fn natural_cmp_ignore_case(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = String::new();
                while let Some(c) = ai.peek().copied() {
                    if c.is_ascii_digit() {
                        an.push(c);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = String::new();
                while let Some(c) = bi.peek().copied() {
                    if c.is_ascii_digit() {
                        bn.push(c);
                        bi.next();
                    } else {
                        break;
                    }
                }
                let av = an.parse::<u128>().unwrap_or(0);
                let bv = bn.parse::<u128>().unwrap_or(0);
                match av.cmp(&bv) {
                    Ordering::Equal => {}
                    ord => return ord,
                }
            }
            (Some(ac), Some(bc)) => {
                ai.next();
                bi.next();
                let ord = ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn blocks_path_traversal_and_drive_escape() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("src")).unwrap();

        assert!(assert_inside_root(tmp.path(), "../outside.txt").is_err());
        assert!(assert_inside_root(tmp.path(), "src/../../outside.txt").is_err());
        assert!(assert_inside_root(tmp.path(), r"C:\Windows\System32").is_err());
        assert!(assert_inside_root(tmp.path(), "src/main.rs").is_ok());
    }

    #[test]
    fn validates_windows_illegal_names_and_reserved_words() {
        assert!(validate_entry_name("").is_err());
        assert!(validate_entry_name("..").is_err());
        assert!(validate_entry_name("bad:name.txt").is_err());
        assert!(validate_entry_name("a/b").is_err());
        assert!(validate_entry_name("CON.txt").is_err());
        assert!(validate_entry_name("trailing.").is_err());
        assert_eq!(validate_entry_name("施工计划：测试.md").unwrap(), "施工计划：测试.md");
    }

    #[test]
    fn lists_single_layer_folders_first_with_natural_sort_and_hidden_toggle() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("10-ten")).unwrap();
        fs::create_dir_all(tmp.path().join("2-two")).unwrap();
        fs::create_dir_all(tmp.path().join(".hidden_dir")).unwrap();
        fs::write(tmp.path().join("b.rs"), "fn b(){}").unwrap();
        fs::write(tmp.path().join("a.rs"), "fn a(){}").unwrap();
        fs::write(tmp.path().join(".env"), "KEY=1").unwrap();

        let visible = list_directory(tmp.path(), "", false).unwrap();
        let names: Vec<&str> = visible.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["2-two", "10-ten", "a.rs", "b.rs"]);

        let with_hidden = list_directory(tmp.path(), "", true).unwrap();
        assert_eq!(with_hidden.len(), 6);
        assert!(with_hidden.iter().any(|n| n.name == ".hidden_dir" && n.is_hidden));
        assert!(with_hidden.iter().any(|n| n.name == ".env" && n.is_hidden));
    }

    #[test]
    fn creates_and_renames_entries_safely_with_conflict_detection() {
        let tmp = TempDir::new().unwrap();
        create_workspace_entry(tmp.path(), "", "docs", true).unwrap();
        create_workspace_entry(tmp.path(), "docs", "note.md", false).unwrap();
        // 重名创建必须拒绝
        assert!(create_workspace_entry(tmp.path(), "docs", "note.md", false).is_err());

        // 正常重命名
        rename_workspace_entry(tmp.path(), "docs/note.md", "plan.md").unwrap();
        assert!(tmp.path().join("docs").join("plan.md").is_file());
        assert!(!tmp.path().join("docs").join("note.md").exists());

        // 重命名为已存在同名文件必须拒绝
        create_workspace_entry(tmp.path(), "docs", "other.md", false).unwrap();
        assert!(rename_workspace_entry(tmp.path(), "docs/plan.md", "other.md").is_err());
    }

    #[test]
    fn parses_code_location_refs_with_line_numbers_and_blocks_escape() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src/ui")).unwrap();
        fs::write(root.join("src/ui/mod.rs"), "pub mod app;\n").unwrap();

        assert_eq!(
            parse_code_location_ref("src/ui/mod.rs", root),
            Some(("src/ui/mod.rs".to_string(), None))
        );
        assert_eq!(
            parse_code_location_ref("`src/ui/mod.rs:42`", root),
            Some(("src/ui/mod.rs".to_string(), Some(42)))
        );
        assert_eq!(
            parse_code_location_ref("src/ui/mod.rs:42:9", root),
            Some(("src/ui/mod.rs".to_string(), Some(42)))
        );
        assert_eq!(
            parse_code_location_ref("src/ui/mod.rs#L10-L25", root),
            Some(("src/ui/mod.rs".to_string(), Some(10)))
        );
        assert_eq!(parse_code_location_ref("../Cargo.toml:1", root), None);
        assert_eq!(parse_code_location_ref("https://example.com/a.rs", root), None);
        assert_eq!(parse_code_location_ref("src/ui/missing.rs:5", root), None);
    }

    #[test]
    fn resolves_terminal_dir_for_folder_and_file_and_rejects_missing() {
        let tmp = TempDir::new().unwrap();
        let sub = tmp.path().join("pkg");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("lib.rs");
        fs::write(&file, "pub fn hi() {}\n").unwrap();

        assert_eq!(resolve_terminal_dir(&sub).unwrap(), sub);
        assert_eq!(resolve_terminal_dir(&file).unwrap(), sub);
        assert!(resolve_terminal_dir(&tmp.path().join("does-not-exist")).is_err());
        assert!(open_in_explorer(&tmp.path().join("does-not-exist")).is_err());
    }
}
