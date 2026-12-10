# Huzi 仓库中文入口

Huzi 是一种简洁、强类型、注重人体工学的静态编译型编程语言，语法风格类似 Python，后端基于 LLVM-23 生成高效原生机器代码。

## 模块一览

| 模块 | 路径 | 说明 |
|------|------|------|
| 编译器与工具链 | `huzc/` | 官方参考编译器 |
| 自举标准库 | `huzi-src/` | 用 Huzi 自身编写的标准库 |
| 编辑器支持 | `editors/` | VS Code 插件等编辑器支持 |
| 自举示例 | `examples/` | 用 Huzi 重写的词法器等示例 |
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
| [1/5] 编译器回归 | 构建 + 示例与负例测试 |
| [2/5] 标准库自测 | 自举标准库自测 |
| [3/5] 格式化门禁 | 检查示例代码格式 |
| [4/5] 性能抽查 | release 性能相对 Rust -O 不超过 2.0x |
| [5/5] 自举对拍 | huzc --dump-tokens vs 自举 hzlex 逐字节一致 |

> 如在 `pixi shell` 内直接执行，Windows 用户请使用 Git Bash 跑 `bash check.sh`（或直接用 `pixi run check`，已自动定位 Git Bash）；在 Windows 与 Ubuntu/WSL 共享同一仓库目录时，建议在 Ubuntu 侧配置 `~/.pixi/config.toml` 开启 `detached-environments = true` 避免 `.pixi/` 互相覆盖。

## 文档导航

- [用户指南与语法速查](docs/USAGE.md)
- [项目完成状态](docs/STATUS.md)
- [编码与重构约定](AGENTS.md)
- [编译器工程说明](huzc/README.md)
- [标准库分层架构](huzi-src/README.md)
- [编辑器支持清单](editors/README.md)
