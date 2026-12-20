//! Windows 平台编译期资源嵌入脚本：自动定位 Windows SDK 的 `rc.exe` 并将米黄色应用图标与版本信息链入可执行文件。

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/projects-mgr.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let rc_path = manifest_dir.join("assets").join("app.rc");
    if !rc_path.is_file() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=未找到 Windows SDK rc.exe，跳过应用图标资源嵌入");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let res_path = out_dir.join("projects_mgr_app.res");

    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    match status {
        Ok(st) if st.success() && res_path.is_file() => {
            println!("cargo:rustc-link-arg-bin=projects-mgr={}", res_path.display());
        }
        Ok(st) => {
            println!("cargo:warning=rc.exe 编译资源返回非零退出码: {st}");
        }
        Err(err) => {
            println!("cargo:warning=调用 rc.exe 失败: {err}");
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(output) = Command::new("where.exe").arg("rc.exe").output()
        && output.status.success()
    {
        let first = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if !first.is_empty() && Path::new(&first).is_file() {
            return Some(PathBuf::from(first));
        }
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    versions.pop()
}
