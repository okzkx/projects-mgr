//! 8 色高对比多分支拓扑车道排布算法（参考 Fork / agy-projects 地铁线路风格，针对米黄色背景校色）。

use std::collections::{HashMap, HashSet};

use crate::git::history::{CommitSummary, RefKind};

/// 适配温润米黄色羊皮纸背景的 8 色高对比分支车道色板（索引 0 固定为当前 HEAD 主锚轨）
pub const LANE_COLORS_WARM: [u32; 8] = [
    0xB5651D, // 0: 暖琥珀（HEAD 主轨）
    0xB84A4A, // 1: 砖红（特性分支）
    0x2D7D5B, // 2: 森绿
    0x2E6DA4, // 3: 钴蓝
    0x7A4FA0, // 4: 梅紫
    0x1E8085, // 5: 深青
    0x8C6D1F, // 6: 橄榄金
    0xA83B74, // 7: 莓红
];

const MAX_SOFT_LANES: usize = 7;

/// 单行中的一条上半段或下半段车道连线
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdge {
    pub from_lane: usize,
    pub to_lane: usize,
    pub color_idx: usize,
    pub dashed: bool,
}

/// 单个提交行对应的完整分支图布局描述
#[derive(Debug, Clone)]
pub struct GraphRowLayout {
    pub commit: CommitSummary,
    pub lane: usize,
    pub color_idx: usize,
    pub is_merge: bool,
    pub is_head: bool,
    pub is_head_ancestor: bool,
    pub is_root: bool,
    pub lanes_count: usize,
    pub top_edges: Vec<GraphEdge>,
    pub bottom_edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone)]
struct LaneSlot {
    expected_hash: String,
    color_idx: usize,
    dashed: bool,
}

/// 按拓扑序为提交列表计算每行所在车道、上下半段连线与 `HEAD` 祖先标记。
pub fn build_commit_graph(
    commits: Vec<CommitSummary>,
    head_hash: Option<&str>,
) -> Vec<GraphRowLayout> {
    if commits.is_empty() {
        return Vec::new();
    }

    let resolved_head = resolve_head_hash(&commits, head_hash);
    let head_ancestors = compute_head_ancestors(&commits, resolved_head.as_deref());

    let mut rows = Vec::with_capacity(commits.len());
    let mut active_lanes: Vec<Option<LaneSlot>> = Vec::new();
    let mut next_side_color: usize = 1;

    let mut alloc_color = |prefer_head: bool| -> usize {
        if prefer_head {
            return 0;
        }
        let pool = LANE_COLORS_WARM.len() - 1;
        let idx = 1 + ((next_side_color - 1) % pool);
        next_side_color += 1;
        idx
    };

    for commit in commits {
        let is_head = resolved_head
            .as_deref()
            .is_some_and(|h| h == commit.hash)
            || commit
                .refs
                .iter()
                .any(|r| r.is_current || r.kind == RefKind::Head);
        let is_head_ancestor = head_ancestors
            .as_ref()
            .is_none_or(|set| set.contains(&commit.hash));

        let mut top_edges = Vec::new();
        let mut bottom_edges = Vec::new();

        // 1. 找出所有等待当前提交的车道
        let mut matching_indices = Vec::new();
        for (i, slot) in active_lanes.iter().enumerate() {
            if slot.as_ref().is_some_and(|s| s.expected_hash == commit.hash) {
                matching_indices.push(i);
            }
        }

        let (commit_lane, commit_color_idx) = if !matching_indices.is_empty() {
            let head_match = if is_head {
                matching_indices.iter().copied().find(|&idx| {
                    active_lanes[idx]
                        .as_ref()
                        .is_some_and(|s| s.color_idx == 0)
                })
            } else {
                None
            };
            let lane = head_match.unwrap_or(matching_indices[0]);
            let color = if is_head {
                0
            } else {
                active_lanes[lane]
                    .as_ref()
                    .map(|s| s.color_idx)
                    .unwrap_or(0)
            };
            (lane, color)
        } else {
            let lane = find_empty_lane(&active_lanes);
            let color = alloc_color(is_head);
            if lane == active_lanes.len() {
                active_lanes.push(None);
            }
            (lane, color)
        };

        // 2. 上半段连线：直通轨道与汇聚至当前提交节点的弯折轨道
        for (i, slot_opt) in active_lanes.iter().enumerate() {
            let Some(slot) = slot_opt else { continue };
            if slot.expected_hash == commit.hash {
                top_edges.push(GraphEdge {
                    from_lane: i,
                    to_lane: commit_lane,
                    color_idx: slot.color_idx,
                    dashed: slot.dashed,
                });
            } else {
                top_edges.push(GraphEdge {
                    from_lane: i,
                    to_lane: i,
                    color_idx: slot.color_idx,
                    dashed: slot.dashed,
                });
            }
        }

        // 3. 构造下一行车道状态并绘制未受影响的直通下半段连线
        let mut next_lanes = active_lanes.clone();
        for &idx in &matching_indices {
            next_lanes[idx] = None;
        }
        for (i, slot_opt) in next_lanes.iter().enumerate() {
            let Some(slot) = slot_opt else { continue };
            bottom_edges.push(GraphEdge {
                from_lane: i,
                to_lane: i,
                color_idx: slot.color_idx,
                dashed: slot.dashed,
            });
        }

        // 4. 连接当前提交的所有父提交（第一父保持直线，合并次父平滑分出支路或汇入已有轨道）
        for (p_idx, parent_hash) in commit.parents.iter().enumerate() {
            let existing_idx = next_lanes
                .iter()
                .position(|s| s.as_ref().is_some_and(|sl| sl.expected_hash == *parent_hash));

            if p_idx == 0 {
                if let Some(ex) = existing_idx
                    && commit_lane >= MAX_SOFT_LANES
                {
                    bottom_edges.push(GraphEdge {
                        from_lane: commit_lane,
                        to_lane: ex,
                        color_idx: commit_color_idx,
                        dashed: false,
                    });
                    continue;
                }
                if commit_lane >= next_lanes.len() {
                    next_lanes.resize(commit_lane + 1, None);
                }
                next_lanes[commit_lane] = Some(LaneSlot {
                    expected_hash: parent_hash.clone(),
                    color_idx: commit_color_idx,
                    dashed: false,
                });
                bottom_edges.push(GraphEdge {
                    from_lane: commit_lane,
                    to_lane: commit_lane,
                    color_idx: commit_color_idx,
                    dashed: false,
                });
                continue;
            }

            if let Some(ex) = existing_idx {
                let col = next_lanes[ex]
                    .as_ref()
                    .map(|s| s.color_idx)
                    .unwrap_or(commit_color_idx);
                bottom_edges.push(GraphEdge {
                    from_lane: commit_lane,
                    to_lane: ex,
                    color_idx: col,
                    dashed: false,
                });
                continue;
            }

            let target_lane = find_empty_lane(&next_lanes);
            let branch_color = alloc_color(false);
            let slot = LaneSlot {
                expected_hash: parent_hash.clone(),
                color_idx: branch_color,
                dashed: false,
            };
            if target_lane == next_lanes.len() {
                next_lanes.push(Some(slot));
            } else {
                next_lanes[target_lane] = Some(slot);
            }
            bottom_edges.push(GraphEdge {
                from_lane: commit_lane,
                to_lane: target_lane,
                color_idx: branch_color,
                dashed: false,
            });
        }

        let max_lane_used = commit_lane
            .max(active_lanes.len().saturating_sub(1))
            .max(next_lanes.len().saturating_sub(1));

        let is_merge = commit.parents.len() > 1;
        let is_root = commit.parents.is_empty();

        rows.push(GraphRowLayout {
            commit,
            lane: commit_lane,
            color_idx: commit_color_idx,
            is_merge,
            is_head,
            is_head_ancestor,
            is_root,
            lanes_count: (max_lane_used + 1).min(9),
            top_edges,
            bottom_edges,
        });

        trim_trailing_nones(&mut next_lanes);
        active_lanes = next_lanes;
    }

    rows
}

fn resolve_head_hash(commits: &[CommitSummary], head_hash: Option<&str>) -> Option<String> {
    if let Some(h) = head_hash {
        if let Some(exact) = commits.iter().find(|c| c.hash == h) {
            return Some(exact.hash.clone());
        }
        if h.len() >= 4
            && let Some(pref) = commits
                .iter()
                .find(|c| c.hash.starts_with(h) || c.short_hash == h)
        {
            return Some(pref.hash.clone());
        }
    }
    commits
        .iter()
        .find(|c| {
            c.refs
                .iter()
                .any(|r| r.is_current || r.kind == RefKind::Head)
        })
        .map(|c| c.hash.clone())
}

fn compute_head_ancestors(
    commits: &[CommitSummary],
    head_hash: Option<&str>,
) -> Option<HashSet<String>> {
    let head = head_hash?;
    let by_hash: HashMap<&str, &CommitSummary> =
        commits.iter().map(|c| (c.hash.as_str(), c)).collect();
    let mut visited = HashSet::new();
    let mut stack = vec![head.to_string()];
    while let Some(cur) = stack.pop() {
        if !visited.insert(cur.clone()) {
            continue;
        }
        if let Some(node) = by_hash.get(cur.as_str()) {
            for p in &node.parents {
                if !visited.contains(p) {
                    stack.push(p.clone());
                }
            }
        }
    }
    Some(visited)
}

fn find_empty_lane(lanes: &[Option<LaneSlot>]) -> usize {
    lanes
        .iter()
        .position(|s| s.is_none())
        .unwrap_or(lanes.len())
}

fn trim_trailing_nones(lanes: &mut Vec<Option<LaneSlot>>) {
    while lanes.last().is_some_and(|s| s.is_none()) {
        lanes.pop();
    }
}
