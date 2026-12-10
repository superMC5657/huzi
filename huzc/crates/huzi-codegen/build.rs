use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=LLVM_SYS_231_PREFIX");
    println!("cargo:rerun-if-env-changed=LLVM_HOME");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // conda-forge 的 Windows LLVM 23 通过 `llvm-config --system-libs` 要求链接 `zstd.dll.lib`，
    // 而 conda-forge 的 `zstd` 包仅提供 `zstd.lib`。在 Cargo OUT_DIR 中暂存别名副本，避免修改 pixi 环境目录。
    let prefix = env::var_os("LLVM_SYS_231_PREFIX").or_else(|| env::var_os("LLVM_HOME"));
    let Some(prefix) = prefix else {
        return;
    };

    let lib_dir = PathBuf::from(prefix).join("lib");
    if lib_dir.join("zstd.dll.lib").exists() {
        return;
    }

    let zstd_lib = lib_dir.join("zstd.lib");
    if !zstd_lib.exists() {
        return;
    }

    println!("cargo:rerun-if-changed={}", zstd_lib.display());
    if let Some(out_dir) = env::var_os("OUT_DIR") {
        let out_dir = PathBuf::from(out_dir);
        let target_dll_lib = out_dir.join("zstd.dll.lib");
        if !target_dll_lib.exists() {
            fs::copy(&zstd_lib, &target_dll_lib)
                .expect("failed to copy zstd.lib to OUT_DIR/zstd.dll.lib");
        }
        println!("cargo:rustc-link-search=native={}", out_dir.display());
    }
}
