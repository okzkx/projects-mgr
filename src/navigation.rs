//! 应用级统一导航路由与前进/后退历史栈（支持跨项目、三专题精准定位与 `Alt+←`/`Alt+→` 丝滑回跳）。

use serde::{Deserialize, Serialize};

use crate::model::{ActiveTopic, path_compare_key};
use crate::steps::{StepsSubTab, StepsWorkspaceData};

/// 最大导航历史容量（超限时淘汰最旧记录）
pub const MAX_NAV_HISTORY: usize = 100;

/// 应用级统一导航目标枚举
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationTarget {
    /// 全部项目总览指挥台（5.3.1 接管渲染）
    Overview,
    /// 切换项目并打开指定主专题
    ProjectTopic {
        project_path: String,
        topic: ActiveTopic,
    },
    /// 打开开发步骤路线图，定位大步骤、展开分段并可选短暂高亮小步
    StepSegment {
        project_path: String,
        step_id: u32,
        segment_id: Option<String>,
        highlight_task: Option<String>,
    },
    /// 在开发步骤内置阅读器中打开指定步骤/施工计划/笔记文档
    StepDoc {
        project_path: String,
        rel_path: String,
    },
    /// 打开开发步骤某个二级子页签（待修复 / 外置拓展 / 笔记库）
    StepRegistry {
        project_path: String,
        sub_tab: StepsSubTab,
    },
    /// 打开 Git 提交历史，并可选高亮提交哈希、按分支或单文件路径过滤
    GitCommit {
        project_path: String,
        oid: Option<String>,
        branch_filter: Option<String>,
        file_filter: Option<String>,
    },
    /// 打开 Git 本地变更并定位指定文件 Diff
    GitChangeFile {
        project_path: String,
        rel_path: String,
    },
    /// 打开文件专题并定位相对路径与可选 1-based 行号（支持主副分屏挂载）
    FileLocation {
        project_path: String,
        rel_path: String,
        line: Option<usize>,
        open_in_split: bool,
    },
}

impl NavigationTarget {
    /// 规范化比较键：用于防止连续压入完全相同的导航节点
    pub fn dedup_key(&self) -> String {
        match self {
            Self::Overview => "overview".to_string(),
            Self::ProjectTopic {
                project_path,
                topic,
            } => format!("topic|{}|{topic:?}", path_compare_key(project_path)),
            Self::StepSegment {
                project_path,
                step_id,
                segment_id,
                highlight_task,
            } => format!(
                "step|{}|{step_id}|{}|{}",
                path_compare_key(project_path),
                segment_id.as_deref().unwrap_or(""),
                highlight_task.as_deref().unwrap_or("")
            ),
            Self::StepDoc {
                project_path,
                rel_path,
            } => format!("stepdoc|{}|{rel_path}", path_compare_key(project_path)),
            Self::StepRegistry {
                project_path,
                sub_tab,
            } => format!("stepreg|{}|{sub_tab:?}", path_compare_key(project_path)),
            Self::GitCommit {
                project_path,
                oid,
                branch_filter,
                file_filter,
            } => format!(
                "gitcommit|{}|{}|{}|{}",
                path_compare_key(project_path),
                oid.as_deref().unwrap_or(""),
                branch_filter.as_deref().unwrap_or(""),
                file_filter.as_deref().unwrap_or("")
            ),
            Self::GitChangeFile {
                project_path,
                rel_path,
            } => format!("gitchange|{}|{rel_path}", path_compare_key(project_path)),
            Self::FileLocation {
                project_path,
                rel_path,
                line,
                open_in_split,
            } => format!(
                "file|{}|{rel_path}|{}|{open_in_split}",
                path_compare_key(project_path),
                line.unwrap_or(0)
            ),
        }
    }
}

/// 有界双向导航历史栈
#[derive(Debug, Clone)]
pub struct NavigationHistory {
    entries: Vec<NavigationTarget>,
    cursor: Option<usize>,
    capacity: usize,
}

impl Default for NavigationHistory {
    fn default() -> Self {
        Self::with_capacity(MAX_NAV_HISTORY)
    }
}

impl NavigationHistory {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            cursor: None,
            capacity: capacity.max(2),
        }
    }

    /// 压入新导航节点：若与当前节点相同则去重忽略；若此前执行过回退则截断前进历史
    pub fn push(&mut self, target: NavigationTarget) {
        if let Some(cur) = self.cursor {
            if let Some(current) = self.entries.get(cur)
                && current.dedup_key() == target.dedup_key()
            {
                return;
            }
            if cur + 1 < self.entries.len() {
                self.entries.truncate(cur + 1);
            }
        }
        self.entries.push(target);
        if self.entries.len() > self.capacity {
            let overflow = self.entries.len() - self.capacity;
            self.entries.drain(0..overflow);
        }
        self.cursor = Some(self.entries.len() - 1);
    }

    pub fn can_go_back(&self) -> bool {
        self.cursor.is_some_and(|idx| idx > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        self.cursor
            .is_some_and(|idx| idx + 1 < self.entries.len())
    }

    pub fn back(&mut self) -> Option<NavigationTarget> {
        let cur = self.cursor?;
        if cur == 0 {
            return None;
        }
        let next_idx = cur - 1;
        self.cursor = Some(next_idx);
        self.entries.get(next_idx).cloned()
    }

    pub fn forward(&mut self) -> Option<NavigationTarget> {
        let cur = self.cursor?;
        if cur + 1 >= self.entries.len() {
            return None;
        }
        let next_idx = cur + 1;
        self.cursor = Some(next_idx);
        self.entries.get(next_idx).cloned()
    }

    pub fn current(&self) -> Option<&NavigationTarget> {
        self.cursor.and_then(|idx| self.entries.get(idx))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 根据位于 `.agents/steps/` 下的相对路径，反推它在开发步骤看板中对应的步骤、分段或登记处定位目标
pub fn resolve_steps_target_from_rel_path(
    project_path: &str,
    rel_path: &str,
    steps_data: &StepsWorkspaceData,
) -> Option<NavigationTarget> {
    let norm = rel_path.replace('\\', "/");
    let sub = norm.strip_prefix(".agents/steps/")?;

    if sub.starts_with("待修复清单/") || sub.contains("待修复清单") {
        return Some(NavigationTarget::StepRegistry {
            project_path: project_path.to_string(),
            sub_tab: StepsSubTab::Fixes,
        });
    }
    if sub.starts_with("外置拓展需求/") || sub.contains("外置拓展需求") {
        return Some(NavigationTarget::StepRegistry {
            project_path: project_path.to_string(),
            sub_tab: StepsSubTab::Extensions,
        });
    }

    // 匹配 `N-步骤名/N.M-分段名/...` 或 `N-步骤名/...`
    let mut comps = sub.split('/');
    if let Some(first) = comps.next()
        && let Some(step) = steps_data.steps.iter().find(|s| s.dir_name == first)
    {
        if let Some(second) = comps.next()
            && let Some(seg) = step.segments.iter().find(|sg| sg.dir_name == second)
        {
            return Some(NavigationTarget::StepSegment {
                project_path: project_path.to_string(),
                step_id: step.id,
                segment_id: Some(seg.id.clone()),
                highlight_task: None,
            });
        }
        return Some(NavigationTarget::StepSegment {
            project_path: project_path.to_string(),
            step_id: step.id,
            segment_id: None,
            highlight_task: None,
        });
    }

    Some(NavigationTarget::ProjectTopic {
        project_path: project_path.to_string(),
        topic: ActiveTopic::Steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_consecutive_and_truncates_forward_after_back() {
        let mut hist = NavigationHistory::default();
        assert!(!hist.can_go_back());
        assert!(!hist.can_go_forward());

        let t1 = NavigationTarget::ProjectTopic {
            project_path: r"D:\RepoA".to_string(),
            topic: ActiveTopic::Steps,
        };
        let t1_dup = NavigationTarget::ProjectTopic {
            project_path: r"d:/repoa/".to_string(),
            topic: ActiveTopic::Steps,
        };
        let t2 = NavigationTarget::GitCommit {
            project_path: r"D:\RepoA".to_string(),
            oid: Some("abc1234".to_string()),
            branch_filter: None,
            file_filter: None,
        };
        let t3 = NavigationTarget::FileLocation {
            project_path: r"D:\RepoB".to_string(),
            rel_path: "src/lib.rs".to_string(),
            line: Some(42),
            open_in_split: false,
        };

        hist.push(t1.clone());
        hist.push(t1_dup);
        assert_eq!(hist.len(), 1, "连续等价路径/目标应去重");

        hist.push(t2.clone());
        hist.push(t3.clone());
        assert_eq!(hist.len(), 3);
        assert!(hist.can_go_back());
        assert!(!hist.can_go_forward());

        assert_eq!(hist.back(), Some(t2.clone()));
        assert!(hist.can_go_back());
        assert!(hist.can_go_forward());

        assert_eq!(hist.back(), Some(t1.clone()));
        assert!(!hist.can_go_back());
        assert_eq!(hist.forward(), Some(t2.clone()));

        // 回退后再压入新节点应清空原有前进历史 t3
        let t4 = NavigationTarget::Overview;
        hist.push(t4.clone());
        assert!(!hist.can_go_forward());
        assert_eq!(hist.len(), 3);
        assert_eq!(hist.current(), Some(&t4));
    }

    #[test]
    fn enforces_bounded_capacity() {
        let mut hist = NavigationHistory::with_capacity(3);
        for i in 1..=6_u32 {
            hist.push(NavigationTarget::StepSegment {
                project_path: r"D:\Repo".to_string(),
                step_id: i,
                segment_id: None,
                highlight_task: None,
            });
        }
        assert_eq!(hist.len(), 3);
        assert_eq!(
            hist.back(),
            Some(NavigationTarget::StepSegment {
                project_path: r"D:\Repo".to_string(),
                step_id: 5,
                segment_id: None,
                highlight_task: None,
            })
        );
    }
}
