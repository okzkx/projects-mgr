//! 全局统一快捷键注册表（纯 Rust 唯一真源，零界面框架依赖）。

use serde::Serialize;

/// 单条全局快捷键元数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ShortcutEntry {
    pub id: &'static str,
    pub binding: &'static str,
    pub display_keys: &'static str,
    pub label: &'static str,
    pub category: &'static str,
}

/// 全局唯一快捷键注册表（禁止重复 `binding` 或重复 `id`）。
pub const SHORTCUT_REGISTRY: &[ShortcutEntry] = &[
    ShortcutEntry {
        id: "topic_overview",
        binding: "ctrl-4",
        display_keys: "Ctrl+4",
        label: "打开全部项目总览指挥台",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_steps",
        binding: "ctrl-1",
        display_keys: "Ctrl+1",
        label: "切换到开发步骤专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_git",
        binding: "ctrl-2",
        display_keys: "Ctrl+2",
        label: "切换到 Git 管理专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "topic_files",
        binding: "ctrl-3",
        display_keys: "Ctrl+3",
        label: "切换到文件管理与预览专题",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "nav_back",
        binding: "alt-left",
        display_keys: "Alt+←",
        label: "导航后退一步",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "nav_forward",
        binding: "alt-right",
        display_keys: "Alt+→",
        label: "导航前进一步",
        category: "导航与专题",
    },
    ShortcutEntry {
        id: "command_palette",
        binding: "ctrl-shift-p",
        display_keys: "Ctrl+Shift+P",
        label: "打开统一命令面板",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "cross_topic_search",
        binding: "ctrl-k",
        display_keys: "Ctrl+K",
        label: "打开跨专题聚合检索",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "quick_open",
        binding: "ctrl-p",
        display_keys: "Ctrl+P",
        label: "快速定位工程文件",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "content_search",
        binding: "ctrl-shift-f",
        display_keys: "Ctrl+Shift+F",
        label: "全工程全文搜索",
        category: "检索与命令",
    },
    ShortcutEntry {
        id: "find_in_file",
        binding: "ctrl-f",
        display_keys: "Ctrl+F",
        label: "在当前打开文件内查找",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "save_file",
        binding: "ctrl-s",
        display_keys: "Ctrl+S",
        label: "保存当前编辑文件",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "toggle_sidebar",
        binding: "ctrl-b",
        display_keys: "Ctrl+B",
        label: "展开 / 收起左侧项目栏",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "toggle_chat",
        binding: "ctrl-j",
        display_keys: "Ctrl+J",
        label: "展开 / 收起右侧 AI 对话抽屉",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "refresh_all",
        binding: "ctrl-r",
        display_keys: "Ctrl+R",
        label: "并发刷新全部监控项目",
        category: "编辑与工作区",
    },
    ShortcutEntry {
        id: "zoom_in",
        binding: "ctrl-=",
        display_keys: "Ctrl+=",
        label: "放大桌面界面缩放 (+10%)",
        category: "视图与缩放",
    },
    ShortcutEntry {
        id: "zoom_out",
        binding: "ctrl--",
        display_keys: "Ctrl+-",
        label: "缩小桌面界面缩放 (-10%)",
        category: "视图与缩放",
    },
    ShortcutEntry {
        id: "zoom_reset",
        binding: "ctrl-0",
        display_keys: "Ctrl+0",
        label: "重置桌面界面缩放到 100%",
        category: "视图与缩放",
    },
    ShortcutEntry {
        id: "open_settings",
        binding: "ctrl-,",
        display_keys: "Ctrl+,",
        label: "打开统一设置面板",
        category: "帮助与系统",
    },
    ShortcutEntry {
        id: "shortcuts_help",
        binding: "ctrl-/",
        display_keys: "Ctrl+/",
        label: "打开 / 关闭快捷键速查表",
        category: "帮助与系统",
    },
    ShortcutEntry {
        id: "quit_app",
        binding: "ctrl-q",
        display_keys: "Ctrl+Q",
        label: "安全退出工作台",
        category: "帮助与系统",
    },
];

/// 按动作 ID 查询统一展示键位文本，供命令面板与按钮同源引用。
pub fn shortcut_hint(id: &str) -> Option<&'static str> {
    SHORTCUT_REGISTRY
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.display_keys)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn shortcut_registry_has_no_duplicate_ids_or_conflicting_keybindings() {
        let mut seen_ids = HashSet::new();
        let mut seen_bindings = HashSet::new();
        for entry in SHORTCUT_REGISTRY {
            assert!(
                seen_ids.insert(entry.id),
                "duplicate shortcut id: {}",
                entry.id
            );
            assert!(
                seen_bindings.insert(entry.binding.to_ascii_lowercase()),
                "conflicting keybinding: {}",
                entry.binding
            );
            assert!(!entry.display_keys.is_empty());
            assert!(!entry.label.is_empty());
        }
        assert_eq!(shortcut_hint("topic_overview"), Some("Ctrl+4"));
        assert_eq!(shortcut_hint("zoom_reset"), Some("Ctrl+0"));
        assert_eq!(shortcut_hint("zoom_in"), Some("Ctrl+="));
        assert_eq!(shortcut_hint("toggle_chat"), Some("Ctrl+J"));
        assert_eq!(shortcut_hint("open_settings"), Some("Ctrl+,"));
        assert_eq!(shortcut_hint("shortcuts_help"), Some("Ctrl+/"));
    }
}
