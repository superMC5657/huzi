//! Huzi 代码生成库
//!
//! 本 crate 负责将 Huzi AST 生成为 LLVM IR。
//!
//! ## 模块组织
//!
//! - **codegen::mod**: `CodeGen` 结构体、编译入口、作用域管理、公开 API
//! - **codegen::types**: 类型注册/布局、LLVM 类型映射、类型强制转换工具
//! - **codegen::stmt / stmt_branch / stmt_for**: 语句、分支与循环控制流编译
//! - **codegen::expr / expr_binary / expr_place**: 表达式、运算与左值寻址编译
//! - **codegen::lower**: 泛型单态化、Trait 校验/脱糖、实参类型推导与 `format` 降糖
//! - **codegen::heap**: 16 字节双计数 RC 堆管理与 RAII 作用域析构
//! - **codegen::builtins***: prelude 声明与内置函数（I/O、数学、字符串、文件、网络、线程、通道、系统）
//! - **codegen::aggregates / boxed / closure / match_expr / tuples / vec***: 聚合体、智能指针、闭包与容器构造

// codegen 的 emit_*/compile_* 助手常需同时传递 builder、目标 block、LLVM 类型、
// 变量槽等多个上下文参数，数量超过 clippy 默认阈值（7）属该层固有风格，统一放行。
#![allow(clippy::too_many_arguments)]

mod codegen;

pub use codegen::{CodeGen, ModuleCode};

/// 编译器内置模块:import 时不解析文件,`模块::函数` 调用走 builtin 调度。
pub const BUILTIN_MODULES: &[&str] = &["math"];
