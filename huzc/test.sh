#!/bin/bash
# 回归入口:构建编译器后调用原生 runner（`huzc test test/cases`）执行全部用例。
# 断言本身（正例 stdout 快照、负例 `.expect` 诊断子串、编译/运行超时、
# `24_pipe_read` 的标准输入喂料）都由 crates/huzc/src/test_runner 负责,
# 本脚本只保留构建、平台探测与门禁编排,退出码直接透传。
# 运行环境：需要 Bash 环境（cargo build 与平台探测）以及可写的 test/out。
# Windows 用户请在 Git Bash / MSYS2 / WSL 下运行，勿使用纯 PowerShell 或 cmd。
# 平台链接器（如 Windows 的 lld-link/link.exe，Linux/macOS 的 cc/clang/gcc）必须位于 PATH 中（不再依赖外部 llc/opt）。
set -u
cd "$(dirname "$0")" || exit 1

mkdir -p test/out

# 平台自适应:Windows 可执行文件带 .exe 后缀,类 Unix 无后缀。
EXE_SUFFIX=""
case "$(uname -s 2>/dev/null)" in
  MINGW*|MSYS*|CYGWIN*|Windows*) EXE_SUFFIX=".exe" ;;
esac
HUZC="./target/debug/huzc$EXE_SUFFIX"

cargo build --workspace || { echo "BUILD FAILED"; exit 1; }

# 与原生 runner 保持一致的环境变量(用例 env_box_ok 依赖它)。
export HUZI_TEST_ENV="huzi_env_ok"

# 用例执行:原生 runner 自动收集 test/cases 及其相邻的 test/neg,
# 交互式示例 10_guess_number_game 由 runner 自行跳过并计入 skipped。
"$HUZC" test test/cases
status=$?
[ "$status" -eq 0 ] || exit "$status"

if [ "${RUN_BENCH:-0}" = "1" ] || [ "${1:-}" = "--bench" ]; then
  echo "==> 运行性能回归门禁 (bench_compare.py)..."
  PY=""
  for cand in python3 python py; do
    if "$cand" -c "import sys; exit(0 if sys.version_info[0] >= 3 else 1)" >/dev/null 2>&1; then
      PY="$cand"
      break
    fi
  done
  [ -n "$PY" ] || { echo "FAIL: 未检测到有效的 Python 3 环境"; exit 1; }
  "$PY" test/bench_compare.py || { echo "FAIL: 性能回归门禁未通过"; exit 1; }
fi
