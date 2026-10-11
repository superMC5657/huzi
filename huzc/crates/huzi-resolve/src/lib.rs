//! 模块解析策略的唯一存放处(纯 core,无 IO)。
//!
//! `huzc` 磁盘/内存加载器(`modules/*`)、`pkg` 解析器(`pkg/resolve.rs`)、
//! codegen 导出别名(`codegen/exports.rs` 的键拼接)与 LSP
//! (`stditems/*`、`imports/*`)此前各持一份顺序表与路径拼接,
//! 本 crate 收拢为单一定義,各调用方只剩薄适配器:
//!
//! - 搜索顺序表见 [`tables`]:stem 入口候选、相对 `huzi-src` 后缀、
//!   可执行文件旁后缀、家目录后缀、标准库 `lib.hz` 相对路径。
//! - 纯名/路径拼接见 [`names`]:绑定名、点分名转相对路径、
//!   export 根收割、别名键拼接、内置包判定。
//! - 纯探查见 [`probe`]:`probe_entry_file` 与 `resolve_in_roots`
//!   只经注入的 [`Fs`] 函数表读盘,本 crate 内无任何 IO;
//!   `lib_entry` 解析器亦由调用方注入(huzc 用完整 `huzi.toml`
//!   解析,LSP 用最小行解析,二者在边缘输入上行为不同,故不统一)。
//!
//! 冻结语义(与各适配器此前行为逐字一致):`vendor/` 仍是唯一构建输入,
//! 构建永不联网,path 优先且锁标记,菱形冲突为硬错误(不静默升级),
//! 内置包拒绝,export 收割结果不变。
//!
//! 对外 API 仅经由本模块的 `pub use` 暴露;子模块自身为私有。

mod names;
mod probe;
mod tables;

pub use names::{
    bare_name, bind_name, export_alias_leaf, export_alias_nested, export_first_segment,
    export_root, export_target_prefix, import_to_rel, is_builtin_pkg, pkg_stem_candidates,
    qualified,
};
pub use probe::{Fs, ResolveOrigin, ResolvedModule, prefer_locked, probe_entry_file, resolve_in_roots, resolved_bind_name};
pub use tables::{
    EXE_PROBE_SUBS, HOME_PROBE_SUBS, HUZI_SRC_SUBS, STD_LIB_RELS, STEM_CANDIDATES,
};
