//! Heap-ownership narrow interface (lane ica-1, converged lane ica-2).
//!
//! Owns depth: 16-byte dual-count header layout (via `layout`), retain/release,
//! weak-zeroing load, droppable-scope register/drop/exempt + scope-stack
//! lifecycle, vec/box cell allocation. Callers cross a single seam via the 5
//! handle ops below plus scope-lifecycle helpers plus creation/query compat
//! helpers (for out-of-scope callers this lane cannot touch). Header literals
//! (`-8`/`-16`/`8`/`16`) and `droppable_scopes` touches live ONLY in `heap/*`;
//! all other `codegen/*` files use these ops (struct field definition
//! necessarily stays with `CodeGen` in `mod.rs`, Rust requirement).
//!
//! Handle lifecycle strictly via 5 ops:
//! `acquire_handle` (register), `alias_handle` (retain), `move_handle`
//! (release), `drop_scope` (drop current), `exempt_return` (drop all except
//! skip, for `return`/`?`/fallthrough; `defer` bodies stay in `defer.rs`).
//! Scope-stack lifecycle via heap-owned helpers (`heap_initial_scopes`,
//! `heap_push/pop/reset_scopes`, `heap_is_tracking`; thin delegation to
//! `scope.rs` `*_impl`, same values/order, zero IR change).
//! Creation (`heap_alloc_*`, `heap_realloc_*`) and queries (`heap_load_weak`,
//! `heap_ref/weak_count`) are heap-owned compat helpers (ADR-0001: 6 shims stay
//! thin delegation, `*_impl` stays `pub(super)`): all out-of-scope files
//! call them (or the 5 handle ops above) directly; the old `rc.rs`/`drop.rs`
//! shim names are deleted (zero callers proven repo-wide), so no direct
//! header/scope touches remain outside `heap/*` (except the struct field
//! definition in `mod.rs`, which Rust requires to stay with `CodeGen`).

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

    // ---- Scope-stack lifecycle (heap-owned thin delegation to //
    // ---- `scope.rs` `*_impl`; pure relocation, same values/order) //

    /// Initial scope stack (single empty scope; for `CodeGen::new`).
    pub(super) fn heap_initial_scopes() -> Vec<Vec<super::drop::DroppableSlot<'ctx>>> {
        Self::heap_initial_scopes_impl()
    }

    /// Push one empty droppable scope (for `push_scope` droppable line).
    pub(super) fn heap_push_scope(&mut self) {
        self.heap_push_scope_impl();
    }

    /// Pop one droppable scope (for `pop_scope` droppable line).
    pub(super) fn heap_pop_scope(&mut self) {
        self.heap_pop_scope_impl();
    }

    /// Reset to a single empty scope (for `compile_fn` entry).
    pub(super) fn heap_reset_scopes(&mut self) {
        self.heap_reset_scopes_impl();
    }

    /// Whether `ptr` is tracked in any active scope (for return `is_local`).
    pub(super) fn heap_is_tracking(&self, ptr: inkwell::values::PointerValue<'ctx>) -> bool {
        self.heap_is_tracking_impl(ptr)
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
    ) -> huzi_error::Result<inkwell::values::PointerValue<'ctx>> {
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
