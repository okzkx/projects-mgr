//! 纯 Rust 业务服务层：统一纯 JSON 契约，零界面框架（无 `tauri::`）耦合，同时支持主动事件推送与轻量状态指纹探针。

pub mod workspace;

pub use workspace::{
    AddProjectResultDto, BatchAddResultDto, BootstrapDto, ImportLegacyResultDto,
    RemoveProjectResultDto, ServiceEvent, ServiceEventListener, StateSignatureDto,
    WorkspaceService, WorkspaceSnapshotDto,
};
