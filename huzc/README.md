# Huzc — Huzi 官方编译器

`huzc` 是 Huzi 语言的官方参考编译器，用 Rust 编写，后端基于 LLVM-23 生成原生机器代码。

## 项目结构

```
huzc/
├── crates/
│   ├── huzc/           # 命令行入口：参数解析、编译编排、链接
│   ├── huzi-lexer/     # 词法分析：源码转 Token 流
│   ├── huzi-parser/    # 语法分析：Token 流转 AST
│   ├── huzi-ast/       # AST 与类型定义
│   ├── huzi-resolve/   # 模块解析：搜索顺序表、路径拼接与纯探查（无 IO）
│   ├── huzi-codegen/   # 代码生成：AST 转 LLVM IR（含内置函数与运行时）
│   ├── huzi-error/     # 错误诊断：报错渲染与修复建议
│   └── huzi-lsp/       # 语言服务：诊断、补全、跳转、悬停
├── test/               # 特性示例、输出快照与负例
└── test.sh             # 回归门禁薄壳：cargo build + 调用原生 runner
```

## 快速开始

LLVM 23.1 工具链由仓库根的 `pixi.toml` 统一管理。推荐在仓库根通过 `pixi` 执行，或先 `pixi shell` 进入环境后再切到 `huzc/` 目录执行：

```bash
# 仓库根一键构建与全量门禁
pixi run build
pixi run test
pixi run check

# 或进入 pixi shell 后在 huzc/ 目录内执行
pixi shell
cd huzc
cargo build --workspace                                # 构建编译器（debug）
cargo build --workspace --release                      # 构建编译器（release）
./target/debug/huzc run test/cases/01_variables_ops.hz # 一键编译并运行单源文件
./target/debug/huzc test test/cases                    # 原生跨平台测试运行器
./target/debug/huzc fmt --check test/cases             # 语法树格式化门禁检查
```

提交前在仓库根跑 `pixi run check`（或在 `pixi shell` 内跑 `SKIP_BENCH=1 bash check.sh` 跳过性能、`SKIP_DUMPDIFF=1 bash check.sh` 跳过对拍），一次跑完十二道门禁。

## 文档

- [用户指南]( ../docs/USAGE.md)
- [技术架构](../docs/dev/开发文档.md)
- [项目完成状态](../docs/STATUS.md)
- [编码约定](../AGENTS.md)
