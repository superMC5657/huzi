//! 磁盘模块解析(薄适配器):搜索顺序与报错文案冻结,
//! 顺序表与拼接收拢于 `huzi_resolve`,此处只做 OS 注入与顺序组合。

use std::path::{Path, PathBuf};

use huzi_resolve::{
    EXE_PROBE_SUBS, HOME_PROBE_SUBS, HUZI_SRC_SUBS, Fs, ResolveOrigin, ResolvedModule,
    import_to_rel, resolved_bind_name,
};

/// OS 注入的 FS 视图:`lib_entry` 经完整 `huzi.toml` 解析(节感知),
/// 与旧内联逻辑逐字同语义。
fn os_read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// 清单文本 -> `lib_entry`(完整解析,失败为 `None`)。
fn manifest_lib_entry(content: &str) -> Option<String> {
    crate::pkg::parse_manifest(content).ok().and_then(|m| m.lib_entry)
}

/// 单根探查:直连 → `huzi.toml lib_entry` → 常规候选(经共享纯函数)。
pub(super) fn probe_entry_file(root: &Path, file: &Path) -> Option<PathBuf> {
    let fs = Fs {
        is_file: &|p| p.is_file(),
        is_dir: &|p| p.is_dir(),
        read_text: &os_read_text,
        lib_entry_of: &manifest_lib_entry,
    };
    huzi_resolve::probe_entry_file(root, file, &fs)
}

/// 全量磁盘解析:结果携带(路径, 来源, 锁版本, 绑定名),调用方不再重推。
/// 搜索顺序与报错文案与旧 `resolve_module_file_result` 逐字一致。
pub(super) fn resolve_module_full(
    import_name: &str,
    base_dir: &Path,
) -> Result<ResolvedModule, String> {
    let file = import_to_rel(import_name);
    for dir in [base_dir, Path::new(".")] {
        if let Some(hit) = probe_entry_file(dir, &file) {
            return Ok(ResolvedModule {
                path: hit,
                origin: ResolveOrigin::RelativeFile,
                lock_version: None,
                bind_name: resolved_bind_name(import_name),
            });
        }
    }

    // 标准库根解析 (HUZI_LIB -> 可执行文件旁 ../huzi-src -> 相对路径 -> ~/.huzi)
    if let Some(hit) = resolve_std_module(&file, base_dir) {
        return Ok(ResolvedModule {
            path: hit,
            origin: ResolveOrigin::StdLib,
            lock_version: None,
            bind_name: resolved_bind_name(import_name),
        });
    }

    // 尝试在 vendor/ 或 ~/.huzi/packages/ 中按包解析
    let segs: Vec<&str> = import_name.split('.').collect();
    if !segs.is_empty() {
        let pkg_name = segs[0];
        let sub_segs = &segs[1..];
        if let Some(hit) = crate::pkg::resolve_package_full(pkg_name, sub_segs, base_dir) {
            return Ok(hit);
        }
    }

    Err(format!(
        "Cannot find module '{}': tried {} and {}",
        import_name,
        base_dir.join(&file).display(),
        Path::new(".").join(&file).display()
    ))
}

/// 探查标准库模块文件:
/// 优先级: HUZI_LIB 环境变量 -> 可执行文件相对路径 -> base_dir/工作目录相对路径 -> ~/.huzi/
/// 后缀表收拢于共享 crate,组合顺序与旧版一致。
fn resolve_std_module(file: &Path, base_dir: &Path) -> Option<PathBuf> {
    if let Ok(lib) = std::env::var("HUZI_LIB") {
        if let Some(hit) = probe_entry_file(&PathBuf::from(lib), file) {
            return Some(hit);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for sub in EXE_PROBE_SUBS {
                if let Some(hit) = probe_entry_file(&exe_dir.join(sub), file) {
                    return Some(hit);
                }
            }
        }
    }
    for parent in [base_dir, Path::new(".")] {
        for sub in HUZI_SRC_SUBS {
            if let Some(hit) = probe_entry_file(&parent.join(sub), file) {
                return Some(hit);
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        for sub in HOME_PROBE_SUBS {
            if let Some(hit) =
                probe_entry_file(&PathBuf::from(&home).join(".huzi").join(sub), file)
            {
                return Some(hit);
            }
        }
    }
    None
}
