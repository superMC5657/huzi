//! 模块入口探查与候选根(纯磁盘探查,失败返回 `None`/空表,不抛错)。
//!
//! 薄适配器:顺序表与探查单一定义于 `huzi_resolve`,此处只注入 LSP 的
//! 最小 `lib_entry` 行解析器(与存量语义一致)并按既有顺序组合候选根。

use std::path::{Path, PathBuf};

use tower_lsp_server::ls_types::Uri;

use huzi_resolve::{EXE_PROBE_SUBS, HOME_PROBE_SUBS, HUZI_SRC_SUBS, STD_LIB_RELS, Fs};

/// OS 注入的 FS 视图:`lib_entry` 用 LSP 存量最小行解析(与旧版一致)。
fn lsp_read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// 候选根集合的共享 FS 视图(各探查入口复用同一注入)。
fn lsp_fs() -> Fs<'static> {
    Fs {
        is_file: &|p| p.is_file(),
        is_dir: &|p| p.is_dir(),
        read_text: &lsp_read_text,
        lib_entry_of: &parse_lib_entry,
    }
}

/// 指定根集合内解析模块(供单测注入临时目录,纯磁盘探查)。
pub(crate) fn resolve_in_roots(
    import_name: &str,
    roots: &[PathBuf],
) -> Option<PathBuf> {
    let fs = lsp_fs();
    huzi_resolve::resolve_in_roots(import_name, roots, &fs)
}

/// 探查单个根下的模块入口文件(直连 → `huzi.toml lib_entry` → 常规候选)。
pub(crate) fn probe_entry_file(root: &Path, file: &Path) -> Option<PathBuf> {
    let fs = lsp_fs();
    huzi_resolve::probe_entry_file(root, file, &fs)
}

/// 候选根集合:当前文件目录 → 进程 cwd → 标准库根(环境/可执行文件旁/家目录)。
pub(crate) fn module_file_roots(current_uri: Option<&Uri>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(uri) = current_uri {
        if let Some(path) = uri.to_file_path() {
            if let Some(dir) = path.parent() {
                roots.push(dir.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    roots.extend(std_roots());
    let snapshot = roots.clone();
    for base in snapshot {
        for sub in HUZI_SRC_SUBS {
            roots.push(base.join(sub));
        }
    }
    roots
}

/// 标准库根:HUZI_LIB → 可执行文件旁 → 家目录(与存量跳转顺序一致)。
fn std_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(lib) = std::env::var("HUZI_LIB") {
        roots.push(PathBuf::from(lib));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for sub in EXE_PROBE_SUBS {
                roots.push(exe_dir.join(sub));
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        for sub in HOME_PROBE_SUBS {
            roots.push(PathBuf::from(&home).join(".huzi").join(sub));
        }
    }
    roots
}

/// 根集合内找首个 `std/lib.hz`。
pub(super) fn find_std_lib(roots: &[PathBuf]) -> Option<PathBuf> {
    for root in roots {
        for rel in STD_LIB_RELS {
            let p = root.join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// `huzi.toml` 文本 -> `lib_entry`/`lib` 值(无依赖的最小解析,失败为 `None`)。
fn parse_lib_entry(content: &str) -> Option<String> {
    for line in content.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("lib_entry").or_else(|| line.strip_prefix("lib")) else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}
