//! 纯入口探查(无 IO):顺序与各适配器存量语义一致,文件系统经 [`Fs`] 注入。
//!
//! - `probe_entry_file`:直连 `<root>/<file>` → `<stem>/huzi.toml` 的
//!   `lib_entry`(解析器由调用方经 [`Fs::lib_entry_of`] 注入)→
//!   [`STEM_CANDIDATES`](crate::STEM_CANDIDATES)。
//! - `resolve_in_roots`:点分名转相对路径后逐根试探(LSP 侧同语义)。
//! - `prefer_locked`:锁选定版本前置,其余保持调用方既有顺序。

use std::path::{Path, PathBuf};

use super::names::{bind_name, import_to_rel};
use super::tables::STEM_CANDIDATES;

/// 注入的文件系统视图:适配器以 `std::fs`/内存闭包实现,本模块不做任何 IO。
///
/// 具名字段(而非同类型并列参数),避免 `is_file`/`is_dir` 错位。
pub struct Fs<'a> {
    /// 路径为文件时为真。
    pub is_file: &'a dyn Fn(&Path) -> bool,
    /// 路径为目录时为真。
    pub is_dir: &'a dyn Fn(&Path) -> bool,
    /// 读文本文件,失败为 `None`。
    pub read_text: &'a dyn Fn(&Path) -> Option<String>,
    /// 清单文本 -> 库入口相对路径,失败为 `None`(各适配器保留自家解析器)。
    pub lib_entry_of: &'a dyn Fn(&str) -> Option<String>,
}

/// 解析结果携带体:(路径, 来源, 锁版本, 绑定名),调用方不再各自重推。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedModule {
    /// 解析到的模块文件。
    pub path: PathBuf,
    /// 命中来源(相对文件/标准库/包)。
    pub origin: ResolveOrigin,
    /// 经锁选定的版本串(无锁/非包来源为 `None`)。
    pub lock_version: Option<String>,
    /// 符号绑定名(点分 import 名的末段)。
    pub bind_name: String,
}

/// 解析命中来源:相对文件 -> 标准库 -> 包(与既有优先级文字一致)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolveOrigin {
    /// 导入文件同目录或当前工作目录直连。
    RelativeFile,
    /// 标准库根(HUZI_LIB/可执行文件旁/工程相对/`~/.huzi`)。
    StdLib,
    /// 包目录(显式 path/`vendor/`/全局缓存,锁优先)。
    Package,
}

/// 探查单个根下的模块入口文件(直连 → `lib_entry` → 常规候选)。
///
/// 与 `huzc modules/resolve.rs::probe_entry_file` 及
/// `huzi-lsp stditems/roots.rs::probe_entry_file` 同语义,仅 `lib_entry`
/// 解析器不同(由 [`Fs::lib_entry_of`] 注入,各适配器保留原解析器)。
pub fn probe_entry_file(root: &Path, file: &Path, fs: &Fs<'_>) -> Option<PathBuf> {
    let direct = root.join(file);
    if (fs.is_file)(&direct) {
        return Some(direct);
    }
    let stem_dir = root.join(file.with_extension(""));
    if !(fs.is_dir)(&stem_dir) {
        return None;
    }
    let toml_path = stem_dir.join("huzi.toml");
    if (fs.is_file)(&toml_path) {
        if let Some(content) = (fs.read_text)(&toml_path) {
            if let Some(entry) = (fs.lib_entry_of)(&content) {
                let candidate = stem_dir.join(entry);
                if (fs.is_file)(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    for candidate in STEM_CANDIDATES {
        let p = stem_dir.join(candidate);
        if (fs.is_file)(&p) {
            return Some(p);
        }
    }
    None
}

/// 指定根集合内解析模块(纯探查,首个命中返回)。
///
/// 与 `huzi-lsp stditems/roots.rs::resolve_in_roots` 同语义。
pub fn resolve_in_roots(
    import_name: &str,
    roots: &[PathBuf],
    fs: &Fs<'_>,
) -> Option<PathBuf> {
    let file = import_to_rel(import_name);
    for root in roots {
        if let Some(hit) = probe_entry_file(root, &file, fs) {
            return Some(hit);
        }
    }
    None
}

/// 锁版本偏好:锁选定名命中的目录前置,其余保持调用方既有顺序。
///
/// 与 `huzc pkg/resolve.rs::find_in_package_dir` 的“锁优先、缺失回退降序”
/// 同语义:锁目录不存在时顺序不变(无静默升级,冲突仍由上层求解器报错)。
pub fn prefer_locked(mut dirs: Vec<PathBuf>, locked: Option<&str>) -> Vec<PathBuf> {
    if let Some(want) = locked {
        if let Some(pos) = dirs
            .iter()
            .position(|d| d.file_name().and_then(|n| n.to_str()) == Some(want))
        {
            let hit = dirs.remove(pos);
            dirs.insert(0, hit);
        }
    }
    dirs
}

/// 供适配器组装 [`ResolvedModule`]:绑定名单一定義于此,调用方不再重推。
pub fn resolved_bind_name(import_name: &str) -> String {
    bind_name(import_name).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// 内存假 FS:文件表 + 目录表 + 固定 `lib_entry` 行解析(供单测)。
    struct MemFs {
        files: HashMap<PathBuf, String>,
        dirs: HashSet<PathBuf>,
    }

    /// 夹具共用的最小 `lib_entry` 行解析(不捕获环境,行为与 LSP 侧一致)。
    fn mem_lib_entry(text: &str) -> Option<String> {
        text.lines().find_map(|line| {
            let line = line.trim();
            let rest = line
                .strip_prefix("lib_entry")
                .or_else(|| line.strip_prefix("lib"))?;
            let value = rest.trim_start().strip_prefix('=')?;
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            }
        })
    }

    impl MemFs {
        /// 单根探查(闭包借用局部,同一作用域内完成调用)。
        fn probe(&self, root: &Path, file: &Path) -> Option<PathBuf> {
            let is_file = |p: &Path| self.files.contains_key(p);
            let is_dir = |p: &Path| self.dirs.contains(p);
            let read_text = |p: &Path| self.files.get(p).cloned();
            let fs = Fs {
                is_file: &is_file,
                is_dir: &is_dir,
                read_text: &read_text,
                lib_entry_of: &mem_lib_entry,
            };
            probe_entry_file(root, file, &fs)
        }

        /// 多根解析(同上)。
        fn resolve(&self, import_name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
            let is_file = |p: &Path| self.files.contains_key(p);
            let is_dir = |p: &Path| self.dirs.contains(p);
            let read_text = |p: &Path| self.files.get(p).cloned();
            let fs = Fs {
                is_file: &is_file,
                is_dir: &is_dir,
                read_text: &read_text,
                lib_entry_of: &mem_lib_entry,
            };
            resolve_in_roots(import_name, roots, &fs)
        }
    }

    fn fixture() -> MemFs {
        let root = PathBuf::from("/r");
        let mut files = HashMap::new();
        let mut dirs = HashSet::new();
        for d in ["/r", "/r/mods", "/r/mods/greeter", "/r/mods/plain"] {
            dirs.insert(PathBuf::from(d));
        }
        files.insert(root.join("mods/helpers.hz"), "fn add() -> i32 { return 1 }".to_string());
        files.insert(root.join("mods/greeter/huzi.toml"), "[package]\nlib_entry = \"custom.hz\"\n".to_string());
        files.insert(root.join("mods/greeter/custom.hz"), "fn hi() -> i32 { return 1 }".to_string());
        files.insert(root.join("mods/greeter/lib.hz"), "fn other() -> i32 { return 2 }".to_string());
        files.insert(root.join("mods/plain/lib.hz"), "fn go() -> i32 { return 1 }".to_string());
        MemFs { files, dirs }
    }

    #[test]
    fn probe_prefers_direct_file() {
        let fx = fixture();
        let hit = fx.probe(&PathBuf::from("/r"), Path::new("mods/helpers.hz"));
        assert_eq!(hit, Some(PathBuf::from("/r/mods/helpers.hz")));
    }

    #[test]
    fn probe_lib_entry_wins_over_candidates() {
        let fx = fixture();
        let hit = fx.probe(&PathBuf::from("/r"), Path::new("mods/greeter.hz"));
        assert_eq!(hit, Some(PathBuf::from("/r/mods/greeter/custom.hz")));
    }

    #[test]
    fn probe_falls_back_to_stem_candidates() {
        let fx = fixture();
        let hit = fx.probe(&PathBuf::from("/r"), Path::new("mods/plain.hz"));
        assert_eq!(hit, Some(PathBuf::from("/r/mods/plain/lib.hz")));
    }

    #[test]
    fn probe_misses_without_stem_dir() {
        let fx = fixture();
        let hit = fx.probe(&PathBuf::from("/r"), Path::new("mods/missing.hz"));
        assert_eq!(hit, None);
    }

    #[test]
    fn roots_return_first_hit_in_order() {
        let fx = fixture();
        let roots = vec![PathBuf::from("/empty"), PathBuf::from("/r")];
        let hit = fx.resolve("mods.helpers", &roots);
        assert_eq!(hit, Some(PathBuf::from("/r/mods/helpers.hz")));
        assert_eq!(fx.resolve("mods.missing", &roots), None);
    }

    #[test]
    fn locked_version_moves_to_front_without_reorder_of_rest() {
        let dirs = vec![
            PathBuf::from("vendor/p/1.2.0"),
            PathBuf::from("vendor/p/1.0.0"),
            PathBuf::from("vendor/p/0.9.0"),
        ];
        let ordered = prefer_locked(dirs.clone(), Some("1.0.0"));
        assert_eq!(ordered[0], PathBuf::from("vendor/p/1.0.0"));
        assert_eq!(&ordered[1..], &[dirs[0].clone(), dirs[2].clone()]);
        assert_eq!(prefer_locked(dirs.clone(), Some("9.9.9")), dirs);
        assert_eq!(prefer_locked(dirs.clone(), None), dirs);
    }
}
