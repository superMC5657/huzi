//! 内置函数表驱动分派:注册表路由 + 中央定元数门 + 钩子调用。
//!
//! `compile_builtin_call`(原 `expr.rs` 按名 match,逐臂原样搬移语义)现经
//! `registry::BUILTINS` 路由:按名查表得 `(元数区间, 钩子)`,定元数行先过
//! 与钩子同函数的中央元数门(`expect_arg_count`,消息天然字节一致),再调钩子。
//! 未命中返回 `None`,调用方继续按普通函数分派(行为不变)。
//!
//! 钩子以统一签名 `(&mut CodeGen, 实参) -> 值` 存表。Rust 方法项不能直接
//!  coerce 到高阶钩子类型(impl 生存期不参与高阶泛化),故此处用同签名薄适配器
//! 逐一转调(零参适配器忽略多余实参、libm 适配器透传数学名,均与旧分派臂同义)。
//!
//! 中央门不能复刻的检查留在钩子内(见 `NO_CENTRAL_ARITY` 与下述区间行):
//! - 区间行(`print`/`concat`/`vec`/`spawn` 对):各有定制消息或无检查,
//!   通用区间消息无法字节一致,保留钩子行为;
//! - 零参 7 行:旧钩子忽略多余实参(无检查),中央强制即新增错误,属行为变更,
//!   故跳过以保字节一致;
//! - `join` 别名对:共享钩子硬编码 `join()` 名,中央门会对 `thread_join`
//!   给出 `thread_join()` 版消息,故对保持字节一致,两者皆跳过。

use super::super::CodeGen;
use super::registry::BuiltinSpec;
use huzi_ast::Expr;
use huzi_error::Result;
use inkwell::values::BasicValueEnum;

impl<'ctx> CodeGen<'ctx> {
    /// 内置函数调用分派。如果匹配到内置函数则返回 Some(Result)，否则返回 None。
    pub(in crate::codegen) fn compile_builtin_call(
        &mut self,
        name: &str,
        arguments: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>>> {
        let spec = BuiltinSpec::lookup(name)?;
        if spec.min_arity == spec.max_arity && !NO_CENTRAL_ARITY.contains(&name) {
            if let Err(e) = self.expect_arg_count(spec.name, arguments, spec.min_arity) {
                return Some(Err(e));
            }
        }
        Some((spec.hook)(self, arguments))
    }
}

/// 中央定元数门跳过的固定行:零参 7 行(旧行为忽略多余实参)与 `join`
/// 别名对(共享钩子硬编码规范名)。一致性测试断言本表新鲜(条目须为定元数注册行)。
pub(in crate::codegen) const NO_CENTRAL_ARITY: &[&str] = &[
    "read_line",
    "read_int",
    "read_float",
    "arg_count",
    "is_eof",
    "rand",
    "time",
    "join",
    "thread_join",
];

/// 标准钩子适配器:`(cg, args) -> cg.钩子(args)`。
macro_rules! hook {
    ($name:ident, $method:ident) => {
        pub(super) fn $name<'ctx>(
            cg: &mut CodeGen<'ctx>,
            args: &[Expr],
        ) -> Result<BasicValueEnum<'ctx>> {
            cg.$method(args)
        }
    };
}

/// 零参钩子适配器:多余实参沿旧行为忽略,不新增元数错误(中央门亦跳过这些行)。
macro_rules! hook_nullary {
    ($name:ident, $method:ident) => {
        pub(super) fn $name<'ctx>(
            cg: &mut CodeGen<'ctx>,
            _args: &[Expr],
        ) -> Result<BasicValueEnum<'ctx>> {
            cg.$method()
        }
    };
}

/// libm 单参数适配器:数学名透传,元数门由中央统一执行。
macro_rules! hook_libm {
    ($name:ident, $libm:literal) => {
        pub(super) fn $name<'ctx>(
            cg: &mut CodeGen<'ctx>,
            args: &[Expr],
        ) -> Result<BasicValueEnum<'ctx>> {
            cg.compile_libm_unary($libm, args)
        }
    };
}

hook!(hook_print, compile_print);
hook_nullary!(hook_read_line, compile_read_line);
hook_nullary!(hook_read_int, compile_read_int);
hook_nullary!(hook_read_float, compile_read_float);
hook!(hook_len, compile_len);
hook!(hook_abs, compile_abs);
hook_libm!(hook_sqrt, "sqrt");
hook!(hook_pow, compile_pow);
hook_libm!(hook_sin, "sin");
hook_libm!(hook_cos, "cos");
hook_libm!(hook_tan, "tan");
hook_libm!(hook_floor, "floor");
hook_libm!(hook_ceil, "ceil");
hook_libm!(hook_round, "round");
hook!(hook_concat, compile_concat);
hook!(hook_split, compile_split);
hook!(hook_substring, compile_substring);
hook!(hook_trim, compile_trim);
hook!(hook_contains, compile_contains);
hook!(hook_to_string, compile_to_string);
hook!(hook_parse_int, compile_parse_int);
hook!(hook_parse_float, compile_parse_float);
hook_nullary!(hook_arg_count, compile_arg_count);
hook!(hook_arg, compile_arg);
hook!(hook_arg_ok, compile_arg_ok);
hook!(hook_env_get, compile_env_get);
hook_nullary!(hook_is_eof, compile_is_eof);
hook_nullary!(hook_rand, compile_rand);
hook!(hook_srand, compile_srand);
hook_nullary!(hook_time, compile_time);
hook!(hook_localtime, compile_localtime);
hook!(hook_exit, compile_exit);
hook!(hook_panic, compile_panic);
hook!(hook_sleep_ms, compile_sleep_ms);
hook!(hook_process_run, compile_process_run);
hook!(hook_read_file, compile_read_file);
hook!(hook_read_file_ok, compile_read_file_ok);
hook!(hook_read_file_err, compile_read_file_err);
hook!(hook_write_file, compile_write_file);
hook!(hook_vec, compile_vec_ctor);
hook!(hook_map_new, compile_map_new);
hook!(hook_map_put, compile_map_put);
hook!(hook_map_get, compile_map_get);
hook!(hook_map_has, compile_map_has);
hook!(hook_map_remove, compile_map_remove);
hook!(hook_map_len, compile_map_len);
hook!(hook_map_keys, compile_map_keys);
hook!(hook_push, compile_vec_push);
hook!(hook_pop, compile_vec_pop);
hook!(hook_remove, compile_vec_remove);
hook!(hook_insert, compile_vec_insert);
hook!(hook_clear, compile_vec_clear);
hook!(hook_free_str, compile_free_str);
hook!(hook_free_vec, compile_free_vec);
hook!(hook_free_box, compile_free_box);
hook!(hook_ref_count, heap_ref_count);
hook!(hook_weak_count, heap_weak_count);
hook!(hook_tcp_connect, compile_tcp_connect);
hook!(hook_tcp_send, compile_tcp_send);
hook!(hook_tcp_recv, compile_tcp_recv);
hook!(hook_tcp_close, compile_tcp_close);
hook!(hook_tcp_listen, compile_tcp_listen);
hook!(hook_tcp_accept, compile_tcp_accept);
hook!(hook_spawn, compile_spawn);
hook!(hook_thread_spawn, compile_spawn);
hook!(hook_join, compile_join);
hook!(hook_thread_join, compile_join);
hook!(hook_chan_new, compile_chan_new);
hook!(hook_chan_send, compile_chan_send);
hook!(hook_chan_recv, compile_chan_recv);
hook!(hook_str_from_bytes, compile_str_from_bytes);
