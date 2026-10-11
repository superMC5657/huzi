//! RC shims (lane ica-1): logic moved to `heap/{retain,layout,scope}`; all
//! handle lifecycle via 5 ops (`acquire/alias/move/drop/exempt`), queries via
//! heap-owned helpers. No header literals or `droppable_scopes` touches here.
//! Out-of-scope callers (`expr.rs`, `expr_place/*`, `stmt/mod.rs`, …) keep
//! calling these names; they delegate across the single heap seam.

use super::CodeGen;
use huzi_error::Result;
use inkwell::values::{BasicValueEnum, PointerValue};

impl<'ctx> CodeGen<'ctx> {
    /// Strong retain (+1); no-op on null (via `alias_handle`).
    pub(super) fn emit_retain_box(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        self.alias_handle(user_ptr, super::drop::DropKind::Box)
    }

    /// Strong release (-1); zero drops implicit weak (via `move_handle`).
    pub(super) fn emit_release_box(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        self.move_handle(user_ptr, super::drop::DropKind::Box)
    }

    /// Weak retain (+1); no-op on null (via `alias_handle`).
    pub(super) fn emit_retain_weak(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        self.alias_handle(user_ptr, super::drop::DropKind::WeakBox)
    }

    /// Weak release (-1); both-zero frees shell (via `move_handle`).
    pub(super) fn emit_release_weak(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        self.move_handle(user_ptr, super::drop::DropKind::WeakBox)
    }

    /// Weak-zeroing load (via heap-owned helper).
    pub(super) fn emit_load_weak(
        &mut self,
        weak_ptr: PointerValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        self.heap_load_weak(weak_ptr)
    }

    /// `ref_count(b)` (via heap-owned helper).
    pub(super) fn compile_ref_count(
        &mut self,
        arguments: &[huzi_ast::Expr],
    ) -> Result<BasicValueEnum<'ctx>> {
        self.heap_ref_count(arguments)
    }

    /// `weak_count(b)` (via heap-owned helper).
    pub(super) fn compile_weak_count(
        &mut self,
        arguments: &[huzi_ast::Expr],
    ) -> Result<BasicValueEnum<'ctx>> {
        self.heap_weak_count(arguments)
    }

    /// Unified exit drops (via `exempt_return`; no `defer` run here).
    pub(super) fn emit_release_active_boxes(
        &mut self,
        skip_ptrs: &[PointerValue<'ctx>],
    ) -> Result<()> {
        self.exempt_return(skip_ptrs)
    }
}
