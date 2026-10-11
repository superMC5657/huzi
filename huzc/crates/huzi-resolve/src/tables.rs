//! 搜索顺序表(单一定義)。
//!
//! 此前分散在五处(见各表文档),此处只定义一次;各适配器按自身
//! 既有组合顺序引用这些表,不改变任何既有探查顺序。

/// `<stem>` 下的入口候选(直连缺失且 `huzi.toml lib_entry` 未命中时按序试探)。
///
/// 曾分散于:`huzc modules/resolve.rs`、`huzc pkg/resolve.rs` 的
/// `match_module_file`、`huzc modules/memory.rs` 的内存后缀匹配、
/// `huzi-lsp stditems/mod.rs` 的 `STEM_CANDIDATES`。
pub const STEM_CANDIDATES: &[&str] = &["src/lib.hz", "lib.hz", "src/mod.hz", "mod.hz"];

/// `huzi-src` 相对探查后缀(相对工程目录/工作目录逐个拼接试探)。
///
/// 曾分散于:`huzc modules/resolve.rs` 的父目录循环、
/// `huzi-lsp stditems/mod.rs` 的 `HUZI_SRC_SUBS`(LSP 还把它套用于
/// 全部候选根,组合方式不同但表内容一致)。
pub const HUZI_SRC_SUBS: &[&str] =
    &["huzi-src", "../huzi-src", "../../huzi-src", "../../../huzi-src"];

/// 可执行文件旁的标准库探查后缀(与存量两处顺序一致)。
///
/// 曾分散于:`huzc modules/resolve.rs` 的 `resolve_std_module`、
/// `huzi-lsp stditems/roots.rs` 的 `std_roots`。
pub const EXE_PROBE_SUBS: &[&str] = &[
    "../huzi-src",
    "../../huzi-src",
    "../../../huzi-src",
    "../lib/huzi-src",
    "huzi-src",
];

/// 家目录 `~/.huzi` 下的标准库探查后缀(与存量两处顺序一致)。
///
/// 曾分散于:`huzc modules/resolve.rs` 的 `resolve_std_module`
/// (`PathBuf::from(home).join(".huzi").join(sub)`)、
/// `huzi-lsp stditems/roots.rs` 的 `std_roots`。
pub const HOME_PROBE_SUBS: &[&str] = &["huzi-src", "std"];

/// 标准库 `lib.hz` 的相对路径候选(供 LSP 的 `std::` 补全定位,
/// 与 `stditems/roots.rs` 的 `find_std_lib` 存量顺序一致)。
pub const STD_LIB_RELS: &[&str] = &["std/lib.hz", "huzi-src/std/lib.hz"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_keep_frozen_order() {
        assert_eq!(STEM_CANDIDATES, &["src/lib.hz", "lib.hz", "src/mod.hz", "mod.hz"]);
        assert_eq!(
            HUZI_SRC_SUBS,
            &["huzi-src", "../huzi-src", "../../huzi-src", "../../../huzi-src"]
        );
        assert_eq!(
            EXE_PROBE_SUBS,
            &[
                "../huzi-src",
                "../../huzi-src",
                "../../../huzi-src",
                "../lib/huzi-src",
                "huzi-src",
            ]
        );
        assert_eq!(HOME_PROBE_SUBS, &["huzi-src", "std"]);
        assert_eq!(STD_LIB_RELS, &["std/lib.hz", "huzi-src/std/lib.hz"]);
    }
}
