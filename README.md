# Huzi 仓库中文入口

Huzi 是一种简洁、强类型、注重人体工学的静态编译型编程语言，语法风格类似 Python，后端基于 LLVM-23 生成高效原生机器代码。

## 模块一览

| 模块 | 路径 | 说明 |
|------|------|------|
| 编译器与工具链 | `huzc/` | 官方参考编译器 |
| 自举标准库 | `huzi-src/` | 用 Huzi 自身编写的标准库 |
| 编辑器支持 | `editors/` | VS Code 插件等编辑器支持 |
| 自举编译器原型 | `huzc-hz/` | 用 Huzi 编写的 hzlex/hzparse/hzast/hzir 自举组件与对拍门禁 |
| 综合示例 | `examples/` | 综合业务示例工程（如 `task_engine`） |
| 项目文档 | `docs/` | 用户手册与技术文档 |

## 快速开始

仓库使用 `pixi`（[pixi.toml](pixi.toml)）统一管理 Windows / Linux / macOS 的 LLVM 23.1 工具链（`llvmdev`、`llvm-tools`、`clang`、`lld`）。以下命令都在仓库根执行：

```bash
# 0. 首次安装 LLVM 23 工具链环境
pixi install

# 1. 构建编译器（等价于在 pixi 环境中执行 cargo build --manifest-path huzc/Cargo.toml --workspace）
pixi run build

# 2. 运行工作区单元测试
pixi run test

# 3. 一键跑完全部门禁（Windows/Linux 通用）
pixi run check

# 4. 或进入已激活 LLVM 23 环境的交互终端后直接跑 cargo / huzc
pixi shell
cargo build --manifest-path huzc/Cargo.toml --workspace --release
./huzc/target/debug/huzc run huzc/test/cases/01_variables_ops.hz
```

| 阶段 | 内容 |
|------|------|
| [1/12] 编译器回归 | 构建 + 示例与负例测试（`huzc/test.sh`） |
| [2/12] 标准库自测 | 自举标准库自测（`huzi-src/test.sh`） |
| [3/12] 格式化门禁 | 检查示例代码格式（`huzc fmt --check huzc/test/cases`） |
| [4/12] 性能抽查 | release 性能相对 Rust -O 不超过 2.0x |
| [5/12] 词法对拍 | `huzc --dump-tokens` vs 自举 `hzlex` 逐字节一致 |
| [6/12] 语法对拍 | `huzc --dump-parse-stats` vs 自举 `hzparse` 统计与首错对拍 |
| [7/12] AST 对拍 | `huzc --ast-json-test` vs 自举 `hzast --dump-json` 37 项对拍 |
| [8/12] 求值对拍 | `huzc` 原生编译 vs 自举 `hzast --dump-eval` 20 行对拍 |
| [9/12] 前端落盘对拍 | `huzc --dump-ast-json` vs `hzparse --dump-ast-json` P1 子集对拍 |
| [10/12] P3 文件模式 | `hzast --dump-json -i` P3 文件模式回环与回归 |
| [11/12] IR 对拍 | `huzc` 直编译 vs 自举 `hzir` 13 模板 + 3 JSON-lower 对拍 |
| [12/12] 契约门禁 | Canonical JSON / 管线六表三方一致性校验（`contract_check.py`） |

> 如在 `pixi shell` 内直接执行，Windows 用户请使用 Git Bash 跑 `bash check.sh`（或直接用 `pixi run check`，已自动定位 Git Bash）；在 Windows 与 Ubuntu/WSL 共享同一仓库目录时，建议在 Ubuntu 侧配置 `~/.pixi/config.toml` 开启 `detached-environments = true` 避免 `.pixi/` 互相覆盖。

## 文档导航

- [用户指南与语法速查](docs/USAGE.md)
- [项目完成状态](docs/STATUS.md)
- [编码与重构约定](AGENTS.md)
- [编译器工程说明](huzc/README.md)
- [标准库分层架构](huzi-src/README.md)
- [编辑器支持清单](editors/README.md)
