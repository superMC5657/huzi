//! 内置函数声明式注册表:单源真相表(名/元数/形参/返回/文档/高亮)。
//!
//! 分派(`expr.rs::compile_builtin_call`)、`BUILTIN_NAMES`(`did_you_mean` 候选)与
//! 返回表(`lower::trait_validate`)均以本表为准:`BUILTIN_NAMES` 由下表宏生成,
//! 返回表逐行读本表;分派体仍驻 `expr.rs`(零行为变化),由文末唯一 `#[test]` 断言一致。
//! 跨 crate 消费者(lexer/tmLanguage/reference/LSP)不直连本表,同样由该测试覆盖。
//! 本模块只含数据与纯查询,无 codegen 逻辑、无 inkwell 依赖。

use huzi_ast::Type;

/// 不定元数上界(`print`/`concat`/`vec` 的上界)。
pub(in crate::codegen) const VARIADIC: usize = usize::MAX;

/// 高亮分组(与 tmLanguage `support.function.stdlib.huzi` 对齐;当前全表同一分组)。
pub(in crate::codegen) const HL_SUPPORT_FN: &str = "support.function.stdlib.huzi";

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

/// 单行声明:名/元数区间/形参描述/返回种类/文档签名/高亮分组。
/// 非 `name`/`ret` 列当前仅由一致性测试消费;`allow` 保非测试构建零警告。
#[allow(dead_code)]
pub(in crate::codegen) struct BuiltinSpec {
    pub(in crate::codegen) name: &'static str,
    pub(in crate::codegen) min_arity: usize,
    pub(in crate::codegen) max_arity: usize,
    pub(in crate::codegen) params: &'static str,
    pub(in crate::codegen) ret: RetKind,
    pub(in crate::codegen) doc_sig: &'static str,
    pub(in crate::codegen) highlight: &'static str,
}

impl BuiltinSpec {
    /// 按名查询(一致性测试共用;当前仅测试调用)。
    /// `allow(dead_code)` 保非测试构建零警告。
    #[allow(dead_code)]
    pub(in crate::codegen) fn lookup(name: &str) -> Option<&'static BuiltinSpec> {
        BUILTINS.iter().find(|s| s.name == name)
    }
}

/// 建表宏:同一行展开为 `BUILTINS` 行与 `BUILTIN_NAMES` 项,杜绝手写副本漂移。
macro_rules! builtin_table {
    ($( $name:literal, $min:expr, $max:expr, $params:literal, $ret:expr, $sig:literal );* $(;)?) => {
        /// 全 builtin 声明表(单源真相;行序与分派臂序一致)。
        pub(in crate::codegen) const BUILTINS: &[BuiltinSpec] = &[
            $( BuiltinSpec { name: $name, min_arity: $min, max_arity: $max, params: $params, ret: $ret, doc_sig: $sig, highlight: HL_SUPPORT_FN, }, )*
        ];
        /// 可见名/`did_you_mean` 候选:由上表生成(非手写副本)。
        pub(in crate::codegen) const BUILTIN_NAMES: &[&str] = &[ $( $name, )* ];
    };
}

builtin_table! {
    "print", 0, VARIADIC, "args: any...", RetKind::Unit, "print(...) -> i32";
    "read_line", 0, 0, "-", RetKind::Str, "read_line() -> str";
    "read_int", 0, 0, "-", RetKind::I32, "read_int() -> i32";
    "read_float", 0, 0, "-", RetKind::F64, "read_float() -> f64";
    "len", 1, 1, "s: str", RetKind::I32, "len(s: str) -> i32";
    "abs", 1, 1, "x: i32", RetKind::I32, "abs(x: i32) -> i32";
    "sqrt", 1, 1, "x: f64", RetKind::F64, "sqrt(x: f64) -> f64";
    "pow", 2, 2, "x: f64, y: f64", RetKind::F64, "pow(x: f64, y: f64) -> f64";
    "sin", 1, 1, "x: f64", RetKind::F64, "sin(x: f64) -> f64";
    "cos", 1, 1, "x: f64", RetKind::F64, "cos(x: f64) -> f64";
    "tan", 1, 1, "x: f64", RetKind::F64, "tan(x: f64) -> f64";
    "floor", 1, 1, "x: f64", RetKind::F64, "floor(x: f64) -> f64";
    "ceil", 1, 1, "x: f64", RetKind::F64, "ceil(x: f64) -> f64";
    "round", 1, 1, "x: f64", RetKind::F64, "round(x: f64) -> f64";
    "concat", 2, VARIADIC, "a: str, b: str, ...", RetKind::Str, "concat(a: str, b: str, ...) -> str";
    "split", 2, 2, "s: str, d: str", RetKind::VecStr, "split(s: str, d: str) -> vec<str>";
    "substring", 3, 3, "s: str, start: i32, end: i32", RetKind::Str, "substring(s: str, start: i32, end: i32) -> str";
    "trim", 1, 1, "s: str", RetKind::Str, "trim(s: str) -> str";
    "contains", 2, 2, "s: str, sub: str", RetKind::Bool, "contains(s: str, sub: str) -> bool";
    "to_string", 1, 1, "x: i32|f64", RetKind::Str, "to_string(x) -> str";
    "parse_int", 1, 1, "s: str", RetKind::I32, "parse_int(s: str) -> (bool, i32)";
    "parse_float", 1, 1, "s: str", RetKind::F64, "parse_float(s: str) -> (bool, f64)";
    "arg_count", 0, 0, "-", RetKind::I32, "arg_count() -> i32";
    "arg", 1, 1, "i: i32", RetKind::Str, "arg(i: i32) -> str";
    "arg_ok", 1, 1, "i: i32", RetKind::Bool, "arg_ok(i: i32) -> bool";
    "env_get", 1, 1, "key: str", RetKind::Untracked, "env_get(key: str) -> (bool, str)";
    "is_eof", 0, 0, "-", RetKind::Bool, "is_eof() -> bool";
    "rand", 0, 0, "-", RetKind::Untracked, "rand() -> i32";
    "srand", 1, 1, "seed: i32", RetKind::Untracked, "srand(seed: i32) -> i32";
    "time", 0, 0, "-", RetKind::I32, "time() -> i64";
    "localtime", 1, 1, "ts: i64", RetKind::Untracked, "localtime(ts: i64) -> str";
    "exit", 1, 1, "code: i32", RetKind::I32, "exit(code: i32) -> i32";
    "panic", 1, 1, "msg: str", RetKind::Unit, "panic(msg: str)";
    "sleep_ms", 1, 1, "ms: i32", RetKind::I32, "sleep_ms(ms: i32) -> i32";
    "process_run", 1, 1, "cmd: str", RetKind::TupleI32Str, "process_run(cmd: str) -> (i32, str)";
    "read_file", 1, 1, "path: str", RetKind::Str, "read_file(path: str) -> str";
    "read_file_ok", 1, 1, "path: str", RetKind::Untracked, "read_file_ok(path: str) -> bool";
    "read_file_err", 1, 1, "path: str", RetKind::Untracked, "read_file_err(path: str) -> str";
    "write_file", 2, 2, "path: str, content: str", RetKind::I32, "write_file(path: str, content: str) -> bool";
    "vec", 1, VARIADIC, "e1, ...", RetKind::Untracked, "vec(e1, ...) -> vec<T>";
    "map_new", 0, 0, "-", RetKind::Untracked, "map_new() -> Map";
    "map_put", 3, 3, "m: Map, k, v", RetKind::Untracked, "map_put(m: Map, k, v)";
    "map_get", 2, 2, "m: Map, k", RetKind::Untracked, "map_get(m: Map, k) -> (bool, V)";
    "map_has", 2, 2, "m: Map, k", RetKind::Bool, "map_has(m: Map, k) -> bool";
    "map_remove", 2, 2, "m: Map, k", RetKind::Untracked, "map_remove(m: Map, k) -> bool";
    "map_len", 1, 1, "m: Map", RetKind::I32, "map_len(m: Map) -> i32";
    "map_keys", 1, 1, "m: Map", RetKind::Untracked, "map_keys(m: Map) -> vec<K>";
    "push", 2, 2, "v: vec<T>, x: T", RetKind::I32, "push(v: vec<T>, x: T) -> i32";
    "pop", 1, 1, "v: vec<T>", RetKind::Unit, "pop(v: vec<T>)";
    "remove", 2, 2, "v: vec<T>, i: i32", RetKind::I32, "remove(v: vec<T>, i: i32) -> i32";
    "insert", 3, 3, "v: vec<T>, i: i32, x: T", RetKind::I32, "insert(v: vec<T>, i: i32, x: T) -> i32";
    "clear", 1, 1, "v: vec<T>", RetKind::I32, "clear(v: vec<T>) -> i32";
    "free_str", 1, 1, "s: str", RetKind::Untracked, "free_str(s: str)";
    "free_vec", 1, 1, "v: vec<T>", RetKind::Untracked, "free_vec(v: vec<T>)";
    "free_box", 1, 1, "b: Box<T>", RetKind::Untracked, "free_box(b: Box<T>)";
    "ref_count", 1, 1, "b: Box<T>", RetKind::Untracked, "ref_count(b: Box<T>) -> i32";
    "weak_count", 1, 1, "b: Box<T>", RetKind::Untracked, "weak_count(b: Box<T>) -> i32";
    "tcp_connect", 2, 2, "host: str, port: i32", RetKind::Untracked, "tcp_connect(host: str, port: i32) -> i32";
    "tcp_send", 2, 2, "sock: i32, data: str", RetKind::Untracked, "tcp_send(sock: i32, data: str) -> i32";
    "tcp_recv", 2, 2, "sock: i32, max_len: i32", RetKind::Untracked, "tcp_recv(sock: i32, max_len: i32) -> str";
    "tcp_close", 1, 1, "sock: i32", RetKind::Untracked, "tcp_close(sock: i32) -> i32";
    "tcp_listen", 1, 1, "port: i32", RetKind::Untracked, "tcp_listen(port: i32) -> i32";
    "tcp_accept", 1, 1, "listener: i32", RetKind::Untracked, "tcp_accept(listener: i32) -> i32";
    "spawn", 1, 2, "fn_name, [arg]", RetKind::Untracked, "spawn(fn_name, [arg: i32|i64]) -> i64";
    "thread_spawn", 1, 2, "fn_name, [arg]", RetKind::Untracked, "thread_spawn(fn_name, [arg: i32|i64]) -> i64";
    "join", 1, 1, "handle: i64", RetKind::Untracked, "join(handle: i64) -> i32";
    "thread_join", 1, 1, "handle: i64", RetKind::Untracked, "thread_join(handle: i64) -> i32";
    "chan_new", 1, 1, "cap: i32", RetKind::Untracked, "chan_new(cap: i32) -> i64";
    "chan_send", 2, 2, "ch: i64, msg: str", RetKind::Untracked, "chan_send(ch: i64, msg: str) -> bool";
    "chan_recv", 1, 1, "ch: i64", RetKind::Untracked, "chan_recv(ch: i64) -> str";
    "str_from_bytes", 1, 1, "bytes: vec<i32>", RetKind::Untracked, "str_from_bytes(bytes: vec<i32>) -> str"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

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

    /// 分派真相(`expr.rs::compile_builtin_call` 函数体内的 `"名" =>` 臂,保序)。
    fn dispatch_names() -> Vec<String> {
        const SRC: &str = include_str!("../expr.rs");
        let mut in_dispatch = false;
        let mut out = Vec::new();
        for line in SRC.lines() {
            if line.contains("fn compile_builtin_call") {
                in_dispatch = true;
            } else if in_dispatch {
                if line == "}" {
                    break;
                }
                if line.contains("=>") {
                    let head = line.split("=>").next().unwrap_or("");
                    for q in quoted_idents(head) {
                        if !out.contains(&q) {
                            out.push(q);
                        }
                    }
                }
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

    /// 表 vs 分派(集合与顺序完全一致;分派增删 builtin 必红)。
    fn check_dispatch(drifts: &mut Vec<String>) {
        let got = dispatch_names();
        let want: Vec<String> = BUILTINS.iter().map(|s| s.name.to_string()).collect();
        if got == want {
            return;
        }
        let before = drifts.len();
        for n in &want {
            if !got.contains(n) {
                drifts.push(format!("分派缺 builtin {:?}(注册表有,分派无)", n));
            }
        }
        for n in &got {
            if !want.contains(n) {
                drifts.push(format!("注册表缺 builtin {:?}(分派有,注册表无)", n));
            }
        }
        if drifts.len() == before {
            drifts.push("分派与注册表集合一致但顺序不一致".to_string());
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

    /// 抽查声明行(元数/种类)与全表字段卫生。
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
        for spec in BUILTINS {
            if spec.name.is_empty() || spec.params.is_empty() || spec.doc_sig.is_empty() {
                drifts.push(format!("注册表行 {:?} 有空字段", spec.name));
            }
            if !spec.doc_sig.contains(spec.name) {
                drifts.push(format!("注册表行 {:?} 的文档签名缺名", spec.name));
            }
            if spec.highlight != HL_SUPPORT_FN {
                drifts.push(format!("注册表行 {:?} 的高亮分组异常", spec.name));
            }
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
