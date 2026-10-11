//! Scope-drop shims (lane ica-1): slot/box/vec/weak bodies moved to
//! `heap/scope.rs` (private, only `drop_scope`/`exempt_return` expose them);
//! register/current/all/alloc/realloc delegate across the heap seam. Types stay
//! here for compat (`mod.rs` field + out-of-scope `DropKind::Vec/Box` uses).

use super::CodeGen;
use huzi_error::Result;
use inkwell::types::BasicTypeEnum;
use inkwell::values::{IntValue, PointerValue};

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

impl<'ctx> CodeGen<'ctx> {
    /// Register in current scope (via `acquire_handle`; same `ptr, ty, kind`).
    pub(super) fn register_droppable(
        &mut self,
        ptr: PointerValue<'ctx>,
        ty: BasicTypeEnum<'ctx>,
        kind: DropKind,
    ) {
        self.acquire_handle(ptr, ty, kind);
    }

    /// Drop current scope LIFO (via `drop_scope`).
    pub(super) fn emit_drop_current_scope(&mut self) -> Result<()> {
        self.drop_scope()
    }

    /// Vec realloc preserving 16-byte header (via heap-owned helper).
    pub(super) fn realloc_vec_buffer(
        &mut self,
        data: PointerValue<'ctx>,
        is_empty: IntValue<'ctx>,
        new_bytes: IntValue<'ctx>,
    ) -> PointerValue<'ctx> {
        self.heap_realloc_vec_buffer(data, is_empty, new_bytes)
    }

    /// Fresh vec buffer alloc (via heap-owned helper).
    pub(super) fn alloc_vec_buffer(
        &mut self,
        elem_type: BasicTypeEnum<'ctx>,
        capacity: IntValue<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>> {
        self.heap_alloc_vec_buffer(elem_type, capacity, name)
    }
}
