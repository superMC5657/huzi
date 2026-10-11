//! Retain/release + weak-zeroing + count queries (private details; only
//! `heap/mod.rs` exposes wrappers). Pure relocation from `rc.rs`; header
//! literals replaced by `layout::STRONG_OFF/WEAK_OFF` (same values, zero IR
//! change). Null is always no-op; strong-zero drops one implicit weak;
//! weak+strong-zero `free`s the shell; weak load auto-zeroes dead handles.

use super::layout::{STRONG_OFF, WEAK_OFF};
use huzi_error::{HuziError, Result};
use inkwell::values::{BasicValueEnum, PointerValue};

impl<'ctx> super::CodeGen<'ctx> {
    /// Strong retain (+1); no-op on null.
    pub(super) fn heap_retain_box_impl(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        let function = self.current_function()?;
        let not_null = self.ptr_is_not_null(user_ptr);
        let retain_bb = self.context.append_basic_block(function, "retain_do");
        let cont_bb = self.context.append_basic_block(function, "retain_cont");
        self.builder
            .build_conditional_branch(not_null, retain_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(retain_bb);
        let minus_eight = self.context.i32_type().const_int(STRONG_OFF as u64, true);
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), user_ptr, &[minus_eight], "rc_strong")
                .unwrap()
        };
        let i64_ty = self.context.i64_type();
        let cur = self
            .builder
            .build_load(i64_ty, strong_ptr, "rc_cur")
            .unwrap()
            .into_int_value();
        let one = i64_ty.const_int(1, false);
        let next = self.builder.build_int_add(cur, one, "rc_inc").unwrap();
        self.builder.build_store(strong_ptr, next).unwrap();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        Ok(())
    }

    /// Strong release (-1); zero drops one implicit weak; no-op on null.
    pub(super) fn heap_release_box_impl(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        let function = self.current_function()?;
        let not_null = self.ptr_is_not_null(user_ptr);
        let release_bb = self.context.append_basic_block(function, "release_do");
        let cont_bb = self.context.append_basic_block(function, "release_cont");
        self.builder
            .build_conditional_branch(not_null, release_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(release_bb);
        let minus_eight = self.context.i32_type().const_int(STRONG_OFF as u64, true);
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), user_ptr, &[minus_eight], "rc_strong")
                .unwrap()
        };
        let i64_ty = self.context.i64_type();
        let cur = self
            .builder
            .build_load(i64_ty, strong_ptr, "rc_cur")
            .unwrap()
            .into_int_value();
        let one = i64_ty.const_int(1, false);
        let next = self.builder.build_int_sub(cur, one, "rc_dec").unwrap();
        self.builder.build_store(strong_ptr, next).unwrap();

        let zero = i64_ty.const_int(0, false);
        let should_free_weak = self
            .builder
            .build_int_compare(inkwell::IntPredicate::SLE, next, zero, "rc_zero")
            .unwrap();
        let deinit_bb = self.context.append_basic_block(function, "release_deinit");
        self.builder
            .build_conditional_branch(should_free_weak, deinit_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(deinit_bb);
        // 强引用清零，释放强引用集合持有的 1 个隐式弱计数
        self.heap_release_weak_impl(user_ptr)?;
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        Ok(())
    }

    /// Weak retain (+1); no-op on null.
    pub(super) fn heap_retain_weak_impl(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        let function = self.current_function()?;
        let not_null = self.ptr_is_not_null(user_ptr);
        let retain_bb = self.context.append_basic_block(function, "retain_weak_do");
        let cont_bb = self.context.append_basic_block(function, "retain_weak_cont");
        self.builder
            .build_conditional_branch(not_null, retain_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(retain_bb);
        let minus_sixteen = self.context.i32_type().const_int(WEAK_OFF as u64, true);
        let weak_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), user_ptr, &[minus_sixteen], "weak_raw")
                .unwrap()
        };
        let i64_ty = self.context.i64_type();
        let cur = self
            .builder
            .build_load(i64_ty, weak_ptr, "weak_cur")
            .unwrap()
            .into_int_value();
        let one = i64_ty.const_int(1, false);
        let next = self.builder.build_int_add(cur, one, "weak_inc").unwrap();
        self.builder.build_store(weak_ptr, next).unwrap();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        Ok(())
    }

    /// Weak release (-1); weak+strong-zero `free`s shell; no-op on null.
    pub(super) fn heap_release_weak_impl(&mut self, user_ptr: PointerValue<'ctx>) -> Result<()> {
        let function = self.current_function()?;
        let not_null = self.ptr_is_not_null(user_ptr);
        let release_bb = self.context.append_basic_block(function, "rel_weak_do");
        let cont_bb = self.context.append_basic_block(function, "rel_weak_cont");
        self.builder
            .build_conditional_branch(not_null, release_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(release_bb);
        let minus_sixteen = self.context.i32_type().const_int(WEAK_OFF as u64, true);
        let raw_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), user_ptr, &[minus_sixteen], "weak_raw")
                .unwrap()
        };
        let i64_ty = self.context.i64_type();
        let cur = self
            .builder
            .build_load(i64_ty, raw_ptr, "weak_cur")
            .unwrap()
            .into_int_value();
        let one = i64_ty.const_int(1, false);
        let next = self.builder.build_int_sub(cur, one, "weak_dec").unwrap();
        self.builder.build_store(raw_ptr, next).unwrap();

        let zero = i64_ty.const_int(0, false);
        let weak_zero = self
            .builder
            .build_int_compare(inkwell::IntPredicate::SLE, next, zero, "weak_zero")
            .unwrap();

        let minus_eight = self.context.i32_type().const_int(STRONG_OFF as u64, true);
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), user_ptr, &[minus_eight], "rc_strong")
                .unwrap()
        };
        let strong_cur = self
            .builder
            .build_load(i64_ty, strong_ptr, "strong_cur")
            .unwrap()
            .into_int_value();
        let strong_zero = self
            .builder
            .build_int_compare(inkwell::IntPredicate::SLE, strong_cur, zero, "strong_zero")
            .unwrap();

        let can_free = self.builder.build_and(weak_zero, strong_zero, "can_free").unwrap();
        let free_bb = self.context.append_basic_block(function, "free_mem");
        self.builder
            .build_conditional_branch(can_free, free_bb, cont_bb)
            .unwrap();

        self.builder.position_at_end(free_bb);
        let free_fn = self.module.get_function("free").expect("free in prelude");
        self.builder
            .build_call(free_fn, &[raw_ptr.into()], "rc_free_call")
            .unwrap();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        Ok(())
    }

    /// Weak-zeroing load (see `heap/mod.rs` docs).
    pub(super) fn heap_load_weak_impl(
        &mut self,
        weak_ptr: PointerValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let function = self.current_function()?;
        let not_null = self.ptr_is_not_null(weak_ptr);
        let check_bb = self.context.append_basic_block(function, "weak_check");
        let dead_bb = self.context.append_basic_block(function, "weak_dead");
        let cont_bb = self.context.append_basic_block(function, "weak_load_cont");

        self.builder
            .build_conditional_branch(not_null, check_bb, dead_bb)
            .unwrap();

        self.builder.position_at_end(check_bb);
        let minus_eight = self.context.i32_type().const_int(STRONG_OFF as u64, true);
        let strong_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), weak_ptr, &[minus_eight], "weak_strong_ptr")
                .unwrap()
        };
        let strong_cur = self
            .builder
            .build_load(self.context.i64_type(), strong_ptr, "weak_strong_cur")
            .unwrap()
            .into_int_value();
        let zero = self.context.i64_type().const_int(0, false);
        let is_alive = self
            .builder
            .build_int_compare(inkwell::IntPredicate::SGT, strong_cur, zero, "weak_is_alive")
            .unwrap();
        let alive_bb = self.context.append_basic_block(function, "weak_alive");
        self.builder
            .build_conditional_branch(is_alive, alive_bb, dead_bb)
            .unwrap();

        self.builder.position_at_end(alive_bb);
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(dead_bb);
        let null_ptr = weak_ptr.get_type().const_null();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        let phi = self.builder.build_phi(weak_ptr.get_type(), "weak_val").unwrap();
        phi.add_incoming(&[(&weak_ptr, alive_bb), (&null_ptr, dead_bb)]);
        Ok(phi.as_basic_value().into_pointer_value())
    }

    /// Header count query (`STRONG_OFF` for strong, `WEAK_OFF` for weak).
    pub(super) fn heap_rc_query_impl(
        &mut self,
        fname: &str,
        offset: i64,
        arguments: &[huzi_ast::Expr],
    ) -> Result<BasicValueEnum<'ctx>> {
        self.expect_arg_count(fname, arguments, 1)?;
        let arg_expr = &arguments[0];
        if !self.is_box_expr(arg_expr) && !Self::is_null_expr(arg_expr) {
            return Err(HuziError::new_global(format!(
                "{}() requires a Box<T> argument",
                fname
            )));
        }
        let val = self.compile_expr(arg_expr)?;
        let ptr_val = match val {
            BasicValueEnum::PointerValue(pv) => pv,
            _ => {
                return Err(HuziError::new_global(format!(
                    "{}() requires a Box<T> pointer",
                    fname
                )));
            }
        };

        let not_null = self.ptr_is_not_null(ptr_val);
        let function = self.current_function()?;
        let not_null_bb = self.context.append_basic_block(function, "rc_nn");
        let null_bb = self.context.append_basic_block(function, "rc_nil");
        let cont_bb = self.context.append_basic_block(function, "rc_cont");

        self.builder
            .build_conditional_branch(not_null, not_null_bb, null_bb)
            .unwrap();

        self.builder.position_at_end(null_bb);
        let zero = self.context.i32_type().const_int(0, false);
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(not_null_bb);
        let offset_val = self.context.i32_type().const_int(offset as u64, true);
        let raw_ptr = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), ptr_val, &[offset_val], "rc_raw")
                .unwrap()
        };
        let rc_i64 = self
            .builder
            .build_load(self.context.i64_type(), raw_ptr, "rc_val")
            .unwrap()
            .into_int_value();
        let rc_i32 = self
            .builder
            .build_int_truncate(rc_i64, self.context.i32_type(), "rc_i32")
            .unwrap();
        self.builder.build_unconditional_branch(cont_bb).unwrap();

        self.builder.position_at_end(cont_bb);
        let phi = self.builder.build_phi(self.context.i32_type(), "rc_res").unwrap();
        phi.add_incoming(&[(&zero, null_bb), (&rc_i32, not_null_bb)]);
        Ok(phi.as_basic_value())
    }
}
