# Huzc 测试目录

回归入口是 `test.sh`：构建编译器后调用原生 runner（`huzc test test/cases`）执行全部用例，退出码透传。
本目录的断言规则（stdout 快照、负例 `.expect`、超时上限）全部由原生 runner 实现，`test.sh` 只做构建与门禁编排。交互式示例（`10_guess_number_game`）由 runner 跳过。

## 目录

| 目录 | 内容 |
|------|------|
| `cases/` | 正例：顶层 75 个 `.hz` 示例（另 `mods/` 3 个模块文件供 `22_modules`、`25_calculator` 导入），除交互式 `10_guess_number_game` 外全部要编译通过且输出正确 |
| `expected/` | 74 个标准输出快照（`.stdout`），与 74 个非交互正例一一对应，逐字节比对 |
| `neg/` | 负例：必须失败的用例（`*.compile_fail.hz` / `*.runtime_fail.hz`） |
| `neg/expect/` | 每个负例一份 `.expect` 诊断断言，缺文件即该负例判失败 |
| `out/` | 编译产物输出目录（自动生成，不提交） |
| `pkg/` | 包管理器的测试工程（见下） |
| `bench_compare.py` / `bench_baseline.txt` | 性能门禁脚本与历史比值存档 |

## 负例命名

- `*.compile_fail.hz`：编译期必须报错（如类型不匹配、未知函数、Trait 缺方法）
- `*.runtime_fail.hz`：编译通过、运行期必须失败（如除零、数组越界、RC 循环泄漏、`panic`）

## 负例断言（`.expect`）

每个负例在同目录的 `expect/<用例名>.expect` 中写诊断子串断言（如 `neg/expect/vec_oob.expect`），
**文件缺失即该负例判失败**：

```text
# 以 # 开头为注释，空行跳过
stderr_contains: Unknown variable: unknown_xyz   # compile_fail：匹配编译器 stderr
stdout_contains: division by zero                # runtime_fail：匹配程序 stdout
```

匹配规则：先删除 `\r`，再逐行剔除行尾空白，然后判断实际输出是否**包含**该子串（不是整行相等）。
断言只锁诊断里稳定的部分 —— 行号列号、数组长度、变体列表等动态量一律不写入。
失败按性质分类：`FAIL(neg-missing-expect)` 缺文件、`FAIL(neg-compile-harness)`/`FAIL(harness)` 编译器无法启动或超时、
`FAIL(neg-compile-output)`/`FAIL(neg-runtime-output)` 子串不匹配。编译上限 60 秒、运行上限 10 秒，超时单独报错而非算作普通失败。
原生 runner（`huzc test`）执行这套断言；`test.sh` 是它的薄壳（`cargo build` + 调用 runner），不再自行判定用例。

## `pkg/` 子工程

包管理器的测试夹具，由 `crates/huzc/src/pkg/` 的 Rust 单测调用，不经过 `test.sh`：

| 工程 | 测什么 |
|------|--------|
| `app/` | 最简场景：单个本地依赖 `my_math 1.0.0`，含落盘的 `vendor/` 样板 |
| `app_multi/` | 版本求解：`^1.0.0` 在 `1.0.0` / `1.2.0` 中选最高满足版 `1.2.0` |
| `app_diamond/` | 冲突报错：左右两条依赖分别要求 `shared` 的 `1.0.0` 与 `2.0.0`，无共同版本直接失败 |
| `fixtures/` | 假包仓库：`my_math`（单版本）、`my_math_multi`（多版本）、`diamond`（菱形依赖的左右包与共享包） |
