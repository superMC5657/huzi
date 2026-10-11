//! Droppable-scope register/drop + scope-stack lifecycle (private details;
//! only `heap/mod.rs` exposes ops). Register/drop bodies pure relocation from
//! `drop.rs`; scope lifecycle (`initial/push/pop/reset/is_tracking`) pure
//! relocation from `mod.rs` (`new` init + empty push/pop) and `stmt/mod.rs`
//! (fn-entry reset + return `is_local` checks); release calls rerouted to
//! `heap/retain.rs` impls (same behavior, zero IR change).

use super::super::drop::{DropKind, DroppableSlot};
use huzi_error::Result;
use inkwell::types::BasicTypeEnum;
use inkwell::values::PointerValue;

impl<'ctx> super::CodeGen<'ctx> {
    /// Initial droppable-scope stack (single empty scope; moved from
    /// `CodeGen::new` init literal, same value, zero IR change).
    pub(super) fn heap_initial_scopes_impl() -> Vec<Vec<DroppableSlot<'ctx>>> {
        vec![Vec::new()]
    }

    /// Push one empty droppable scope (moved from `push_scope` droppable line).
    pub(super) fn heap_push_scope_impl(&mut self) {
        self.droppable_scopes.push(Vec::new());
    }

    /// Pop one droppable scope (moved from `pop_scope` droppable line).
    pub(super) fn heap_pop_scope_impl(&mut self) {
        self.droppable_scopes.pop();
    }

    /// Reset to a single empty scope (moved from `compile_fn` entry reset).
    pub(super) fn heap_reset_scopes_impl(&mut self) {
        self.droppable_scopes = vec![Vec::new()];
    }

    /// Whether `ptr` is tracked in any active droppable scope (moved from
    /// `resolve_return_droppables` `is_local` checks; single `ptr` param,
    /// no same-type ordering hazard).
    pub(super) fn heap_is_tracking_impl(&self, ptr: PointerValue<'ctx>) -> bool {
        self.droppable_scopes
            .iter()
            .any(|sc| sc.iter().any(|s| s.ptr == ptr))
    }

    /// Register a droppable handle in the innermost scope.
    pub(super) fn heap_register_impl(
        &mut self,
        ptr: PointerValue<'ctx>,
        ty: BasicTypeEnum<'ctx>,
        kind: DropKind,
    ) {
        if let Some(scope) = self.droppable_scopes.last_mut() {
            scope.push(DroppableSlot { ptr, ty, kind });
        }
    }

    /// Drop one slot and null/zero it against double-free.
    pub(super) fn heap_drop_slot_impl(&mut self, slot: &DroppableSlot<'ctx>) -> Result<()> {
        match slot.kind {
            DropKind::Box => self.heap_drop_box_impl(slot.ptr, slot.ty),
            DropKind::Vec => self.heap_drop_vec_impl(slot.ptr, slot.ty),
            DropKind::WeakBox => self.heap_drop_weak_impl(slot.ptr, slot.ty),
        }
    }

    /// Drop a weak slot (release weak, store null).
    pub(super) fn heap_drop_weak_impl(
        &mut self,
        slot_ptr: PointerValue<'ctx>,
        slot_ty: BasicTypeEnum<'ctx>,
    ) -> Result<()> {
        let cur = self
            .builder
            .build_load(slot_ty, slot_ptr, "drop_weak_cur")
            .unwrap()
            .into_pointer_value();
        self.heap_release_weak_impl(cur)?;
        let null_ptr = slot_ty.into_pointer_type().const_null();
        self.builder.build_store(slot_ptr, null_ptr).unwrap();
        Ok(())
    }

    /// Drop a Box slot (release strong, store null).
    pub(super) fn heap_drop_box_impl(
        &mut self,
        slot_ptr: PointerValue<'ctx>,
        slot_ty: BasicTypeEnum<'ctx>,
    ) -> Result<()> {
        let cur = self
            .builder
            .build_load(slot_ty, slot_ptr, "drop_box_cur")
            .unwrap()
            .into_pointer_value();
        self.heap_release_box_impl(cur)?;
        let null_ptr = slot_ty.into_pointer_type().const_null();
        self.builder.build_store(slot_ptr, null_ptr).unwrap();
        Ok(())
    }

    /// Drop a vec slot (release data buffer, store `{ null, 0, 0 }`).
    pub(super) fn heap_drop_vec_impl(
        &mut self,
        slot_ptr: PointerValue<'ctx>,
        slot_ty: BasicTypeEnum<'ctx>,
    ) -> Result<()> {
        let vec_val = self
            .builder
            .build_load(slot_ty, slot_ptr, "drop_vec_val")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(vec_val, 0, "drop_vec_data")
            .unwrap()
            .into_pointer_value();
        self.heap_release_box_impl(data)?;

        let null_ptr = self
            .context
            .ptr_type(inkwell::AddressSpace::default())
            .const_null();
        let zero = self.context.i32_type().const_int(0, false);
        let struct_ty = slot_ty.into_struct_type();
        let zero_struct = struct_ty.const_named_struct(&[null_ptr.into(), zero.into(), zero.into()]);
        self.builder.build_store(slot_ptr, zero_struct).unwrap();
        Ok(())
    }

    /// Drop the innermost scope, LIFO.
    pub(super) fn heap_drop_current_impl(&mut self) -> Result<()> {
        if let Some(scope) = self.droppable_scopes.last() {
            let slots = scope.clone();
            for slot in slots.iter().rev() {
                self.heap_drop_slot_impl(slot)?;
            }
        }
        Ok(())
    }

    /// Drop all active scopes except `skip_ptrs` (for `return`/`?`).
    pub(super) fn heap_drop_all_impl(
        &mut self,
        skip_ptrs: &[PointerValue<'ctx>],
    ) -> Result<()> {
        let all_scopes = self.droppable_scopes.clone();
        for scope in all_scopes.iter().rev() {
            for slot in scope.iter().rev() {
                if skip_ptrs.iter().any(|&skip| slot.ptr == skip) {
                    continue;
                }
                self.heap_drop_slot_impl(slot)?;
            }
        }
        Ok(())
    }
}
