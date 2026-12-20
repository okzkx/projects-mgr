//! 命令行参数解析（1.1.1 占位实现，1.3.2 扩展目录直达与专题定位参数）。

use std::path::PathBuf;

use crate::model::ActiveTopic;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOptions {
    pub show_version: bool,
    pub self_check: bool,
    pub target_dir: Option<PathBuf>,
    pub initial_topic: Option<ActiveTopic>,
    pub state_dir: Option<PathBuf>,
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
            match items[idx].as_str() {
                "--version" | "-V" => opts.show_version = true,
                "--self-check" => opts.self_check = true,
                "--topic" => {
                    if let Some(val) = items.get(idx + 1) {
                        opts.initial_topic = ActiveTopic::from_cli_arg(val);
                        idx += 1;
                    }
                }
                "--state-dir" => {
                    if let Some(val) = items.get(idx + 1) {
                        opts.state_dir = Some(PathBuf::from(val));
                        idx += 1;
                    }
                }
                other if !other.starts_with('-') && opts.target_dir.is_none() => {
                    opts.target_dir = Some(PathBuf::from(other));
                }
                _ => {}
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
}
