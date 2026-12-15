//! 作用域可析构类型:`DropKind`/`DroppableSlot` 定义。
//!
//! 句柄生命周期只经 `heap` 五操作(`acquire/alias/move/drop/exempt`)与
//! 堆自有创建/查询助手管理，类型定义留此供 `mod.rs` 与各调用方使用。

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
