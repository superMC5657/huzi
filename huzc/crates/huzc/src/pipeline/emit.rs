use huzc::cli::Args;
use huzc::load_modules;
use huzi_codegen::CodeGen;
use inkwell::context::Context;
use std::fs;
use std::path::Path;

use crate::die;
use crate::linker::link;
use crate::paths::{OutputPaths, path_to_str};

use super::front::{parse_source, read_source};

/// 编译单个 Huzi 源码文件并生成可执行文件。
pub(crate) fn compile_source_file(args: &Args) -> OutputPaths {
    let input = match &args.input {
        Some(i) => i,
        None => {
            eprintln!("error: either a subcommand (e.g. 'run', 'fmt') or '--input <file.hz>' is required");
            std::process::exit(1);
        }
    };

    // 发布模式静默运行：不输出过程日志，错误仍输出至 stderr。
    let quiet = args.release;

    let source = read_source(input);
    let mut program = parse_source(&source, quiet);

    // 解析 import:内置模块直接注册,文件模块递归加载(去重 + 防循环)。
    let base_dir = Path::new(input)
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let imported = load_modules(&mut program, &base_dir);

    // [3/5] Compiling
    if !quiet {
        println!("[3/5] Compiling...");
    }
    let context = Context::create();
    let mut codegen = CodeGen::new(&context, "huzi");
    if args.debug {
        // 调试模式:以规范化的绝对路径作为编译单元源文件。
        // 去掉 canonicalize 产生的 `\\?\` 前缀,否则 gdb/lldb 按此路径
        // 找不到源文件。
        let source_path = fs::canonicalize(input)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| input.clone());
        let source_path = source_path
            .strip_prefix(r"\\?\")
            .map(|s| s.to_string())
            .unwrap_or(source_path);
        codegen.enable_debug_info(&source_path);
    }
    for module in &imported {
        let module_path = module.path.as_deref().map(|p| p.to_string_lossy().into_owned());
        let module_path = module_path
            .as_deref()
            .map(|p| p.strip_prefix(r"\\?\").map(|s| s.to_string()).unwrap_or_else(|| p.to_string()));
        codegen.add_module(&module.name, module.program.as_ref(), module_path.as_deref());
    }
    if let Err(e) = codegen.compile(&program) {
        die(huzi_error::render(&e, &source, "Compile error"));
    }

    let paths = OutputPaths::new(&args.effective_output()).unwrap_or_else(|e| die(e));
    emit_and_link(&paths, &codegen, args, quiet);

    let generated = if args.emit_ir {
        &paths.ll_path
    } else {
        &paths.exe_path
    };
    if !quiet {
        // 纯 ASCII 前缀:避免 Windows 控制台 GBK/CP936 代码页下 `✓` 显示为乱码。
        println!("[ok] {} generated successfully!", generated.display());
    }

    paths
}

/// 执行校验、优化、目标文件生成与链接流程。
fn emit_and_link(paths: &OutputPaths, codegen: &CodeGen, args: &Args, quiet: bool) {
    paths.ensure_parent_dirs().unwrap_or_else(|e| die(e));

    // [4/5] Verifying
    if !quiet {
        println!("[4/5] Verifying...");
    }
    if let Err(e) = codegen.verify_detailed() {
        let ir_hint = match write_ir(codegen, &paths.ll_path) {
            Ok(()) => format!("\n(dumped failing LLVM IR to {})", paths.ll_path.display()),
            Err(_) => String::new(),
        };
        die(format!(
            "Error: LLVM module verification failed (this is a compiler bug){}\n{}",
            ir_hint, e
        ));
    }

    // 优化阶段：当 `--emit-ir` 时先运行优化再写 `.ll`；正常编译路径把优化与目标文件
    // 生成合并在单次 `TargetMachine` 内执行（level 0 保持未优化以提速并保留调试行号）。
    let opt_level = args.effective_opt_level();
    if args.emit_ir {
        if opt_level > 0 {
            optimize_ir(codegen, opt_level, args.release, quiet);
        } else if let Err(e) = codegen.configure_host_target() {
            die(format!("Error configuring host target: {}", e.message()));
        }
        if !quiet {
            println!("[5/5] Writing LLVM IR...");
        }
        write_ir(codegen, &paths.ll_path).unwrap_or_else(|e| die(e));
        return;
    }

    // 阶段 5/5: 进程内优化（若 level > 0）并生成目标文件，随后链接为可执行文件
    if opt_level == 0 && !quiet {
        println!("[5/5] Generating executable...");
    }
    if let Err(e) = codegen.optimize_and_emit_object(
        &paths.obj_path,
        opt_level,
        !args.release,
        || {
            if !quiet {
                println!("  [opt] -O{} optimization applied", opt_level);
                println!("[5/5] Generating executable...");
            }
        },
    ) {
        die(format!("Error generating object file: {}", e.message()));
    }
    if !quiet {
        println!("  Linking to executable...");
    }
    link(paths, args.linker, args.debug, quiet).unwrap_or_else(|e| die(e));

    // 清理中间产物文件
    let _ = fs::remove_file(&paths.obj_path);
}

/// 在校验失败时将 LLVM IR 写盘，以便排查编译器问题。
fn write_ir(codegen: &CodeGen, ll_path: &Path) -> Result<(), String> {
    let ll_str = path_to_str(ll_path)?;
    codegen
        .write_ir_to_file(ll_str)
        .map_err(|e| format!("Error writing IR: {}", e))
}

/// 在内存中运行 LLVM 新 Pass 管理器优化流水线（仅在 level > 0 时调用）。
/// 流水线 `default<Olevel>` 即 `opt -O<level>` 的默认流水线。
/// `verify_each` 仅开发模式显式 `--opt-level` 时开启（release 关闭以提速）。
fn optimize_ir(codegen: &CodeGen, level: u8, release: bool, quiet: bool) {
    if let Err(e) = codegen.optimize(level, !release) {
        die(format!("Error running optimization passes: {}", e));
    }
    if !quiet {
        println!("  [opt] -O{} optimization applied", level);
    }
}
