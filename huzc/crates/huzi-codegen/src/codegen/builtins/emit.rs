//! builtin 瞬态发射接缝:malloc 瞬态分配、C 串驻留与 scanf 格式。
//!
//! 各 builtin 发射点经此接缝申请瞬态堆内存与模块级 C 字符串,不再各自
//! 直触 `malloc` 全局与 `build_global_string`:全局名与格式串与改前一致
//! (调用方透传原字面量与原 tag),IR 字节一致。
//! 去重仍由调用方负责(已有 `get_global` 命中复用保持原样);堆外释放等
//! 生命周期约定不变(瞬态 malloc 留在 codegen,只内收归属)。

use super::super::CodeGen;
use inkwell::values::{IntValue, PointerValue};

impl<'ctx> CodeGen<'ctx> {
    /// 瞬态堆分配:`malloc(size)`(size 为 i32 动态长度),tag 透传原调用名。
    /// 供 `concat`/`split` 拷贝、`tcp_recv` 缓冲、通道消息等复用。
    pub(in crate::codegen) fn alloc_transient(
        &mut self,
        size: IntValue<'ctx>,
        tag: &str,
    ) -> PointerValue<'ctx> {
        let malloc_fn = self.module.get_function("malloc").unwrap();
        self.builder
            .build_call(malloc_fn, &[size.into()], tag)
            .unwrap()
            .try_as_basic_value()
            .unwrap_basic()
            .into_pointer_value()
    }

    /// 驻留 C 字符串:新建模块级全局串(字面量与 tag 透传原调用)。
    /// 供 `scanf` 格式、`rb`/`wb` 模式串、诊断文本等复用。
    pub(in crate::codegen) fn intern_cstr(&mut self, s: &str, tag: &str) -> PointerValue<'ctx> {
        let global = unsafe { self.builder.build_global_string(s, tag).unwrap() };
        global.as_pointer_value()
    }

    /// `read_int` 的 `scanf` 格式(`%d`,全局名与改前一致)。
    pub(in crate::codegen) fn scanf_int_fmt(&mut self) -> PointerValue<'ctx> {
        self.intern_cstr("%d", "scanf_format_int")
    }

    /// `read_float` 的 `scanf` 格式(`%lf`,全局名与改前一致)。
    pub(in crate::codegen) fn scanf_float_fmt(&mut self) -> PointerValue<'ctx> {
        self.intern_cstr("%lf", "scanf_format_float")
    }
}
