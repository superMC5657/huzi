//! 兼容垫片:泛型 lowering 已收敛至 `super::lower` 私有实现。
//!
//! 保留 `mangle_name` 既有路径,供降低管线之外的内部调用方
//! (`struct_value_guard`、`types`)使用;其余泛型逻辑请经由
//! `lower::lower` 统一入口,不再由此进入。

pub(super) use super::lower::mangle_name;
