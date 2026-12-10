//! Heap header layout + cell allocation (private details; only `heap/mod.rs`
//! exposes wrappers). 16-byte dual-count header:
//! `[user-16 .. user-8]: weak_count (i64)`, `[user-8 .. user]: strong_count`,
//! `[user ..]: payload`. Counts init to 1; strong-zero drops one implicit weak;
//! both-zero `free`s the 16-byte shell. Pure relocation from `drop.rs`
//! (`realloc/alloc_vec_buffer`) + `boxed/alloc.rs` (`alloc_box_cell`); literals
//! replaced by named consts below (same values, zero IR change).

use huzi_error::Result;
use inkwell::types::BasicTypeEnum;
use inkwell::values::{BasicValueEnum, IntValue, PointerValue};

/// Strong-count offset from user ptr (`user-8`).
pub(super) const STRONG_OFF: i64 = -8;
/// Weak-count offset from user ptr (`user-16`).
pub(super) const WEAK_OFF: i64 = -16;
/// Full header size in bytes (weak + strong).
pub(super) const HEADER_SIZE: u64 = 16;
/// Strong-count init offset from raw ptr (`raw+8`).
pub(super) const STRONG_INIT_OFF: u64 = 8;

impl<'ctx> super::CodeGen<'ctx> {
    /// Heap cell alloc: `malloc(content + 16)` + counts init + store content.
    /// Single-depth cells hold structs; nested cells hold next-layer pointers.
    pub(super) fn heap_alloc_box_impl(
        &mut self,
        val: BasicValueEnum<'ctx>,
        nest: &super::super::box_nest::BoxNest<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        // 堆单元类型:单层为结构体,嵌套为指针(持有下一层指针)。
        let cell_ty = if nest.depth == 1 {
            nest.ultimate
        } else {
            self.context.ptr_type(inkwell::AddressSpace::default()).into()
        };
        let cell_bytes = self.elem_bytes_i32(cell_ty)?;
        let sixteen = self.context.i32_type().const_int(HEADER_SIZE, false);
        let eight = self
            .context
            .i32_type()
            .const_int(STRONG_INIT_OFF, false);
        let total_bytes = self.builder.build_int_add(cell_bytes, sixteen, "box_sz").unwrap();
        let malloc_fn = self.module.get_function("malloc").expect("malloc in prelude");
        let raw_ptr = self
            .builder
            .build_call(malloc_fn, &[total_bytes.into()], "box_raw")
            .unwrap()
            .try_as_basic_value()
            .unwrap_basic()
            .into_pointer_value();
        let one_i64 = self.context.i64_type().const_int(1, false);
        // raw_ptr + 0: weak_count = 1
        self.builder.build_store(raw_ptr, one_i64).unwrap();
        // raw_ptr + 8: strong_count = 1
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), raw_ptr, &[eight], "box_strong_init")
                .unwrap()
        };
        self.builder.build_store(strong_ptr, one_i64).unwrap();
        // raw_ptr + 16: user_ptr
        let user_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), raw_ptr, &[sixteen], "box_user")
                .unwrap()
        };
        self.builder.build_store(user_ptr, val).unwrap();
        Ok(user_ptr)
    }

    /// Fresh vec buffer alloc with 16-byte header (`weak=1, strong=1`).
    pub(super) fn heap_alloc_vec_impl(
        &mut self,
        elem_type: BasicTypeEnum<'ctx>,
        capacity: IntValue<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>> {
        let i32_type = self.context.i32_type();
        let elem_bytes = self.elem_bytes_i32(elem_type)?;
        let total_bytes = self.builder.build_int_mul(elem_bytes, capacity, "vb_bytes").unwrap();
        let sixteen = i32_type.const_int(HEADER_SIZE, false);
        let eight = i32_type.const_int(STRONG_INIT_OFF, false);
        let alloc_bytes = self.builder.build_int_add(total_bytes, sixteen, "vb_alloc_sz").unwrap();
        let malloc_fn = self.module.get_function("malloc").expect("malloc in prelude");
        let raw_ptr = self
            .builder
            .build_call(malloc_fn, &[alloc_bytes.into()], "vb_raw")
            .unwrap()
            .try_as_basic_value()
            .unwrap_basic()
            .into_pointer_value();
        let one_i64 = self.context.i64_type().const_int(1, false);
        // raw_ptr + 0: weak_count = 1
        self.builder.build_store(raw_ptr, one_i64).unwrap();
        // raw_ptr + 8: strong_count = 1
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), raw_ptr, &[eight], "vb_strong_init")
                .unwrap()
        };
        self.builder.build_store(strong_ptr, one_i64).unwrap();
        let data = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), raw_ptr, &[sixteen], name)
                .unwrap()
        };
        Ok(data)
    }

    /// Vec buffer realloc, preserving 16-byte header (`realloc(null, n)` ==
    /// `malloc` for empty vecs; empty path inits counts to 1).
    pub(super) fn heap_realloc_vec_impl(
        &mut self,
        data: PointerValue<'ctx>,
        is_empty: IntValue<'ctx>,
        new_bytes: IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let i32_type = self.context.i32_type();
        let minus_sixteen = i32_type.const_int(WEAK_OFF as u64, true);
        let sixteen = i32_type.const_int(HEADER_SIZE, false);
        let eight = i32_type.const_int(STRONG_INIT_OFF, false);
        let raw_from_data = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), data, &[minus_sixteen], "vec_raw_old")
                .unwrap()
        };
        let null_raw = self
            .context
            .ptr_type(inkwell::AddressSpace::default())
            .const_null();
        let raw_to_realloc = self
            .builder
            .build_select(is_empty, null_raw, raw_from_data, "vec_raw_to_realloc")
            .unwrap()
            .into_pointer_value();
        let alloc_bytes = self
            .builder
            .build_int_add(new_bytes, sixteen, "vec_realloc_sz")
            .unwrap();
        let realloc_fn = self.module.get_function("realloc").expect("realloc in prelude");
        let new_raw = self
            .builder
            .build_call(realloc_fn, &[raw_to_realloc.into(), alloc_bytes.into()], "vec_realloc")
            .unwrap()
            .try_as_basic_value()
            .unwrap_basic()
            .into_pointer_value();

        let function = self.current_function()?;
        let init_rc_bb = self.context.append_basic_block(function, "vec_init_rc");
        let cont_bb = self.context.append_basic_block(function, "vec_realloc_cont");
        self.builder
            .build_conditional_branch(is_empty, init_rc_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(init_rc_bb);
        let one_i64 = self.context.i64_type().const_int(1, false);
        // new_raw + 0: weak_count = 1
        self.builder.build_store(new_raw, one_i64).unwrap();
        // new_raw + 8: strong_count = 1
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), new_raw, &[eight], "vec_strong_init")
                .unwrap()
        };
        self.builder.build_store(strong_ptr, one_i64).unwrap();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        Ok(unsafe {
            self.builder
                .build_gep(self.context.i8_type(), new_raw, &[sixteen], "vec_new_user")
                .unwrap()
        })
    }
}
