//! 搜索顺序表(单一定义)。

/// `<stem>` 下的入口候选(直连缺失且 `huzi.toml lib_entry` 未命中时按序试探)。
pub const STEM_CANDIDATES: &[&str] = &["src/lib.hz", "lib.hz", "src/mod.hz", "mod.hz"];

/// `huzi-src` 相对探查后缀(相对工程目录/工作目录逐个拼接试探)。
pub const HUZI_SRC_SUBS: &[&str] =
    &["huzi-src", "../huzi-src", "../../huzi-src", "../../../huzi-src"];

/// 可执行文件旁的标准库探查后缀。
pub const EXE_PROBE_SUBS: &[&str] = &[
    "../huzi-src",
    "../../huzi-src",
    "../../../huzi-src",
    "../lib/huzi-src",
    "huzi-src",
];

/// 家目录 `~/.huzi` 下的标准库探查后缀。
pub const HOME_PROBE_SUBS: &[&str] = &["huzi-src", "std"];

/// 标准库 `lib.hz` 的相对路径候选(供 LSP 的 `std::` 补全定位)。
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
