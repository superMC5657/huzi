//! 内置函数声明式注册表:单源真相表(名/元数/钩子/返回)。
//!
//! 分派(`builtins::dispatch::compile_builtin_call`)、`BUILTIN_NAMES`
//! (`did_you_mean` 候选)与返回表(`lower::trait_validate`)均以本表为准:
//! `BUILTIN_NAMES` 由下表宏生成,分派经 `BuiltinSpec::lookup` 查表调钩子,
//! 返回表逐行读本表;文档/高亮元数据仅测试消费(见 `registry_tests`,按名连接)。
//! 跨 crate 消费者(lexer/tmLanguage/reference/LSP)不直连本表,同样由该测试覆盖。
//!
//! 本模块只含数据声明与纯查询;钩子实现分驻各 builtin 模块,分派逻辑在 `dispatch`。
//! (测试元数据已拆至 `registry_tests.rs`,纯搬移,零逻辑变化。)

use huzi_ast::{Expr, Type};
use huzi_error::Result;
use inkwell::values::BasicValueEnum;

use super::super::CodeGen;
use super::dispatch::{
    hook_abs, hook_arg, hook_arg_count, hook_arg_ok, hook_ceil, hook_chan_new, hook_chan_recv,
    hook_chan_send, hook_clear, hook_concat, hook_contains, hook_cos, hook_env_get, hook_exit,
    hook_floor, hook_free_box, hook_free_str, hook_free_vec, hook_insert, hook_is_eof, hook_join,
    hook_len, hook_localtime, hook_map_get, hook_map_has, hook_map_keys, hook_map_len,
    hook_map_new, hook_map_put, hook_map_remove, hook_panic, hook_parse_float, hook_parse_int,
    hook_pop, hook_pow, hook_print, hook_process_run, hook_push, hook_rand, hook_read_file,
    hook_read_file_err, hook_read_file_ok, hook_read_float, hook_read_int, hook_read_line,
    hook_ref_count, hook_remove, hook_round, hook_sin, hook_sleep_ms, hook_spawn, hook_split, hook_sqrt,
    hook_srand, hook_str_from_bytes, hook_substring, hook_tan, hook_tcp_accept, hook_tcp_close,
    hook_tcp_connect, hook_tcp_listen, hook_tcp_recv, hook_tcp_send, hook_thread_join,
    hook_thread_spawn, hook_time, hook_to_string, hook_trim, hook_vec, hook_weak_count,
    hook_write_file,
};

/// 不定元数上界(`print`/`concat`/`vec` 的上界)。
pub(in crate::codegen) const VARIADIC: usize = usize::MAX;

/// 统一钩子签名:`(&mut CodeGen, 实参) -> 值`。零参/单参数 libm 等异形钩子
/// 由 `dispatch` 的同签名适配器包装,表内只存统一签名,分派时直接调用。
pub(in crate::codegen) type BuiltinHook =
    for<'hook> fn(&mut CodeGen<'hook>, &[Expr]) -> Result<BasicValueEnum<'hook>>;

/// 返回种类:与 `builtin_fn_return_types` 的值域一一对应。
/// `Unit` = 无标注记 `None`;`Untracked` = 保持缺键(与 `None` 在方法回落中语义不同)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::codegen) enum RetKind {
    I32, I64, Str, Bool, F64, VecStr, TupleI32Str, Unit, Untracked,
}

impl RetKind {
    /// `fn_return_types` 表项:外层 `None` = 不收录(调用方跳过插入)。
    pub(in crate::codegen) fn fn_return_entry(self) -> Option<Option<Type>> {
        match self {
            RetKind::I32 => Some(Some(Type::I32)),
            RetKind::I64 => Some(Some(Type::I64)),
            RetKind::Str => Some(Some(Type::Str)),
            RetKind::Bool => Some(Some(Type::Bool)),
            RetKind::F64 => Some(Some(Type::F64)),
            RetKind::VecStr => Some(Some(Type::Applied("vec".to_string(), vec![Type::Str]))),
            RetKind::TupleI32Str => Some(Some(Type::Tuple(vec![Type::I32, Type::Str]))),
            RetKind::Unit => Some(None),
            RetKind::Untracked => None,
        }
    }
}

/// 单行声明(运行时部分):名/元数区间/分派钩子/返回种类。
/// 四列全被非测试代码消费(分派查找+中央元数门+钩子调用+返回表),无 `dead_code`。
pub(in crate::codegen) struct BuiltinSpec {
    pub(in crate::codegen) name: &'static str,
    pub(in crate::codegen) min_arity: usize,
    pub(in crate::codegen) max_arity: usize,
    pub(in crate::codegen) hook: BuiltinHook,
    pub(in crate::codegen) ret: RetKind,
}

impl BuiltinSpec {
    /// 按名查询(分派入口与一致性测试共用)。
    pub(in crate::codegen) fn lookup(name: &str) -> Option<&'static BuiltinSpec> {
        BUILTINS.iter().find(|s| s.name == name)
    }
}

/// 建表宏:同一行展开为 `BUILTINS` 行与 `BUILTIN_NAMES` 项,杜绝手写副本漂移。
macro_rules! builtin_table {
    ($( $name:literal, $min:expr, $max:expr, $ret:expr, $hook:expr );* $(;)?) => {
        /// 全 builtin 声明表(单源真相;行序与旧分派臂序一致)。
        pub(in crate::codegen) const BUILTINS: &[BuiltinSpec] = &[
            $( BuiltinSpec { name: $name, min_arity: $min, max_arity: $max, hook: $hook, ret: $ret, }, )*
        ];
        /// 可见名/`did_you_mean` 候选:由上表生成(非手写副本)。
        pub(in crate::codegen) const BUILTIN_NAMES: &[&str] = &[ $( $name, )* ];
    };
}

builtin_table! {
    "print", 0, VARIADIC, RetKind::Unit, hook_print;
    "read_line", 0, 0, RetKind::Str, hook_read_line;
    "read_int", 0, 0, RetKind::I32, hook_read_int;
    "read_float", 0, 0, RetKind::F64, hook_read_float;
    "len", 1, 1, RetKind::I32, hook_len;
    "abs", 1, 1, RetKind::I32, hook_abs;
    "sqrt", 1, 1, RetKind::F64, hook_sqrt;
    "pow", 2, 2, RetKind::F64, hook_pow;
    "sin", 1, 1, RetKind::F64, hook_sin;
    "cos", 1, 1, RetKind::F64, hook_cos;
    "tan", 1, 1, RetKind::F64, hook_tan;
    "floor", 1, 1, RetKind::F64, hook_floor;
    "ceil", 1, 1, RetKind::F64, hook_ceil;
    "round", 1, 1, RetKind::F64, hook_round;
    "concat", 2, VARIADIC, RetKind::Str, hook_concat;
    "split", 2, 2, RetKind::VecStr, hook_split;
    "substring", 3, 3, RetKind::Str, hook_substring;
    "trim", 1, 1, RetKind::Str, hook_trim;
    "contains", 2, 2, RetKind::Bool, hook_contains;
    "to_string", 1, 1, RetKind::Str, hook_to_string;
    "parse_int", 1, 1, RetKind::I32, hook_parse_int;
    "parse_float", 1, 1, RetKind::F64, hook_parse_float;
    "arg_count", 0, 0, RetKind::I32, hook_arg_count;
    "arg", 1, 1, RetKind::Str, hook_arg;
    "arg_ok", 1, 1, RetKind::Bool, hook_arg_ok;
    "env_get", 1, 1, RetKind::Untracked, hook_env_get;
    "is_eof", 0, 0, RetKind::Bool, hook_is_eof;
    "rand", 0, 0, RetKind::Untracked, hook_rand;
    "srand", 1, 1, RetKind::Untracked, hook_srand;
    "time", 0, 0, RetKind::I64, hook_time;
    "localtime", 1, 1, RetKind::Untracked, hook_localtime;
    "exit", 1, 1, RetKind::I32, hook_exit;
    "panic", 1, 1, RetKind::Unit, hook_panic;
    "sleep_ms", 1, 1, RetKind::I32, hook_sleep_ms;
    "process_run", 1, 1, RetKind::TupleI32Str, hook_process_run;
    "read_file", 1, 1, RetKind::Str, hook_read_file;
    "read_file_ok", 1, 1, RetKind::Untracked, hook_read_file_ok;
    "read_file_err", 1, 1, RetKind::Untracked, hook_read_file_err;
    "write_file", 2, 2, RetKind::I32, hook_write_file;
    "vec", 1, VARIADIC, RetKind::Untracked, hook_vec;
    "map_new", 0, 0, RetKind::Untracked, hook_map_new;
    "map_put", 3, 3, RetKind::Untracked, hook_map_put;
    "map_get", 2, 2, RetKind::Untracked, hook_map_get;
    "map_has", 2, 2, RetKind::Bool, hook_map_has;
    "map_remove", 2, 2, RetKind::Untracked, hook_map_remove;
    "map_len", 1, 1, RetKind::I32, hook_map_len;
    "map_keys", 1, 1, RetKind::Untracked, hook_map_keys;
    "push", 2, 2, RetKind::I32, hook_push;
    "pop", 1, 1, RetKind::Unit, hook_pop;
    "remove", 2, 2, RetKind::I32, hook_remove;
    "insert", 3, 3, RetKind::I32, hook_insert;
    "clear", 1, 1, RetKind::I32, hook_clear;
    "free_str", 1, 1, RetKind::Untracked, hook_free_str;
    "free_vec", 1, 1, RetKind::Untracked, hook_free_vec;
    "free_box", 1, 1, RetKind::Untracked, hook_free_box;
    "ref_count", 1, 1, RetKind::Untracked, hook_ref_count;
    "weak_count", 1, 1, RetKind::Untracked, hook_weak_count;
    "tcp_connect", 2, 2, RetKind::Untracked, hook_tcp_connect;
    "tcp_send", 2, 2, RetKind::Untracked, hook_tcp_send;
    "tcp_recv", 2, 2, RetKind::Untracked, hook_tcp_recv;
    "tcp_close", 1, 1, RetKind::Untracked, hook_tcp_close;
    "tcp_listen", 1, 1, RetKind::Untracked, hook_tcp_listen;
    "tcp_accept", 1, 1, RetKind::Untracked, hook_tcp_accept;
    "spawn", 1, 2, RetKind::Untracked, hook_spawn;
    "thread_spawn", 1, 2, RetKind::Untracked, hook_thread_spawn;
    "join", 1, 1, RetKind::Untracked, hook_join;
    "thread_join", 1, 1, RetKind::Untracked, hook_thread_join;
    "chan_new", 1, 1, RetKind::Untracked, hook_chan_new;
    "chan_send", 2, 2, RetKind::Untracked, hook_chan_send;
    "chan_recv", 1, 1, RetKind::Untracked, hook_chan_recv;
    "str_from_bytes", 1, 1, RetKind::Untracked, hook_str_from_bytes
}
