//! 兼容垫片(已退役):泛型 lowering 已收敛至 `super::lower` 私有实现。
//!
//! 本模块不再重导出 `mangle`/`subst`;调用方经 `lower(program, modules)`
//! 单一入口进入降低,需修饰名时经 `super::lower::mangle_name`
//! (见 `struct_value_guard`、`types`),不再经由本垫片。
