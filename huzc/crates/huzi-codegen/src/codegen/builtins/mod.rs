//! 内置函数前置声明与小助手:libc/libm/网络/线程/参数声明 + 布尔串与串缓冲。
//!
//! 子模块:`libc`(C 运行时声明)、`libm_net_thread`(数学/网络/线程声明)、
//! `emit`(瞬态分配与 C 串驻留接缝)、`registry`(声明式总表)、`dispatch`(表驱动分派)。
//! (自 `builtins.rs` 纯搬移,零逻辑变化。)

mod emit;
mod libc;
mod libm_net_thread;
mod registry;
mod dispatch;
#[cfg(test)]
mod registry_tests;

// 单源真相:builtin 声明表(名/元数/钩子/返回)唯一归 registry;
// `BUILTIN_NAMES`(可见名/`did_you_mean` 候选)与返回表(`lower::trait_validate`)
// 均读本表,分派(`dispatch::compile_builtin_call`)经表路由;此处仅重导出
// 跨模块用量,不做分派逻辑。
pub(super) use registry::{BUILTINS, BUILTIN_NAMES};

use super::CodeGen;
use huzi_error::Result;
use inkwell::values::PointerValue;

impl<'ctx> CodeGen<'ctx> {
    pub(super) fn prelude(&mut self) -> Result<()> {
        self.declare_libc_functions();
        self.declare_libm_functions();
        self.declare_net_functions();
        self.declare_thread_functions();
        self.declare_arg_support();
        if cfg!(windows) {
            self.declare_windows_argv_imports();
        }
        Ok(())
    }

    /// 根据给定的 i1 条件选择并构建全局 "true"/"false" 字符串。
    pub(super) fn build_bool_str(
        &mut self,
        cond: inkwell::values::IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>> {
        let true_ptr = match self.module.get_global("huzi_str_true") {
            Some(g) => g.as_pointer_value(),
            None => self.intern_cstr("true", "huzi_str_true"),
        };
        let false_ptr = match self.module.get_global("huzi_str_false") {
            Some(g) => g.as_pointer_value(),
            None => self.intern_cstr("false", "huzi_str_false"),
        };

        let selected = self
            .builder
            .build_select(cond, true_ptr, false_ptr, "bool_str")
            .unwrap();

        Ok(selected.into_pointer_value())
    }

    /// 通过 malloc 分配给定大小的字符串缓冲区(经瞬态分配接缝,tag 不变)。
    pub(super) fn alloc_str_buffer(&mut self, size: u64) -> Result<PointerValue<'ctx>> {
        let buffer_size = self.context.i32_type().const_int(size, false);
        Ok(self.alloc_transient(buffer_size, "str_buffer"))
    }
}
