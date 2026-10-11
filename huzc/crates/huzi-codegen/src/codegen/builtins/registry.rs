//! 内置函数声明式注册表:单源真相表(名/元数/钩子/返回)。
//!
//! 分派(`builtins::dispatch::compile_builtin_call`)、`BUILTIN_NAMES`
//! (`did_you_mean` 候选)与返回表(`lower::trait_validate`)均以本表为准:
//! `BUILTIN_NAMES` 由下表宏生成,分派经 `BuiltinSpec::lookup` 查表调钩子,
//! 返回表逐行读本表;文档/高亮元数据仅测试消费(文末 `#[cfg(test)]` 表,按名连接)。
//! 跨 crate 消费者(lexer/tmLanguage/reference/LSP)不直连本表,同样由该测试覆盖。
//!
//! 本模块只含数据声明与纯查询;钩子实现分驻各 builtin 模块,分派逻辑在 `dispatch`。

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
    I32, Str, Bool, F64, VecStr, TupleI32Str, Unit, Untracked,
}

impl RetKind {
    /// `fn_return_types` 表项:外层 `None` = 不收录(调用方跳过插入)。
    pub(in crate::codegen) fn fn_return_entry(self) -> Option<Option<Type>> {
        match self {
            RetKind::I32 => Some(Some(Type::I32)),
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
    "time", 0, 0, RetKind::I32, hook_time;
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

#[cfg(test)]
mod tests {
    use super::super::dispatch::NO_CENTRAL_ARITY;
    use super::*;
    use std::collections::HashSet;

    /// 高亮分组(与 tmLanguage `support.function.stdlib.huzi` 对齐;当前全表同一分组)。
    /// 仅测试消费(运行时表不再携带展示元数据)。
    const HL_SUPPORT_FN: &str = "support.function.stdlib.huzi";

    /// 文档元数据(仅测试消费):形参描述/文档签名/高亮分组,按名与 `BUILTINS` 连接。
    struct BuiltinDoc {
        name: &'static str,
        params: &'static str,
        doc_sig: &'static str,
        highlight: &'static str,
    }

    const BUILTIN_DOCS: &[BuiltinDoc] = &[
        BuiltinDoc { name: "print", params: "args: any...", doc_sig: "print(...) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_line", params: "-", doc_sig: "read_line() -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_int", params: "-", doc_sig: "read_int() -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_float", params: "-", doc_sig: "read_float() -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "len", params: "s: str", doc_sig: "len(s: str) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "abs", params: "x: i32", doc_sig: "abs(x: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "sqrt", params: "x: f64", doc_sig: "sqrt(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "pow", params: "x: f64, y: f64", doc_sig: "pow(x: f64, y: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "sin", params: "x: f64", doc_sig: "sin(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "cos", params: "x: f64", doc_sig: "cos(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tan", params: "x: f64", doc_sig: "tan(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "floor", params: "x: f64", doc_sig: "floor(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "ceil", params: "x: f64", doc_sig: "ceil(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "round", params: "x: f64", doc_sig: "round(x: f64) -> f64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "concat", params: "a: str, b: str, ...", doc_sig: "concat(a: str, b: str, ...) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "split", params: "s: str, d: str", doc_sig: "split(s: str, d: str) -> vec<str>", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "substring", params: "s: str, start: i32, end: i32", doc_sig: "substring(s: str, start: i32, end: i32) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "trim", params: "s: str", doc_sig: "trim(s: str) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "contains", params: "s: str, sub: str", doc_sig: "contains(s: str, sub: str) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "to_string", params: "x: i32|f64", doc_sig: "to_string(x) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "parse_int", params: "s: str", doc_sig: "parse_int(s: str) -> (bool, i32)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "parse_float", params: "s: str", doc_sig: "parse_float(s: str) -> (bool, f64)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "arg_count", params: "-", doc_sig: "arg_count() -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "arg", params: "i: i32", doc_sig: "arg(i: i32) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "arg_ok", params: "i: i32", doc_sig: "arg_ok(i: i32) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "env_get", params: "key: str", doc_sig: "env_get(key: str) -> (bool, str)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "is_eof", params: "-", doc_sig: "is_eof() -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "rand", params: "-", doc_sig: "rand() -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "srand", params: "seed: i32", doc_sig: "srand(seed: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "time", params: "-", doc_sig: "time() -> i64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "localtime", params: "ts: i64", doc_sig: "localtime(ts: i64) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "exit", params: "code: i32", doc_sig: "exit(code: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "panic", params: "msg: str", doc_sig: "panic(msg: str)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "sleep_ms", params: "ms: i32", doc_sig: "sleep_ms(ms: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "process_run", params: "cmd: str", doc_sig: "process_run(cmd: str) -> (i32, str)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_file", params: "path: str", doc_sig: "read_file(path: str) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_file_ok", params: "path: str", doc_sig: "read_file_ok(path: str) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "read_file_err", params: "path: str", doc_sig: "read_file_err(path: str) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "write_file", params: "path: str, content: str", doc_sig: "write_file(path: str, content: str) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "vec", params: "e1, ...", doc_sig: "vec(e1, ...) -> vec<T>", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_new", params: "-", doc_sig: "map_new() -> Map", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_put", params: "m: Map, k, v", doc_sig: "map_put(m: Map, k, v)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_get", params: "m: Map, k", doc_sig: "map_get(m: Map, k) -> (bool, V)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_has", params: "m: Map, k", doc_sig: "map_has(m: Map, k) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_remove", params: "m: Map, k", doc_sig: "map_remove(m: Map, k) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_len", params: "m: Map", doc_sig: "map_len(m: Map) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "map_keys", params: "m: Map", doc_sig: "map_keys(m: Map) -> vec<K>", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "push", params: "v: vec<T>, x: T", doc_sig: "push(v: vec<T>, x: T) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "pop", params: "v: vec<T>", doc_sig: "pop(v: vec<T>)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "remove", params: "v: vec<T>, i: i32", doc_sig: "remove(v: vec<T>, i: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "insert", params: "v: vec<T>, i: i32, x: T", doc_sig: "insert(v: vec<T>, i: i32, x: T) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "clear", params: "v: vec<T>", doc_sig: "clear(v: vec<T>) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "free_str", params: "s: str", doc_sig: "free_str(s: str)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "free_vec", params: "v: vec<T>", doc_sig: "free_vec(v: vec<T>)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "free_box", params: "b: Box<T>", doc_sig: "free_box(b: Box<T>)", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "ref_count", params: "b: Box<T>", doc_sig: "ref_count(b: Box<T>) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "weak_count", params: "b: Box<T>", doc_sig: "weak_count(b: Box<T>) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_connect", params: "host: str, port: i32", doc_sig: "tcp_connect(host: str, port: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_send", params: "sock: i32, data: str", doc_sig: "tcp_send(sock: i32, data: str) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_recv", params: "sock: i32, max_len: i32", doc_sig: "tcp_recv(sock: i32, max_len: i32) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_close", params: "sock: i32", doc_sig: "tcp_close(sock: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_listen", params: "port: i32", doc_sig: "tcp_listen(port: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "tcp_accept", params: "listener: i32", doc_sig: "tcp_accept(listener: i32) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "spawn", params: "fn_name, [arg]", doc_sig: "spawn(fn_name, [arg: i32|i64]) -> i64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "thread_spawn", params: "fn_name, [arg]", doc_sig: "thread_spawn(fn_name, [arg: i32|i64]) -> i64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "join", params: "handle: i64", doc_sig: "join(handle: i64) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "thread_join", params: "handle: i64", doc_sig: "thread_join(handle: i64) -> i32", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "chan_new", params: "cap: i32", doc_sig: "chan_new(cap: i32) -> i64", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "chan_send", params: "ch: i64, msg: str", doc_sig: "chan_send(ch: i64, msg: str) -> bool", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "chan_recv", params: "ch: i64", doc_sig: "chan_recv(ch: i64) -> str", highlight: HL_SUPPORT_FN },
        BuiltinDoc { name: "str_from_bytes", params: "bytes: vec<i32>", doc_sig: "str_from_bytes(bytes: vec<i32>) -> str", highlight: HL_SUPPORT_FN },
    ];

    /// `reference.md` 无 builtin 签名的已知项(§8 方法降解/别名/STATUS 覆盖,非 §4)。
    const REF_ALLOW_MISSING: &[&str] =
        &["insert", "clear", "thread_spawn", "thread_join", "str_from_bytes"];
    /// tmLanguage 相对注册表的已知差集:缺线程别名;多 `format`(desugar)/`box`(语法)。
    const TM_ALLOW_MISSING: &[&str] = &["thread_spawn", "thread_join"];
    const TM_ALLOW_EXTRA: &[&str] = &["format", "box"];
    /// 返回表中的非分派别名/方法族(非 builtin 分派名,保留字面量)。
    const EXTRA_RETURN_ENTRIES: &[&str] = &[
        "format", "vec_map", "vec_filter", "map", "filter", "vec_take", "take", "vec_skip",
        "skip", "vec_any", "any", "vec_all", "all", "vec_count", "count", "vec_for_each",
        "for_each", "println", "eprint", "eprintln", "assert", "vec_fold", "fold",
    ];
    /// 抽查声明行表:(名,最小元数,最大元数,返回种类)。
    const SPOT_ROWS: &[(&str, usize, usize, RetKind)] = &[
        ("len", 1, 1, RetKind::I32),
        ("print", 0, VARIADIC, RetKind::Unit),
        ("concat", 2, VARIADIC, RetKind::Str),
        ("vec", 1, VARIADIC, RetKind::Untracked),
        ("spawn", 1, 2, RetKind::Untracked),
        ("thread_spawn", 1, 2, RetKind::Untracked),
        ("join", 1, 1, RetKind::Untracked),
        ("split", 2, 2, RetKind::VecStr),
        ("process_run", 1, 1, RetKind::TupleI32Str),
    ];

    /// 收集 `"` 包裹的标识符片段(源码行级轻量解析,无外部依赖)。
    fn quoted_idents(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut in_quote = false;
        for ch in line.chars() {
            if ch == '"' {
                if in_quote
                    && !cur.is_empty()
                    && cur.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
                in_quote = !in_quote;
            } else if in_quote {
                cur.push(ch);
            }
        }
        out
    }

    /// tmLanguage 内置高亮名(解析 `support.function.stdlib.huzi` 的 match 交替)。
    fn tmlanguage_names(drifts: &mut Vec<String>) -> Vec<String> {
        const SRC: &str =
            include_str!("../../../../../../editors/vscode/syntaxes/huzi.tmLanguage.json");
        if !SRC.contains(HL_SUPPORT_FN) {
            drifts.push(format!("tmLanguage 缺高亮分组 {:?}", HL_SUPPORT_FN));
            return Vec::new();
        }
        let Some(mpos) = SRC.find(HL_SUPPORT_FN) else {
            drifts.push(format!("tmLanguage 缺高亮分组 {:?}", HL_SUPPORT_FN));
            return Vec::new();
        };
        let key = "\"match\": \"";
        let Some(kpos) = SRC[mpos..].find(key) else {
            drifts.push("tmLanguage 内置分组后缺 match 正则".to_string());
            return Vec::new();
        };
        let rest = &SRC[mpos + kpos + key.len()..];
        let Some(end) = rest.find('"') else {
            drifts.push("tmLanguage 内置 match 正则未闭合".to_string());
            return Vec::new();
        };
        // JSON 源内为 `\\b(` … `)\\b`(双反斜杠),此处按原文剥离。
        let value = &rest[..end];
        let inner = value
            .strip_prefix("\\\\b(")
            .and_then(|s| s.strip_suffix(")\\\\b"))
            .unwrap_or(value);
        inner.split('|').map(|s| s.to_string()).collect()
    }

    /// LSP 补全常量数组解析(`const MARKER ... ];` 内的字符串字面量)。
    fn lsp_table(drifts: &mut Vec<String>, src: &str, marker: &str) -> Vec<String> {
        let Some(mpos) = src.find(marker) else {
            drifts.push(format!("LSP 缺标记 {}", marker));
            return Vec::new();
        };
        let Some(end) = src[mpos..].find("];") else {
            drifts.push(format!("LSP 数组 {} 未闭合", marker));
            return Vec::new();
        };
        let block = &src[mpos..mpos + end];
        let mut out = Vec::new();
        for line in block.lines() {
            for q in quoted_idents(line) {
                if !out.contains(&q) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// 表 vs `BUILTIN_NAMES`(生成一致、保序、无重复)。
    fn check_names(drifts: &mut Vec<String>) {
        if BUILTIN_NAMES.len() != BUILTINS.len() {
            drifts.push(format!(
                "BUILTIN_NAMES 长 {} 与声明表 {} 不一致",
                BUILTIN_NAMES.len(),
                BUILTINS.len()
            ));
        }
        for (i, spec) in BUILTINS.iter().enumerate() {
            if BUILTIN_NAMES.get(i) != Some(&spec.name) {
                drifts.push(format!(
                    "BUILTIN_NAMES[{}] 为 {:?},声明表为 {:?}",
                    i,
                    BUILTIN_NAMES.get(i),
                    spec.name
                ));
            }
        }
        let mut seen = HashSet::new();
        for n in BUILTIN_NAMES {
            if !seen.insert(*n) {
                drifts.push(format!("BUILTIN_NAMES 重复 {:?}", n));
            }
        }
    }

    /// 表 vs 分派(表驱动路由的结构断言):分派须经注册表查找并调钩子,
    /// 不得回退为按名 match;区间行与中央门跳表须新鲜(分派增删 builtin 必红)。
    fn check_dispatch(drifts: &mut Vec<String>) {
        const SRC: &str = include_str!("dispatch.rs");
        for needle in [
            "fn compile_builtin_call",
            "BuiltinSpec::lookup",
            "spec.hook",
            "expect_arg_count",
            "NO_CENTRAL_ARITY",
        ] {
            if !SRC.contains(needle) {
                drifts.push(format!("分派缺路由标记 {:?}", needle));
            }
        }
        if SRC.contains("=> Some(self.compile_") {
            drifts.push("分派仍含按名 match 臂,应走注册表路由".to_string());
        }
        // 注册表每行经 lookup 可路由;未知名返回 None。
        for spec in BUILTINS {
            if BuiltinSpec::lookup(spec.name).is_none() {
                drifts.push(format!("分派不可路由 {:?}", spec.name));
            }
        }
        // 区间行(中央门天然跳过,检查留钩子)须恰为已知集合。
        const RANGE_ROWS: &[&str] = &["print", "concat", "vec", "spawn", "thread_spawn"];
        for spec in BUILTINS {
            if spec.min_arity != spec.max_arity && !RANGE_ROWS.contains(&spec.name) {
                drifts.push(format!("非预期区间行 {:?}(中央门语义需复核)", spec.name));
            }
        }
        for r in RANGE_ROWS {
            match BuiltinSpec::lookup(r) {
                None => drifts.push(format!("区间 allow-list 过期:{:?} 已移除", r)),
                Some(spec) if spec.min_arity == spec.max_arity => {
                    drifts.push(format!("区间 allow-list 过期:{:?} 已改为定元数", r))
                }
                _ => {}
            }
        }
        // 中央门跳表新鲜度:条目须为现存定元数注册行。
        for skipped in NO_CENTRAL_ARITY {
            match BuiltinSpec::lookup(skipped) {
                None => drifts.push(format!("中央门跳表过期:{:?} 已移除", skipped)),
                Some(spec) if spec.min_arity != spec.max_arity => {
                    drifts.push(format!("中央门跳表过期:{:?} 已改为区间行", skipped))
                }
                _ => {}
            }
        }
    }

    /// 抽查已知一致行(证明测试非空转;改表即红)。
    fn expect_return(drifts: &mut Vec<String>, name: &'static str, want: Option<Option<Type>>) {
        let got = BuiltinSpec::lookup(name).and_then(|s| s.ret.fn_return_entry());
        if got != want {
            drifts.push(format!("注册表行 {:?} 的返回项为 {:?},期望 {:?}", name, got, want));
        }
    }

    /// 表 vs 返回表(接线存在性 + 别名行存续 + 抽查行)。
    fn check_return_table(drifts: &mut Vec<String>) {
        const SRC: &str = include_str!("../lower/trait_validate.rs");
        if !SRC.contains("BUILTINS") || !SRC.contains("fn_return_entry") {
            drifts.push("返回表未读注册表:缺 BUILTINS/fn_return_entry 引用".to_string());
        }
        for extra in EXTRA_RETURN_ENTRIES {
            if !SRC.contains(extra) {
                drifts.push(format!("返回表缺别名行 {:?}(或 allow-list 过期)", extra));
            }
        }
        expect_return(drifts, "len", Some(Some(Type::I32)));
        expect_return(drifts, "split", Some(Some(Type::Applied("vec".to_string(), vec![Type::Str]))));
        expect_return(
            drifts,
            "process_run",
            Some(Some(Type::Tuple(vec![Type::I32, Type::Str]))),
        );
        expect_return(drifts, "print", Some(None));
        expect_return(drifts, "pop", Some(None));
        expect_return(drifts, "spawn", None);
        expect_return(drifts, "vec", None);
        if BuiltinSpec::lookup("format").is_some() {
            drifts.push("注册表不应收录 format(lower 期 desugar,非分派)".to_string());
        }
    }

    /// 表 vs `reference.md`(子串启发 + 已知缺项 allow-list)。
    fn check_reference(drifts: &mut Vec<String>) {
        const REF: &str = include_str!("../../../../../../docs/guides/reference.md");
        for spec in BUILTINS {
            if !REF.contains(spec.name) && !REF_ALLOW_MISSING.contains(&spec.name) {
                drifts.push(format!("reference.md 缺 builtin {:?} 的签名", spec.name));
            }
        }
        for allowed in REF_ALLOW_MISSING {
            if REF.contains(allowed) {
                drifts.push(format!("reference allow-list 过期:{:?} 已收录", allowed));
            }
        }
    }

    /// 表 vs tmLanguage(双向差集均须落入 allow-list)。
    fn check_tmlanguage(drifts: &mut Vec<String>) {
        let tm = tmlanguage_names(drifts);
        if tm.is_empty() {
            return;
        }
        for spec in BUILTINS {
            if !tm.iter().any(|x| x == spec.name) && !TM_ALLOW_MISSING.contains(&spec.name) {
                drifts.push(format!("tmLanguage 高亮缺 builtin {:?}", spec.name));
            }
        }
        for n in &tm {
            if !BUILTINS.iter().any(|s| s.name == n) && !TM_ALLOW_EXTRA.contains(&n.as_str()) {
                drifts.push(format!("tmLanguage 多出非注册表项 {:?}", n));
            }
        }
        for allowed in TM_ALLOW_MISSING {
            if tm.iter().any(|x| x == allowed) {
                drifts.push(format!("tmLanguage 缺项 allow-list 过期:{:?} 已收录", allowed));
            }
        }
        for allowed in TM_ALLOW_EXTRA {
            if !tm.iter().any(|x| x == allowed) {
                drifts.push(format!("tmLanguage 多项 allow-list 过期:{:?} 已移除", allowed));
            }
        }
    }

    /// 表 vs LSP 补全表(补全项须为注册表子集;锚点防解析空转)。
    fn check_lsp(drifts: &mut Vec<String>) {
        const SRC: &str =
            include_str!("../../../../../../huzc/crates/huzi-lsp/src/completion/mod.rs");
        let math = lsp_table(drifts, SRC, "const MATH_FNS");
        let generic = lsp_table(drifts, SRC, "const GENERIC_MEMBERS");
        if math.is_empty() || generic.is_empty() {
            return;
        }
        // 解析非空转证据:两表锚点成员必须在位。
        for (table, anchor) in [(&math, "sin"), (&generic, "len")] {
            if !table.iter().any(|x| x == anchor) {
                drifts.push(format!("LSP 解析异常:缺锚点 {:?}", anchor));
            }
        }
        for n in math.iter().chain(generic.iter()) {
            if !BUILTINS.iter().any(|s| s.name == n) {
                drifts.push(format!("LSP 补全项 {:?} 非注册表 builtin", n));
            }
        }
    }

    /// 抽查声明行(元数/种类)与运行时列卫生;文档元数据按名连接后做字段卫生。
    fn check_spot_rows(drifts: &mut Vec<String>) {
        for &(name, min, max, ret) in SPOT_ROWS {
            match BuiltinSpec::lookup(name) {
                None => drifts.push(format!("注册表缺行 {:?}", name)),
                Some(spec) => {
                    if spec.min_arity != min || spec.max_arity != max || spec.ret != ret {
                        drifts.push(format!(
                            "注册表行 {:?} 为 [{}, {}, {:?}],期望 [{}, {}, {:?}]",
                            name, spec.min_arity, spec.max_arity, spec.ret, min, max, ret
                        ));
                    }
                }
            }
        }
        if BuiltinSpec::lookup("does_not_exist").is_some() {
            drifts.push("lookup 对未知名应返回 None".to_string());
        }
        if BUILTINS.len() != 71 {
            drifts.push(format!("声明表行数 {},期望 71", BUILTINS.len()));
        }
        if BUILTIN_DOCS.len() != BUILTINS.len() {
            drifts.push(format!(
                "文档表行数 {},声明表 {}",
                BUILTIN_DOCS.len(),
                BUILTINS.len()
            ));
        }
        for spec in BUILTINS {
            match BUILTIN_DOCS.iter().find(|d| d.name == spec.name) {
                None => drifts.push(format!("文档表缺行 {:?}", spec.name)),
                Some(doc) => {
                    if spec.name.is_empty() || doc.params.is_empty() || doc.doc_sig.is_empty() {
                        drifts.push(format!("注册表行 {:?} 有空字段", spec.name));
                    }
                    if !doc.doc_sig.contains(spec.name) {
                        drifts.push(format!("注册表行 {:?} 的文档签名缺名", spec.name));
                    }
                    if doc.highlight != HL_SUPPORT_FN {
                        drifts.push(format!("注册表行 {:?} 的高亮分组异常", spec.name));
                    }
                }
            }
        }
        for doc in BUILTIN_DOCS {
            if BuiltinSpec::lookup(doc.name).is_none() {
                drifts.push(format!("文档表多出非注册表项 {:?}", doc.name));
            }
        }
        for spec in BUILTINS {
            if spec.min_arity > spec.max_arity {
                drifts.push(format!("注册表行 {:?} 的元数区间倒置", spec.name));
            }
            if spec.max_arity != VARIADIC && spec.max_arity > 3 {
                drifts.push(format!("注册表行 {:?} 的最大元数异常", spec.name));
            }
        }
    }

    /// 内置注册表一致性总闸(本模块唯一 `#[test]`):表 vs 分派/`BUILTIN_NAMES`/
    /// 返回表/`reference.md`/tmLanguage/LSP;失败信息逐项给出精确漂移。
    #[test]
    fn builtin_registry_agreement() {
        let mut drifts: Vec<String> = Vec::new();
        check_names(&mut drifts);
        check_dispatch(&mut drifts);
        check_return_table(&mut drifts);
        check_reference(&mut drifts);
        check_tmlanguage(&mut drifts);
        check_lsp(&mut drifts);
        check_spot_rows(&mut drifts);
        assert!(
            drifts.is_empty(),
            "builtin 注册表漂移({} 项):\n- {}",
            drifts.len(),
            drifts.join("\n- ")
        );
    }
}
