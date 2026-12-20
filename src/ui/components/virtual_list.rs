//! 基于 GPUI `uniform_list` 的轻量虚拟滚动列表封装，用于大项目清册、目录树与提交历史等长列表零卡顿渲染。

use std::ops::Range;

use gpui::{AnyElement, Context, ElementId, IntoElement, Window, prelude::*, uniform_list};

/// 构建一个占满父级剩余空间的虚拟滚动列表容器（每行需保持等高以保证滚动定位精确）
pub fn virtual_list<V, R, F>(
    id: impl Into<ElementId>,
    item_count: usize,
    cx: &mut Context<V>,
    render_range: F,
) -> AnyElement
where
    V: 'static,
    R: IntoElement,
    F: 'static + Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>,
{
    uniform_list(id, item_count, cx.processor(render_range))
        .size_full()
        .into_any_element()
}
