//! 命令行参数解析：支持传入本地目录直接定位打开、指定初始专题与隔离状态目录。

use std::path::PathBuf;

use crate::model::{ActiveTopic, normalize_project_path};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOptions {
    pub show_version: bool,
    pub self_check: bool,
    pub target_dir: Option<PathBuf>,
    pub initial_topic: Option<ActiveTopic>,
    pub state_dir: Option<PathBuf>,
    pub open_file: Option<String>,
    pub search_query: Option<String>,
    pub git_tab: Option<String>,
    pub steps_tab: Option<String>,
    pub overview: bool,
    pub open_chat: bool,
    pub open_settings: Option<String>,
}

impl CliOptions {
    pub fn parse_from<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let items: Vec<String> = args.into_iter().map(Into::into).collect();
        let mut opts = Self::default();
        let mut idx = 1;
        while idx < items.len() {
            let arg = items[idx].as_str();
            if arg == "--version" || arg == "-V" {
                opts.show_version = true;
            } else if arg == "--self-check" {
                opts.self_check = true;
            } else if arg == "--overview" {
                opts.overview = true;
            } else if arg == "--open-chat" {
                opts.open_chat = true;
            } else if arg == "--open-settings" {
                if let Some(val) = items.get(idx + 1)
                    && !val.starts_with('-')
                {
                    opts.open_settings = Some(val.trim().to_string());
                    idx += 1;
                } else {
                    opts.open_settings = Some("ai".to_string());
                }
            } else if let Some(val) = arg.strip_prefix("--open-settings=") {
                let clean = val.trim().to_string();
                opts.open_settings = Some(if clean.is_empty() {
                    "ai".to_string()
                } else {
                    clean
                });
            } else if arg == "--topic" {
                if let Some(val) = items.get(idx + 1) {
                    opts.initial_topic = ActiveTopic::from_cli_arg(val);
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--topic=") {
                opts.initial_topic = ActiveTopic::from_cli_arg(val);
            } else if arg == "--state-dir" {
                if let Some(val) = items.get(idx + 1) {
                    let norm = normalize_project_path(val);
                    if !norm.is_empty() {
                        opts.state_dir = Some(PathBuf::from(norm));
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--state-dir=") {
                let norm = normalize_project_path(val);
                if !norm.is_empty() {
                    opts.state_dir = Some(PathBuf::from(norm));
                }
            } else if arg == "--open-file" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().trim_matches('"').replace('\\', "/");
                    if !clean.is_empty() {
                        opts.open_file = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--open-file=") {
                let clean = val.trim().trim_matches('"').replace('\\', "/");
                if !clean.is_empty() {
                    opts.open_file = Some(clean);
                }
            } else if arg == "--search" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.search_query = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--search=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.search_query = Some(clean);
                }
            } else if arg == "--git-tab" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.git_tab = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--git-tab=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.git_tab = Some(clean);
                }
            } else if arg == "--steps-tab" {
                if let Some(val) = items.get(idx + 1) {
                    let clean = val.trim().to_string();
                    if !clean.is_empty() {
                        opts.steps_tab = Some(clean);
                    }
                    idx += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--steps-tab=") {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    opts.steps_tab = Some(clean);
                }
            } else if !arg.starts_with('-') && opts.target_dir.is_none() {
                let norm = normalize_project_path(arg);
                if !norm.is_empty() {
                    opts.target_dir = Some(PathBuf::from(norm));
                }
            }
            idx += 1;
        }
        opts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_self_check_and_version_flags() {
        let opts = CliOptions::parse_from(["projects-mgr", "--self-check", "--version"]);
        assert!(opts.self_check);
        assert!(opts.show_version);
    }

    #[test]
    fn parses_target_dir_with_spaces_topic_and_state_dir() {
        let opts = CliOptions::parse_from([
            "projects-mgr",
            r#"D:\My Projects\demo repo\"#,
            "--topic",
            "git",
            "--state-dir=C:/Temp/pm_state/",
            "--unknown-flag",
        ]);
        assert_eq!(
            opts.target_dir,
            Some(PathBuf::from(r"D:\My Projects\demo repo"))
        );
        assert_eq!(opts.initial_topic, Some(ActiveTopic::Git));
        assert_eq!(opts.state_dir, Some(PathBuf::from(r"C:\Temp\pm_state")));
    }

    #[test]
    fn ignores_invalid_topic_gracefully() {
        let opts = CliOptions::parse_from(["projects-mgr", "--topic=nonexistent"]);
        assert_eq!(opts.initial_topic, None);
    }

    #[test]
    fn parses_open_file_option() {
        let opts = CliOptions::parse_from([
            "projects-mgr",
            "--topic",
            "files",
            "--open-file",
            r"src\ui\theme.rs",
            "--search",
            "ThemePalette",
        ]);
        assert_eq!(opts.initial_topic, Some(ActiveTopic::Files));
        assert_eq!(opts.open_file.as_deref(), Some("src/ui/theme.rs"));
        assert_eq!(opts.search_query.as_deref(), Some("ThemePalette"));
    }
}
