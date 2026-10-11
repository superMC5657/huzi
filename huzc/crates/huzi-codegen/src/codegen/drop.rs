//! 作用域可析构类型:`DropKind`/`DroppableSlot` 定义。
//!
//! 旧注册/释放垫片(`register_droppable`/`emit_drop_current_scope`/
//! `realloc/alloc_vec_buffer`,`rc.rs` 的 retain/release/load/查询垫片)已随
//! 堆调用方迁移删除(零调用方):句柄生命周期只经 `heap` 五操作
//! (`acquire/alias/move/drop/exempt`)与堆自有创建/查询助手,类型定义留此供
//! `mod.rs` 字段与各调用方 `DropKind::Vec/Box` 标注使用。

use inkwell::types::BasicTypeEnum;
use inkwell::values::PointerValue;

/// Auto-drop target kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DropKind {
    Box,
    Vec,
    WeakBox,
}

/// Droppable slot registered in a scope.
#[derive(Clone, Copy)]
pub(crate) struct DroppableSlot<'ctx> {
    pub(crate) ptr: PointerValue<'ctx>,
    pub(crate) ty: BasicTypeEnum<'ctx>,
    pub(crate) kind: DropKind,
}
