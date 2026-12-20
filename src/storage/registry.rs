//! 多项目清册存储引擎：管理项目增删、规范化去重、撤销恢复、置顶与原子落盘。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::Utc;

use crate::model::{
    ProjectEntry, RegistryState, RemovedProjectSnapshot, normalize_project_path, path_compare_key,
    project_name_from_path,
};
use crate::storage::atomic::{atomic_write_json, read_json_with_recovery};
use crate::storage::resolve_app_data_dir;

pub const STATE_FILE_NAME: &str = "state.json";

/// 多项目清册仓库（所有写入仅限应用独立数据目录）
#[derive(Debug, Clone)]
pub struct ProjectStore {
    data_dir: PathBuf,
    state_file: PathBuf,
    state: RegistryState,
}

impl ProjectStore {
    /// 打开默认应用数据目录（`%LOCALAPPDATA%\projects-mgr\state.json`）
    pub fn open_default() -> Result<Self> {
        let dir = resolve_app_data_dir(None)?;
        Self::open_in_dir(dir)
    }

    /// 打开指定数据目录（支持 `--state-dir` 与单测临时目录隔离）
    pub fn open_in_dir(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("创建项目清册数据目录失败: {}", data_dir.display()))?;
        let state_file = data_dir.join(STATE_FILE_NAME);
        let mut state: RegistryState = read_json_with_recovery(&state_file);
        deduplicate_state_in_place(&mut state);
        Ok(Self {
            data_dir,
            state_file,
            state,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn state_file(&self) -> &Path {
        &self.state_file
    }

    pub fn projects(&self) -> &[ProjectEntry] {
        &self.state.projects
    }

    pub fn last_project(&self) -> Option<&str> {
        self.state.last_project.as_deref()
    }

    pub fn existing_keys(&self) -> HashSet<String> {
        self.state
            .projects
            .iter()
            .map(|p| path_compare_key(&p.path))
            .collect()
    }

    pub fn find_by_path(&self, raw_path: &str) -> Option<&ProjectEntry> {
        let key = path_compare_key(raw_path);
        self.state
            .projects
            .iter()
            .find(|p| path_compare_key(&p.path) == key)
    }

    /// 原子保存当前清册到磁盘
    pub fn save(&self) -> Result<()> {
        atomic_write_json(&self.state_file, &self.state)
    }

    /// 添加单个本地目录（校验目录真实存在、规范化去重、立即落盘），返回 `(项目条目, 是否为新加入)`
    pub fn add_project(&mut self, raw_path: &str) -> Result<(ProjectEntry, bool)> {
        let normalized = normalize_project_path(raw_path);
        if normalized.is_empty() {
            bail!("项目路径不能为空");
        }
        let target = Path::new(&normalized);
        if !target.exists() {
            bail!("目录不存在：{normalized}");
        }
        if !target.is_dir() {
            bail!("目标不是文件夹：{normalized}");
        }

        let key = path_compare_key(&normalized);
        let now = Utc::now().timestamp_millis();
        if let Some(existing) = self
            .state
            .projects
            .iter_mut()
            .find(|p| path_compare_key(&p.path) == key)
        {
            existing.last_opened = now;
            let cloned = existing.clone();
            self.save()?;
            return Ok((cloned, false));
        }

        let entry = ProjectEntry {
            name: project_name_from_path(&normalized),
            path: normalized,
            pinned: false,
            added_at: now,
            last_opened: now,
            note: None,
        };
        self.state.projects.push(entry.clone());
        self.save()?;
        Ok((entry, true))
    }

    /// 按自定义字段批量导入/合并（用于旧插件导入与批量扫描加入），返回新加入条数
    pub fn upsert_entries(&mut self, entries: Vec<ProjectEntry>) -> Result<usize> {
        let mut added = 0usize;
        let now = Utc::now().timestamp_millis();

        for mut incoming in entries {
            incoming.path = normalize_project_path(&incoming.path);
            if incoming.path.is_empty() {
                continue;
            }
            if incoming.name.trim().is_empty() {
                incoming.name = project_name_from_path(&incoming.path);
            }
            if incoming.added_at == 0 {
                incoming.added_at = now;
            }
            if incoming.last_opened == 0 {
                incoming.last_opened = incoming.added_at;
            }

            let key = path_compare_key(&incoming.path);
            if let Some(existing) = self
                .state
                .projects
                .iter_mut()
                .find(|p| path_compare_key(&p.path) == key)
            {
                existing.pinned |= incoming.pinned;
                existing.last_opened = existing.last_opened.max(incoming.last_opened);
                if existing.note.is_none() && incoming.note.is_some() {
                    existing.note = incoming.note;
                }
            } else {
                self.state.projects.push(incoming);
                added += 1;
            }
        }

        self.save()?;
        Ok(added)
    }

    /// 移除项目并返回撤销快照（绝不删除磁盘上的实际项目文件夹）
    pub fn remove_project(&mut self, raw_path: &str) -> Result<Option<RemovedProjectSnapshot>> {
        let key = path_compare_key(raw_path);
        let Some(idx) = self
            .state
            .projects
            .iter()
            .position(|p| path_compare_key(&p.path) == key)
        else {
            return Ok(None);
        };

        let entry = self.state.projects.remove(idx);
        let was_selected = self
            .state
            .last_project
            .as_deref()
            .is_some_and(|p| path_compare_key(p) == key);
        if was_selected {
            self.state.last_project = self.state.projects.first().map(|p| p.path.clone());
        }
        self.save()?;

        Ok(Some(RemovedProjectSnapshot {
            entry,
            original_index: idx,
            was_selected,
        }))
    }

    /// 撤销刚移除的项目，恢复原列表位置、置顶状态与选中记录
    pub fn undo_remove(&mut self, snapshot: RemovedProjectSnapshot) -> Result<bool> {
        let key = path_compare_key(&snapshot.entry.path);
        if self
            .state
            .projects
            .iter()
            .any(|p| path_compare_key(&p.path) == key)
        {
            return Ok(false);
        }

        let insert_idx = snapshot.original_index.min(self.state.projects.len());
        let path = snapshot.entry.path.clone();
        self.state.projects.insert(insert_idx, snapshot.entry);
        if snapshot.was_selected {
            self.state.last_project = Some(path);
        }
        self.save()?;
        Ok(true)
    }

    /// 切换项目置顶状态
    pub fn toggle_pin(&mut self, raw_path: &str) -> Result<Option<bool>> {
        let key = path_compare_key(raw_path);
        let Some(item) = self
            .state
            .projects
            .iter_mut()
            .find(|p| path_compare_key(&p.path) == key)
        else {
            return Ok(None);
        };
        item.pinned = !item.pinned;
        let pinned = item.pinned;
        self.save()?;
        Ok(Some(pinned))
    }

    /// 更新最近打开时间并设为上次选中项目
    pub fn touch_last_opened(&mut self, raw_path: &str) -> Result<bool> {
        let key = path_compare_key(raw_path);
        let Some(item) = self
            .state
            .projects
            .iter_mut()
            .find(|p| path_compare_key(&p.path) == key)
        else {
            return Ok(false);
        };
        item.last_opened = Utc::now().timestamp_millis();
        self.state.last_project = Some(item.path.clone());
        self.save()?;
        Ok(true)
    }

    /// 设置或清空项目备注
    pub fn update_note(&mut self, raw_path: &str, note: Option<String>) -> Result<bool> {
        let key = path_compare_key(raw_path);
        let Some(item) = self
            .state
            .projects
            .iter_mut()
            .find(|p| path_compare_key(&p.path) == key)
        else {
            return Ok(false);
        };
        item.note = note.and_then(|s| {
            let t = s.trim().to_string();
            (!t.is_empty()).then_some(t)
        });
        self.save()?;
        Ok(true)
    }

    pub fn set_last_project(&mut self, raw_path: Option<&str>) -> Result<()> {
        self.state.last_project = raw_path
            .map(normalize_project_path)
            .filter(|s| !s.is_empty());
        self.save()
    }
}

fn deduplicate_state_in_place(state: &mut RegistryState) {
    let mut seen = HashSet::new();
    let mut cleaned = Vec::with_capacity(state.projects.len());
    for mut item in state.projects.drain(..) {
        item.path = normalize_project_path(&item.path);
        if item.path.is_empty() {
            continue;
        }
        if item.name.trim().is_empty() {
            item.name = project_name_from_path(&item.path);
        }
        let key = path_compare_key(&item.path);
        if seen.insert(key) {
            cleaned.push(item);
        }
    }
    state.projects = cleaned;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn atomic_save_reload_and_dedup_works() {
        let state_tmp = TempDir::new().expect("创建临时状态目录失败");
        let proj_tmp = TempDir::new().expect("创建临时项目目录失败");
        let proj_a = proj_tmp.path().join("DemoApp");
        std::fs::create_dir_all(&proj_a).expect("创建测试目录失败");

        let mut store = ProjectStore::open_in_dir(state_tmp.path().to_path_buf()).expect("打开失败");
        let (entry1, is_new1) = store
            .add_project(&proj_a.to_string_lossy())
            .expect("添加失败");
        assert!(is_new1);
        assert_eq!(entry1.name, "DemoApp");

        // 大小写变化 + 末尾斜杠应识别为同一项目并去重
        let dup_path = format!("{}/", proj_a.to_string_lossy().to_lowercase());
        let (_, is_new2) = store.add_project(&dup_path).expect("重复添加不应报错");
        assert!(!is_new2);
        assert_eq!(store.projects().len(), 1);

        // 重启读回保持一致
        let reloaded = ProjectStore::open_in_dir(state_tmp.path().to_path_buf()).expect("重读失败");
        assert_eq!(reloaded.projects().len(), 1);
        assert_eq!(reloaded.projects()[0].path, entry1.path);
    }

    #[test]
    fn corrupt_state_recovers_from_backup() {
        let state_tmp = TempDir::new().expect("创建临时状态目录失败");
        let proj_tmp = TempDir::new().expect("创建临时项目目录失败");
        let p1 = proj_tmp.path().join("ProjOne");
        let p2 = proj_tmp.path().join("ProjTwo");
        std::fs::create_dir_all(&p1).unwrap();
        std::fs::create_dir_all(&p2).unwrap();

        let mut store = ProjectStore::open_in_dir(state_tmp.path().to_path_buf()).unwrap();
        store.add_project(&p1.to_string_lossy()).unwrap();
        // 第二次写入会生成含 ProjOne 的 .bak 备份
        store.add_project(&p2.to_string_lossy()).unwrap();

        // 人为破坏主文件
        std::fs::write(store.state_file(), "{broken json!!!").unwrap();

        let recovered = ProjectStore::open_in_dir(state_tmp.path().to_path_buf()).unwrap();
        assert_eq!(recovered.projects().len(), 1);
        assert_eq!(recovered.projects()[0].name, "ProjOne");
    }

    #[test]
    fn remove_and_undo_restores_index_and_pin() {
        let state_tmp = TempDir::new().unwrap();
        let proj_tmp = TempDir::new().unwrap();
        let p1 = proj_tmp.path().join("First");
        let p2 = proj_tmp.path().join("Second");
        let p3 = proj_tmp.path().join("Third");
        std::fs::create_dir_all(&p1).unwrap();
        std::fs::create_dir_all(&p2).unwrap();
        std::fs::create_dir_all(&p3).unwrap();

        let mut store = ProjectStore::open_in_dir(state_tmp.path().to_path_buf()).unwrap();
        store.add_project(&p1.to_string_lossy()).unwrap();
        store.add_project(&p2.to_string_lossy()).unwrap();
        store.add_project(&p3.to_string_lossy()).unwrap();
        store.toggle_pin(&p2.to_string_lossy()).unwrap();
        store.touch_last_opened(&p2.to_string_lossy()).unwrap();

        let snap = store
            .remove_project(&p2.to_string_lossy())
            .unwrap()
            .expect("应当返回撤销快照");
        assert_eq!(store.projects().len(), 2);
        assert!(snap.was_selected);
        assert_eq!(snap.original_index, 1);

        let restored = store.undo_remove(snap).unwrap();
        assert!(restored);
        assert_eq!(store.projects().len(), 3);
        assert_eq!(store.projects()[1].name, "Second");
        assert!(store.projects()[1].pinned);
        assert_eq!(
            store.last_project().map(path_compare_key),
            Some(path_compare_key(&p2.to_string_lossy()))
        );
    }
}
