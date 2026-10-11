//! Heap-ownership narrow interface (lane ica-1).
//!
//! Owns depth: 16-byte dual-count header layout (via `layout`), retain/release,
//! weak-zeroing load, droppable-scope register/drop/exempt, vec/box cell
//! allocation. Callers cross a single seam via the 5 handle ops below plus
//! creation/query compat helpers (for out-of-scope callers this lane cannot
//! touch). Header literals (`-8`/`-16`/`8`/`16`) and `droppable_scopes` touches
//! live ONLY in `heap/*`; all other `codegen/*` files use these ops.
//!
//! Handle lifecycle strictly via 5 ops:
//! `acquire_handle` (register), `alias_handle` (retain), `move_handle`
//! (release), `drop_scope` (drop current), `exempt_return` (drop all except
//! skip, for `return`/`?`/fallthrough; `defer` bodies stay in `defer.rs`).
//! Creation (`heap_alloc_*`, `heap_realloc_*`) and queries (`heap_load_weak`,
//! `heap_ref/weak_count`) are heap-owned compat helpers: out-of-scope files
//! (`expr.rs`, `expr_place/*`, `builtins_*`, `map_*`, `stmt/mod.rs`, …) call
//! the old names in `rc.rs`/`drop.rs`/`boxed/alloc.rs`, which delegate here,
//! so no direct header/scope touches remain outside `heap/*` (except
//! `mod.rs` field definitions + empty push/pop lifecycle, kept for compat;
//! see deviation notes in return message).

mod layout;
mod retain;
mod scope;

pub(super) use super::CodeGen;

impl<'ctx> super::CodeGen<'ctx> {
    /// Register a droppable handle in the current scope (replaces
    /// `register_droppable`; same `ptr, ty, kind` order).
    pub(super) fn acquire_handle(
        &mut self,
        ptr: inkwell::values::PointerValue<'ctx>,
        ty: inkwell::types::BasicTypeEnum<'ctx>,
        kind: super::drop::DropKind,
    ) {
        self.heap_register_impl(ptr, ty, kind);
    }

    /// Retain (alias) a live heap handle: `Box`/`Vec` bump strong, `WeakBox`
    /// bumps weak. No-op on null (matches old `emit_retain_*`).
    pub(super) fn alias_handle(
        &mut self,
        user_ptr: inkwell::values::PointerValue<'ctx>,
        kind: super::drop::DropKind,
    ) -> huzi_error::Result<()> {
        match kind {
            super::drop::DropKind::WeakBox => self.heap_retain_weak_impl(user_ptr),
            super::drop::DropKind::Box | super::drop::DropKind::Vec => {
                self.heap_retain_box_impl(user_ptr)
            }
        }
    }

    /// Release (move-from) a heap handle: `Box`/`Vec` dec strong, `WeakBox`
    /// dec weak (frees 16-byte shell when both hit zero). No-op on null.
    pub(super) fn move_handle(
        &mut self,
        user_ptr: inkwell::values::PointerValue<'ctx>,
        kind: super::drop::DropKind,
    ) -> huzi_error::Result<()> {
        match kind {
            super::drop::DropKind::WeakBox => self.heap_release_weak_impl(user_ptr),
            super::drop::DropKind::Box | super::drop::DropKind::Vec => {
                self.heap_release_box_impl(user_ptr)
            }
        }
    }

    /// Drop all handles in the current (innermost) scope, LIFO.
    pub(super) fn drop_scope(&mut self) -> huzi_error::Result<()> {
        self.heap_drop_current_impl()
    }

    /// Drop all active scopes except `skip_ptrs` (for `return`/`?`/fallthrough;
    /// replaces `emit_drop_all_scopes`/`emit_release_active_boxes`; no `defer`
    /// run here — callers run `emit_defers` separately as before).
    pub(super) fn exempt_return(
        &mut self,
        skip_ptrs: &[inkwell::values::PointerValue<'ctx>],
    ) -> huzi_error::Result<()> {
        self.heap_drop_all_impl(skip_ptrs)
    }

    // ---- Creation / query compat helpers (heap-owned, for shims + //
    // ---- out-of-scope callers; handle lifecycle still strictly via 5 ops) //

    /// Allocate one Box cell (`content + 16-byte header`), init counts to 1.
    pub(super) fn heap_alloc_box_cell(
        &mut self,
        val: inkwell::values::BasicValueEnum<'ctx>,
        nest: &super::box_nest::BoxNest<'ctx>,
    ) -> huzi_error::Result<inkwell::values::PointerValue<'ctx>> {
        self.heap_alloc_box_impl(val, nest)
    }

    /// Allocate a fresh vec buffer (`bytes + 16-byte header`), counts to 1.
    pub(super) fn heap_alloc_vec_buffer(
        &mut self,
        elem_type: inkwell::types::BasicTypeEnum<'ctx>,
        capacity: inkwell::values::IntValue<'ctx>,
        name: &str,
    ) -> huzi_error::Result<inkwell::values::PointerValue<'ctx>> {
        self.heap_alloc_vec_impl(elem_type, capacity, name)
    }

    /// Realloc a vec buffer, preserving 16-byte header; `is_empty` selects
    /// `realloc(null, …)` (== `malloc`) and inits counts to 1.
    pub(super) fn heap_realloc_vec_buffer(
        &mut self,
        data: inkwell::values::PointerValue<'ctx>,
        is_empty: inkwell::values::IntValue<'ctx>,
        new_bytes: inkwell::values::IntValue<'ctx>,
    ) -> inkwell::values::PointerValue<'ctx> {
        self.heap_realloc_vec_impl(data, is_empty, new_bytes)
    }

    /// Weak-zeroing load: null stays null; alive (`strong > 0`) returns ptr;
    /// dead (`strong <= 0`) returns null. Preserves Swift-style semantics.
    pub(super) fn heap_load_weak(
        &mut self,
        weak_ptr: inkwell::values::PointerValue<'ctx>,
    ) -> huzi_error::Result<inkwell::values::PointerValue<'ctx>> {
        self.heap_load_weak_impl(weak_ptr)
    }

    /// `ref_count(b)` query (strong count, null → 0).
    pub(super) fn heap_ref_count(
        &mut self,
        arguments: &[huzi_ast::Expr],
    ) -> huzi_error::Result<inkwell::values::BasicValueEnum<'ctx>> {
        self.heap_rc_query_impl("ref_count", layout::STRONG_OFF, arguments)
    }

    /// `weak_count(b)` query (weak count, null → 0).
    pub(super) fn heap_weak_count(
        &mut self,
        arguments: &[huzi_ast::Expr],
    ) -> huzi_error::Result<inkwell::values::BasicValueEnum<'ctx>> {
        self.heap_rc_query_impl("weak_count", layout::WEAK_OFF, arguments)
    }
}
