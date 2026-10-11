//! 纯名/路径拼接(无 IO,单一定義)。
//!
//! 各适配器此前逐字重复这些拼接;行为(空串、缺段时的回退)与原实现一致。

use std::path::PathBuf;

/// import 名的符号绑定名:点分路径取末段(`mods.helpers` -> `helpers`)。
///
/// 与 `huzc modules/mod.rs::module_bind_name` 同语义,供磁盘/内存加载器与
/// LSP 的 import 表匹配共用(`find_import_for_bind` 的末段比较即此规则)。
pub fn bind_name(import_name: &str) -> &str {
    import_name.rsplit('.').next().unwrap_or(import_name)
}

/// 点分 import 名 -> 相对模块路径(`mods.helpers` -> `mods/helpers.hz`)。
///
/// 与 `huzc modules/resolve.rs`、`huzi-lsp stditems/roots.rs` 及
/// `imports/mod.rs` 的三处 `split('.').collect()` + `with_extension("hz")`
/// 同语义。
pub fn import_to_rel(import_name: &str) -> PathBuf {
    let segments: PathBuf = import_name.split('.').collect();
    segments.with_extension("hz")
}

/// export 路径的根模块名(`std.json`/`std::json::x` -> `std`)。
///
/// 与 `huzc modules/mod.rs::extract_imports` 的
/// `split("::")` 取首段再 `split('.')` 取首段同语义。
pub fn export_root(path: &str) -> &str {
    let root = path.split("::").next().unwrap_or(path);
    root.split('.').next().unwrap_or(root)
}

/// export 路径的 `::` 首段(`json::*` -> `json`)。
///
/// 与 `huzi-lsp stditems/members.rs::export_module_names` 的首段收割同语义;
/// 与 [`export_root`] 的差别是故意保留的:此处不做 `.` 二次切分,
/// 以免含 `.` 的边缘行在 LSP 补全中改变行为。
pub fn export_first_segment(path: &str) -> &str {
    path.split("::").next().unwrap_or(path)
}

/// 内置保留包判定:`std/core/alloc` 及其子路径走编译器内置,不进注册表。
///
/// 与 `huzc pkg/source.rs::is_builtin_pkg` 逐字同语义,单一定義于此。
pub fn is_builtin_pkg(name: &str) -> bool {
    name == "std"
        || name == "core"
        || name == "alloc"
        || name.starts_with("std/")
        || name.starts_with("core/")
        || name.starts_with("alloc/")
}

/// `prefix::name` 键拼接(模块限定与枚举构造共用)。
///
/// 与 `huzi-codegen codegen/qname.rs::qualified` 同语义,单一定義于此。
pub fn qualified(prefix: &str, name: &str) -> String {
    format!("{}::{}", prefix, name)
}

/// 限定名的末段裸名:`result::is_ok` → `is_ok`;无 `::` 时原样返回。
///
/// 与 `huzi-codegen codegen/qname.rs::bare_name` 同语义,单一定義于此。
pub fn bare_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// export 目标前缀(`calc` -> `calc::`),供重导出源键匹配。
///
/// 与 `huzi-codegen codegen/exports.rs` 六处 `format!("{}::", exp.path)`
/// 同语义。
pub fn export_target_prefix(exp_path: &str) -> String {
    format!("{}::", exp_path)
}

/// 叶子别名键(`pkg` + `add` -> `pkg::add`)。
///
/// 对应 exports.rs 的通配(`export calc::*`)与单项(`export calc::add`)两形。
pub fn export_alias_leaf(pkg_prefix: &str, item_name: &str) -> String {
    format!("{}::{}", pkg_prefix, item_name)
}

/// 嵌套别名键(`pkg` + `calc` + `add` -> `pkg::calc::add`)。
///
/// 对应 exports.rs 的整模块(`export calc`)一形。
pub fn export_alias_nested(pkg_prefix: &str, root: &str, sub_path: &str) -> String {
    format!("{}::{}::{}", pkg_prefix, root, sub_path)
}

/// 包名同名文件候选(`my_math` -> `[src/my_math.hz, my_math.hz]`)。
///
/// 与 `huzc pkg/resolve.rs` 的 `match_module_file` 与 `find_in_version_dir`
/// 两处重复块同语义,单一定義于此。
pub fn pkg_stem_candidates(stem: &str) -> [String; 2] {
    [format!("src/{}.hz", stem), format!("{}.hz", stem)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_helpers_match_legacy_semantics() {
        assert_eq!(bind_name("mods.helpers"), "helpers");
        assert_eq!(bind_name("math"), "math");
        assert_eq!(bind_name(""), "");
        assert_eq!(import_to_rel("mods.helpers"), PathBuf::from("mods/helpers.hz"));
        assert_eq!(import_to_rel("math"), PathBuf::from("math.hz"));
        assert_eq!(export_root("std.json"), "std");
        assert_eq!(export_root("std::json::x"), "std");
        assert_eq!(export_first_segment("json::*"), "json");
        assert_eq!(export_first_segment("csv"), "csv");
    }

    #[test]
    fn builtin_predicate_matches_source() {
        for yes in ["std", "core", "alloc", "std/json", "core/result", "alloc/vec"] {
            assert!(is_builtin_pkg(yes), "{yes}");
        }
        for no in ["mystd", "standard", "my_math", "stdx/y", ""] {
            assert!(!is_builtin_pkg(no), "{no}");
        }
    }

    #[test]
    fn alias_keys_match_exports_shapes() {
        assert_eq!(qualified("calc", "add"), "calc::add");
        assert_eq!(bare_name("result::is_ok"), "is_ok");
        assert_eq!(bare_name("main"), "main");
        assert_eq!(export_target_prefix("calc"), "calc::");
        assert_eq!(export_alias_leaf("my_math", "add"), "my_math::add");
        assert_eq!(export_alias_nested("my_math", "calc", "add"), "my_math::calc::add");
        assert_eq!(
            pkg_stem_candidates("my_math"),
            ["src/my_math.hz".to_string(), "my_math.hz".to_string()]
        );
    }
}
