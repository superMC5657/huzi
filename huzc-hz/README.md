# Huzi 自举编译器原型（`huzc-hz`）

用 Huzi 自身编写的分阶段编译器组件（词法 → 语法 → AST/求值 → LLVM 文本 IR），与 Rust 版参考编译器 `huzc` 做全自动结果比对与契约校验。

## 目录结构

```text
huzc-hz/
├── crates/                 # 自举源码子包
│   ├── hzlex/              # 词法分析器
│   ├── hzparse/            # 递归下降语法分析器
│   ├── hzast/              # AST 建模、Tree-Walking 求值与 Canonical JSON
│   └── hzir/               # LLVM 文本 IR 生成器
├── docs/
│   └── SPEC.md             # 自举子集技术规范（语法 / AST JSON / IR 映射）
├── test/                   # 测试脚本、契约表与样例
│   ├── contract/           # 机读契约表（JSON）与 contract_check.py
│   ├── hzast/              # eval_ref.hz 等求值参考用例
│   ├── hzir/               # IR 测试用例、预期输出与 JSON 夹具
│   └── *_diff.py           # 与 huzc 逐字节比对的测试脚本
└── target/                 # 统一构建输出与临时产物目录
```

## 快速构建与验证

在仓库根目录执行：

```bash
# 1. 构建任意自举子包（产物统一输出到 huzc-hz/target/）
./huzc/target/debug/huzc build --path huzc-hz/crates/hzlex --output huzc-hz/target/hzlex.exe
./huzc/target/debug/huzc build --path huzc-hz/crates/hzparse --output huzc-hz/target/hzparse.exe
./huzc/target/debug/huzc build --path huzc-hz/crates/hzast --output huzc-hz/target/hzast.exe
./huzc/target/debug/huzc build --path huzc-hz/crates/hzir --output huzc-hz/target/hzir.exe

# 2. 运行全量门禁（包含编译器回归、标准库与全部自举比对）
bash check.sh
```

> 详细语法子集、Canonical JSON 形状与 IR 映射约定见 [docs/SPEC.md](docs/SPEC.md)。
