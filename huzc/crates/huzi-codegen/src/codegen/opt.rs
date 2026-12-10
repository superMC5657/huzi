//! 进程内 LLVM IR 优化与目标文件生成：替代原外部 `opt` 与 `llc` 调用。
//!
//! 流水线 `default<Olevel>` 即 `opt -O<level>` 运行的新 Pass 管理器默认流水线
//! （已含寄存器提升/内联/常量折叠/CSE），目标代码直接由 `TargetMachine::write_to_file`
//! 在进程内生成 `.obj`/`.o`，彻底摆脱外部 `opt`/`llc` 命令行依赖。

use super::CodeGen;
use huzi_error::{HuziError, Result};
use inkwell::OptimizationLevel;
use inkwell::passes::PassBuilderOptions;
use inkwell::targets::{
    CodeModel, FileType, InitializationConfig, RelocMode, Target, TargetMachine,
};
use std::path::Path;

/// 将 huzc 优化级别(0-3)映射为 LLVM TargetMachine 优化等级。
/// 0 级（开发模式与 `-g`）映射为 `OptimizationLevel::None`，与原 `llc -O0` 一致。
fn llvm_opt_level(level: u8) -> OptimizationLevel {
    match level {
        0 => OptimizationLevel::None,
        1 => OptimizationLevel::Less,
        2 => OptimizationLevel::Default,
        _ => OptimizationLevel::Aggressive,
    }
}

/// 将 huzc 优化级别映射为新 Pass 管理器流水线字符串,
/// 与 `opt -O<level>` 运行的默认流水线一致。
/// 注:不可写成 `mem2reg,default<O2>`——顶层为模块流水线,裸函数 Pass 名会
/// 使解析器误入函数 Pass 上下文而报错 `unknown function pass 'default<O2>'`
/// (已用 opt-18 / opt-23 实测确认);默认流水线本身已含 mem2reg 等价变换。
fn pipeline_for(level: u8) -> String {
    match level {
        0 | 1 => "default<O1>".to_string(),
        2 => "default<O2>".to_string(),
        _ => "default<O3>".to_string(),
    }
}

/// 初始化当前宿主机架构的 LLVM 原生目标、目标信息、汇编打印器与机器码后端。
fn init_native_target() -> Result<()> {
    Target::initialize_native(&InitializationConfig {
        base: true,
        info: true,
        asm_printer: true,
        asm_parser: false,
        disassembler: false,
        machine_code: true,
    })
    .map_err(|e| HuziError::new_global(format!("Error initializing native LLVM target: {}", e)))
}

impl<'ctx> CodeGen<'ctx> {
    /// 构建宿主机 `TargetMachine`，并将对应的 `TargetTriple` 与 `DataLayout` 写入模块。
    /// `level > 0` 时启用宿主 CPU 与指令集特性（等价于原 `llc --mcpu=native`），
    /// `level == 0` 时跳过特征探测以加速开发编译。
    fn create_host_target_machine(&self, level: u8) -> Result<TargetMachine> {
        init_native_target()?;
        let triple = TargetMachine::get_default_triple();
        let target = Target::from_triple(&triple)
            .map_err(|e| HuziError::new_global(format!("Error: no LLVM target for triple: {}", e)))?;
        let (cpu, features) = if level > 0 {
            let cpu_name = TargetMachine::get_host_cpu_name();
            let feat_str = TargetMachine::get_host_cpu_features();
            (
                cpu_name.to_str().unwrap_or("generic").to_string(),
                feat_str.to_str().unwrap_or("").to_string(),
            )
        } else {
            (String::new(), String::new())
        };
        let machine = target
            .create_target_machine(
                &triple,
                &cpu,
                &features,
                llvm_opt_level(level),
                RelocMode::PIC,
                CodeModel::Default,
            )
            .ok_or_else(|| HuziError::new_global("Error: failed to create LLVM target machine"))?;
        self.module.set_triple(&triple);
        self.module
            .set_data_layout(&machine.get_target_data().get_data_layout());
        Ok(machine)
    }

    /// 对指定 `TargetMachine` 运行新 Pass 管理器优化流水线。
    fn run_passes_with_machine(
        &self,
        machine: &TargetMachine,
        level: u8,
        verify_each: bool,
    ) -> Result<()> {
        if level == 0 {
            return Ok(());
        }
        let options = PassBuilderOptions::create();
        options.set_verify_each(verify_each);
        self.module
            .run_passes(&pipeline_for(level), machine, options)
            .map_err(|e| HuziError::new_global(format!("Error running optimization passes: {}", e)))
    }

    /// 为当前模块写入宿主机 `TargetTriple` 与 `DataLayout`
    /// （供 `--emit-ir` 在 `-O0` 下输出完整靶机头信息）。
    pub fn configure_host_target(&self) -> Result<()> {
        let _ = self.create_host_target_machine(0)?;
        Ok(())
    }

    /// 在内存中对当前模块运行优化流水线。
    /// `level` 为 0 时直接返回 Ok(不触碰模块);否则按级别运行
    /// `default<Olevel>`。`verify_each` 为 true 时每个 Pass 后校验
    /// (开发模式显式 `--opt-level` 用 true,release 用 false 提速)。
    pub fn optimize(&self, level: u8, verify_each: bool) -> Result<()> {
        if level == 0 {
            return Ok(());
        }
        let machine = self.create_host_target_machine(level)?;
        self.run_passes_with_machine(&machine, level, verify_each)
    }

    /// 校验目标路径并调用 `TargetMachine::write_to_file` 输出目标文件。
    fn write_object_with_machine(&self, machine: &TargetMachine, path: &Path) -> Result<()> {
        machine
            .write_to_file(&self.module, FileType::Object, path)
            .map_err(|e| HuziError::new_global(format!("Error emitting object file: {}", e)))
    }

    /// 校验输出路径为合法 UTF-8（避免 inkwell 内部 `.expect` panic）。
    fn validate_object_path(path: &Path) -> Result<()> {
        if path.to_str().is_none() {
            return Err(HuziError::new_global(format!(
                "Object output path is not valid UTF-8: {}",
                path.to_string_lossy()
            )));
        }
        Ok(())
    }

    /// 在进程内直接将当前 LLVM 模块编译输出为平台目标文件（`.obj`/`.o`）。
    /// `level` 控制后端指令选择/寄存器分配优化等级（0 为 `-O0`），不额外重跑 IR Pass。
    pub fn emit_object_file(&self, path: &Path, level: u8) -> Result<()> {
        Self::validate_object_path(path)?;
        let machine = self.create_host_target_machine(level)?;
        self.write_object_with_machine(&machine, path)
    }

    /// 单次创建宿主机 `TargetMachine`，串联执行 IR 优化（`level > 0`）与目标文件生成。
    /// 优化完成后触发 `on_optimized` 回调，便于调用方在输出目标文件前打印进度。
    pub fn optimize_and_emit_object<F>(
        &self,
        path: &Path,
        level: u8,
        verify_each: bool,
        on_optimized: F,
    ) -> Result<()>
    where
        F: FnOnce(),
    {
        Self::validate_object_path(path)?;
        let machine = self.create_host_target_machine(level)?;
        if level > 0 {
            self.run_passes_with_machine(&machine, level, verify_each)?;
            on_optimized();
        }
        self.write_object_with_machine(&machine, path)
    }
}
