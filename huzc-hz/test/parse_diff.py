#!/usr/bin/env python3
# parse_diff.py —— huzc --dump-parse-stats 与自举 hzparse 的九维对拍。
#
# 用法:
#   python huzc-hz/crates/hzparse/parse_diff.py <huzc-bin> <hzparse-bin>
# 例如 (仓库根):
#   python huzc-hz/crates/hzparse/parse_diff.py ./huzc/target/debug/huzc ./huzc-hz/crates/hzparse/hzparse
#
# 对拍口径 (冻结 + P2-a 增补):
#   成功文件: Rust 侧 stdout 单行 `fns=.. ... depth=..` 须与 hzparse 侧
#     `ok <path> fns=.. ... depth=..` 的统计段逐字节一致。
#   失败文件: 两侧须同为非零退出, 且首错行列 `L:C` 一致 (消息可不同)。
#     Rust 侧从 stdout+stderr 提 `parse-error L:C`/`lex-error L:C` 或
#     `line L, column C`; hzparse 侧提行尾 `L:C`。
#     P2-a 起 hzparse 侧行尾附 `(errors=N)` 仅记录后续错误计数不判
#     (防幽灵 diff:只比首错 L:C,后续错误只计数)。
#   语料清单只认 huzc-hz/crates/hzparse/src/corpus.hz (仓库根相对路径),
#   另加 4 个内置负例 (残缺输入) 验首错行列。
#   首步做覆盖率校验: 文件系统真相 (fd -e hz 等价枚举, 见 expected_files)
#   与 corpus 条数/集合逐项一致, 不等即 FAIL(防加了新 .hz 却忘更新
#   corpus 的假绿)。覆盖域: huzc/test/cases 顶层 + mods, huzi-src 全量,
#   huzc-hz/crates/hzlex/src, examples/task_engine/src, huzc-hz/crates/hzast 全量;
#   neg/pkg/bench/hzir/hzparse 自身按冻结边界排除在外。
#   内置负例临时文件只放仓库树内
#   (huzc-hz/crates/hzparse/target/tmp/parse_diff_neg/，已被 **/target/ 忽略)，
#   不用系统 Temp。
#
# 退出码: 用法/路径错误返回 2; 全部 PASS 返回 0; 有 FAIL 返回 1.

import os
import re
import subprocess
import sys


def _contract_file(name):
    # 契约唯一机读家见 huzc-hz/contract/README.md；本表须与之同值（contract_check.py 锁死）。
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(here, "contract", name)


def _contract_load(name):
    import json
    with open(_contract_file(name), encoding="utf-8") as f:
        return json.load(f)


# 覆盖域 / 内置负例机读家 huzc-hz/contract/corpus.json（语料清单仍读 corpus.hz 本体，防假绿）；管线阶段见 pipeline.json[parse]，本脚本为该阶段适配器。
SPEC = _contract_load("corpus.json")
NEGATIVES = SPEC["negatives"]


def repo_root_of(script_path):
    return os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(script_path))))


def load_corpus(repo):
    path = os.path.join(repo, "huzc-hz", "crates", "hzparse", "src", "corpus.hz")
    with open(path, encoding="utf-8") as f:
        txt = f.read()
    return re.findall(r'"([^"]+\.hz)"', txt)


def expected_files(repo):
    out = []
    cov = SPEC["coverage"]
    cases = os.path.join(repo, cov["cases_top"])
    for f in sorted(os.listdir(cases)):
        if f.endswith(".hz") and os.path.isfile(os.path.join(cases, f)):
            out.append(cov["cases_top"] + "/" + f)
    mods = os.path.join(repo, cov["cases_mods"])
    if os.path.isdir(mods):
        for f in sorted(os.listdir(mods)):
            if f.endswith(".hz"):
                out.append(cov["cases_mods"] + "/" + f)
    for root_rel in cov["walk_roots"]:
        base = os.path.join(repo, *root_rel.split("/"))
        for dp, dns, fns in os.walk(base):
            dns[:] = sorted(d for d in dns if d not in cov["exclude_dirs"])
            for f in sorted(fns):
                if f.endswith(".hz"):
                    full = os.path.join(dp, f)
                    out.append(os.path.relpath(full, repo).replace(os.sep, "/"))
    return sorted(out)


def check_coverage(repo, files):
    expected = expected_files(repo)
    exp_set, got_set = set(expected), set(files)
    if exp_set == got_set:
        print("coverage: %d files (fd == corpus)" % len(files))
        return True
    print(
        "FAIL(coverage): fd=%d corpus=%d" % (len(expected), len(files)),
        file=sys.stderr,
    )
    for p in sorted(exp_set - got_set):
        print("FAIL(coverage-missing): %s" % p)
    for p in sorted(got_set - exp_set):
        print("FAIL(coverage-extra): %s" % p)
    return False


def extract_stats_rust(out):
    for line in out.splitlines():
        line = line.strip()
        if line.startswith("fns="):
            return line
    return ""


def extract_stats_hz(out):
    for line in out.splitlines():
        line = line.strip()
        if line.startswith("ok "):
            parts = line.split(" ", 2)
            if len(parts) == 3:
                return parts[2]
    return ""


def extract_loc(text):
    m = re.search(r"(?:parse-error|lex-error)\s+(\d+):(\d+)", text)
    if m:
        return (int(m.group(1)), int(m.group(2)))
    m = re.search(r"at line (\d+), column (\d+)", text)
    if m:
        return (int(m.group(1)), int(m.group(2)))
    m = re.search(r"(\d+):(\d+)\s*$", text.strip())
    if m:
        return (int(m.group(1)), int(m.group(2)))
    m = re.search(r"(\d+):(\d+)", text)
    if m:
        return (int(m.group(1)), int(m.group(2)))
    return None


def extract_errors_count(text):
    m = re.search(r"\(errors=(\d+)\)", text)
    if m:
        return int(m.group(1))
    return None


def run_one(huzc, hzparse, path):
    pa = subprocess.run(
        [huzc, "--dump-parse-stats", "-i", path], capture_output=True, text=True
    )
    pb = subprocess.run([hzparse, path], capture_output=True, text=True)
    ra_out = (pa.stdout or "") + (pa.stderr or "")
    rb_out = (pb.stdout or "") + (pb.stderr or "")
    if pa.returncode == 0 and pb.returncode == 0:
        sa = extract_stats_rust(pa.stdout or "")
        sb = extract_stats_hz(pb.stdout or "")
        if sa and sa == sb:
            return (True, "PASS: %s" % path)
        return (False, "FAIL(diff): %s rust=%r hz=%r" % (path, sa[:80], sb[:80]))
    if pa.returncode != 0 and pb.returncode != 0:
        la = extract_loc(ra_out)
        lb = extract_loc(rb_out)
        if la is not None and la == lb:
            hz_n = extract_errors_count(rb_out)
            if hz_n is None:
                return (True, "PASS(neg): %s %d:%d" % (path, la[0], la[1]))
            return (True, "PASS(neg): %s %d:%d hz_errors=%d" % (path, la[0], la[1], hz_n))
        return (False, "FAIL(negloc): %s rust=%r hz=%r" % (path, la, lb))
    return (False, "FAIL(status): %s rust_rc=%d hz_rc=%d" % (path, pa.returncode, pb.returncode))


def run_negatives(huzc, hzparse, repo):
    cases = NEGATIVES
    tmpdir = os.path.join(repo, "huzc-hz", "target", "tmp", "parse_diff_neg")
    os.makedirs(tmpdir, exist_ok=True)
    ok = fail = 0
    for i, src in enumerate(cases):
        name = os.path.join(tmpdir, "neg%d.hz" % i)
        with open(name, "w", encoding="utf-8", newline="\n") as f:
            f.write(src)
        try:
            passed, msg = run_one(huzc, hzparse, name)
        finally:
            try:
                os.unlink(name)
            except OSError:
                pass
        print("%s [neg%d]" % (msg, i))
        if passed:
            ok += 1
        else:
            fail += 1
    return (ok, fail)


def main(argv):
    if len(argv) != 3:
        print("usage: parse_diff.py <huzc-bin> <hzparse-bin>", file=sys.stderr)
        return 2
    huzc, hzparse = argv[1], argv[2]
    for p in (huzc, hzparse):
        if not (os.path.isfile(p) and os.access(p, os.X_OK)):
            print("FAIL: binary not found/executable: %s" % p, file=sys.stderr)
            return 2
    repo = repo_root_of(argv[0])
    files = load_corpus(repo)
    if not check_coverage(repo, files):
        return 1
    passed = failed = 0
    for rel in files:
        full = os.path.join(repo, rel)
        if not os.path.isfile(full):
            print("FAIL(missing): %s" % rel)
            failed += 1
            continue
        ok, msg = run_one(huzc, hzparse, full)
        print(msg)
        if ok:
            passed += 1
        else:
            failed += 1
    nok, nfail = run_negatives(huzc, hzparse, repo)
    passed += nok
    failed += nfail
    print("-----------------------------")
    print("%d passed, %d failed (total %d)" % (passed, failed, passed + failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
