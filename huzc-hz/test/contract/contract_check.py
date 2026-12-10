#!/usr/bin/env python3
# contract_check.py —— Canonical JSON / eval / parse-stats 契约门禁（huzc-hz/test/contract 六表的唯一校验器）。
#
# 用法（仓库根）:
#   python huzc-hz/test/contract/contract_check.py
#   HUZC_BIN=... HZAST_BIN=... HZPARSE_BIN=... python huzc-hz/test/contract/contract_check.py
#
# 校验内容（执行优先于解析）:
#   (a) 六表与实际生产者一致：转义/键序对双侧二进制实际输出断言；
#       向量 ID / 行名 / 语料与 Rust、Huzi、Python 三侧来源三方一致；
#       split_lines 七处文本一致并执行十六进制向量；
#       管线深模块 pipeline.json 声明的 lex→parse→symbols→lower 六阶段与各表/适配器一致。
#   (b) 三回声字节一致：直接运行 ast_diff.py / eval_diff.py / parse_diff.py（rc 须 0）。
#
# 三态语义（冻结）：exec.*（双侧运行字节断言）+ agree.*（三方一致，含 agree.pipeline.*）
# + oracle.*（三回声）。新增只落在 agree.pipeline.*，不动既有三态。
#
# 退出码: 全部 PASS 返回 0；任一 FAIL 返回 1。仅 Python 3 标准库，无新依赖。

import importlib.util
import json
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
CONTRACT_DIR = os.path.join(REPO, "huzc-hz", "test", "contract")
TMP_DIR = os.path.join(REPO, "huzc-hz", "target", "tmp", "contract_check")

FAILED = []


def note(ok, name, detail=""):
    print("%s: %s%s" % ("PASS" if ok else "FAIL", name, (" " + detail) if detail else ""))
    if not ok:
        FAILED.append(name)


def load(name):
    with open(os.path.join(CONTRACT_DIR, name), encoding="utf-8") as f:
        return json.load(f)


def run(argv, cwd=REPO):
    return subprocess.run(argv, capture_output=True, cwd=cwd)


def split_lines(raw):
    # 本地参照实现（须与 split_lines.json vectors 一致；各 diff 脚本由第 7 项校验）。
    parts = raw.split(b'\n')
    if parts and parts[-1] == b'':
        parts.pop()
    if parts and all(p.endswith(b'\r') for p in parts):
        parts = [p[:-1] for p in parts]
    return parts


def exe_default(rel):
    suf = ".exe" if os.name == "nt" else ""
    return os.path.join(REPO, rel + suf)


def resolve_huzc():
    env = os.environ.get("HUZC_BIN", "")
    cands = []
    if env:
        cands.append(env if os.path.isabs(env) else os.path.join(REPO, env))
    cands.append(exe_default(os.path.join("huzc", "target", "debug", "huzc")))
    cands.append(exe_default(os.path.join("huzc", "target", "release", "huzc")))
    for c in cands:
        if os.path.isfile(c):
            return c
    return None


def build_boot(huzc, proj_rel, out):
    r = run([huzc, "build", "--path", proj_rel, "--output", out])
    if r.returncode != 0:
        return None
    for cand in (out, out + ".exe"):
        if os.path.isfile(cand):
            return cand
    return None


def resolve_binaries():
    huzc = resolve_huzc()
    if huzc is None:
        note(False, "binaries", "huzc missing (先跑 check.sh [1/12] 或 cargo build)")
        return None
    hzast = os.environ.get("HZAST_BIN", "") or exe_default(os.path.join("huzc-hz", "target", "hzast"))
    hzparse = os.environ.get("HZPARSE_BIN", "") or exe_default(os.path.join("huzc-hz", "target", "hzparse"))
    hzast = hzast if os.path.isabs(hzast) else os.path.join(REPO, hzast)
    hzparse = hzparse if os.path.isabs(hzparse) else os.path.join(REPO, hzparse)
    hzast = build_boot(huzc, os.path.join("huzc-hz", "crates", "hzast"), hzast)
    if hzast is None:
        note(False, "binaries", "hzast build failed")
        return None
    hzparse = build_boot(huzc, os.path.join("huzc-hz", "crates", "hzparse"), hzparse)
    if hzparse is None:
        note(False, "binaries", "hzparse build failed")
        return None
    note(True, "binaries", "huzc=%s" % os.path.relpath(huzc, REPO))
    return (huzc, hzast, hzparse)


def check_shapes():
    esc = load("escapes.json")["table"]
    pairs = sorted((ord(e["source"]), e["escaped"]) for e in esc)
    want = sorted([(0x22, '\\"'), (0x5C, '\\\\'), (0x0A, '\\n'), (0x0D, '\\r'), (0x09, '\\t')])
    note(pairs == want, "tables.escapes", "5 pairs" if pairs == want else repr(pairs))
    order = load("key_order.json")["order"]
    want_kinds = {"num", "bool", "str", "var", "bin", "un", "call", "tuple", "array",
                  "index", "enum", "try", "struct", "struct_field", "field", "method",
                  "fstring", "match", "arm", "closure", "variant", "type", "let",
                  "assign", "if", "while", "return", "print", "expr", "fn", "prog"}
    note(set(order) == want_kinds, "tables.key_order",
         "31 shapes" if set(order) == want_kinds else repr(sorted(set(order) ^ want_kinds)))
    note(order.get("prog") == ["fns", "main"] and order.get("arm") == ["pattern", "guard", "body"],
         "tables.key_order.spots")
    vec = load("vector_ids.json")
    note(len(vec["ast"]) == 36 and len(set(vec["ast"])) == 36, "tables.vector_ids.ast",
         "%d ids" % len(vec["ast"]))
    note(len(vec["eval"]) == 20 and len(set(vec["eval"])) == 20
         and all(n.endswith("=") for n in vec["eval"]), "tables.vector_ids.eval",
         "%d names" % len(vec["eval"]))
    corp = load("corpus.json")
    note(len(corp["corpus_files"]) == 133 and len(set(corp["corpus_files"])) == 133,
         "tables.corpus.files", "%d files" % len(corp["corpus_files"]))
    note(len(corp["negatives"]) == 4 and len(corp["hzir"]["cases"]) == 3
         and len(corp["hzir"]["templates"]) == 5, "tables.corpus.groups")
    spec = load("split_lines.json")
    note(isinstance(spec["rule"], str) and len(spec["vectors"]) == 5, "tables.split_lines")


def check_escapes_exec(huzc, hzast):
    table = {e["source"]: e["escaped"] for e in load("escapes.json")["table"]}
    raw = 'a"b\\c\nd\te\rf'
    expect = b'{"kind":"str","value":"' + "".join(table.get(c, c) for c in raw).encode() + b'"}'
    ok = True
    for tag, binary, args in (("rust", huzc, [huzc, "--ast-json-test", "expr_str_esc"]),
                              ("hz", hzast, [hzast, "--dump-json", "expr_str_esc"])):
        r = run(args)
        lines = split_lines(r.stdout or b"")
        if r.returncode != 0 or len(lines) != 1 or lines[0] != expect:
            ok = False
            print("  escape.%s rc=%s got=%r" % (tag, r.returncode, (lines[:1] or [b""])[:1]))
    note(ok, "exec.escapes", "expr_str_esc == table-computed bytes (both sides)")


def shape_of(obj):
    if isinstance(obj, dict):
        if "kind" in obj:
            return obj["kind"]
        keys = sorted(obj.keys())
        if keys == ["body", "name", "params"]:
            return "fn"
        if keys == ["fns", "main"]:
            return "prog"
        if keys == ["name", "value"]:
            return "struct_field"
        if keys == ["body", "guard", "pattern"]:
            return "arm"
    return None


def assert_shape(obj, order):
    shape = shape_of(obj)
    if shape is None or shape not in order:
        return False
    if list(obj.keys()) != order[shape]:
        return False
    for v in obj.values():
        if isinstance(v, dict):
            if not assert_shape(v, order):
                return False
        elif isinstance(v, list):
            for item in v:
                if isinstance(item, dict) and not assert_shape(item, order):
                    return False
    return True


def check_keyorder_exec(huzc, hzast):
    order = load("key_order.json")["order"]
    vec = load("vector_ids.json")
    ok = True
    for vid in vec["ast"]:
        ra = run([huzc, "--ast-json-test", vid])
        rb = run([hzast, "--dump-json", vid])
        la, lb = split_lines(ra.stdout or b""), split_lines(rb.stdout or b"")
        good = ra.returncode == 0 and rb.returncode == 0 and len(la) == 1 and len(lb) == 1
        good = good and la[0] == lb[0]
        try:
            good = good and assert_shape(json.loads(la[0].decode("utf-8")), order)
        except ValueError:
            good = False
        if not good:
            ok = False
            print("  keyorder.%s rust_rc=%d hz_rc=%d" % (vid, ra.returncode, rb.returncode))
    for bad in (run([huzc, "--ast-json-test", vec["unknown_id"]]),
                run([hzast, "--dump-json", vec["unknown_id"]])):
        if bad.returncode == 0:
            ok = False
    note(ok, "exec.key_order", "36 vectors key-order + bytes equal, unknown dual-nonzero")


def check_filemode_exec(huzc, hzast):
    order = load("key_order.json")["order"]
    os.makedirs(TMP_DIR, exist_ok=True)
    pos = os.path.join(TMP_DIR, "contract_pos.hz")
    with open(pos, "w", encoding="utf-8", newline="\n") as f:
        f.write(load("corpus.json")["parse_ast_builtin"]["pos_src"])
    ra = run([huzc, "--dump-ast-json", "-i", pos])
    la = split_lines(ra.stdout or b"")
    ok = ra.returncode == 0 and len(la) == 1
    try:
        ok = ok and assert_shape(json.loads(la[0].decode("utf-8")), order)
    except ValueError:
        ok = False
    if ok:
        js = os.path.join(TMP_DIR, "contract_pos.json")
        with open(js, "wb") as f:
            f.write(ra.stdout or b"")
        rb = run([hzast, "--dump-json", "-i", js])
        lb = split_lines(rb.stdout or b"")
        ok = rb.returncode == 0 and len(lb) == 1 and lb[0] == la[0]
    note(ok, "exec.filemode", "prog/fn shapes + hz file-mode byte-equal")


def import_script(dir_rel, name):
    path = os.path.join(REPO, dir_rel, name + ".py")
    spec = importlib.util.spec_from_file_location("contract_%s" % name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def check_three_way():
    vec = load("vector_ids.json")
    corp = load("corpus.json")
    ast_diff = import_script(os.path.join("huzc-hz", "test"), "ast_diff")
    note(list(ast_diff.IDS) == vec["ast"], "agree.vector_ids.ast",
         "ast_diff.IDS == table")
    eval_diff = import_script(os.path.join("huzc-hz", "test"), "eval_diff")
    note(list(eval_diff.EVAL_NAMES) == vec["eval"], "agree.vector_ids.eval",
         "eval_diff.EVAL_NAMES == table")
    with open(os.path.join(REPO, "huzc-hz", "test", "hzast", "eval_ref.hz"), encoding="utf-8") as f:
        ref_names = re.findall(r'"([A-Za-z_]+)=', f.read())
    seen, ordered = set(), []
    for n in ref_names:
        if n not in seen:
            seen.add(n)
            ordered.append(n + "=")
    note(ordered == vec["eval"], "agree.vector_ids.eval_ref", "eval_ref.hz prefixes == table")
    parse_diff = import_script(os.path.join("huzc-hz", "test"), "parse_diff")
    with open(os.path.join(REPO, "huzc-hz", "crates", "hzparse", "src", "corpus.hz"), encoding="utf-8") as f:
        hz_list = re.findall(r'"([^"]+\.hz)"', f.read())
    note(hz_list == corp["corpus_files"], "agree.corpus.corpus_hz", "corpus.hz == table")
    note(parse_diff.load_corpus(REPO) == corp["corpus_files"], "agree.corpus.loader")
    note(sorted(parse_diff.expected_files(REPO)) == sorted(corp["corpus_files"]),
         "agree.corpus.fd", "fd == corpus (%d)" % len(corp["corpus_files"]))
    note(list(parse_diff.NEGATIVES) == corp["negatives"], "agree.corpus.negatives")
    past = import_script(os.path.join("huzc-hz", "test"), "parse_ast_diff")
    note(past.POS_SRC == corp["parse_ast_builtin"]["pos_src"]
         and past.NEG_SRC == corp["parse_ast_builtin"]["neg_src"],
         "agree.corpus.parse_ast_builtin")
    hzir = import_script(os.path.join("huzc-hz", "test"), "hzir_diff")
    note([list(c) for c in hzir.CASES] == corp["hzir"]["cases"]
         and [list(c) for c in hzir.TEMPLATE_CASES] == corp["hzir"]["templates"],
         "agree.corpus.hzir")


def norm_fn(src):
    return "\n".join(line.rstrip() for line in src.strip().splitlines())


def check_split_lines():
    mods = [
        import_script(os.path.join("huzc-hz", "test"), "dump_diff"),
        import_script(os.path.join("huzc-hz", "test"), "ast_diff"),
        import_script(os.path.join("huzc-hz", "test"), "eval_diff"),
        import_script(os.path.join("huzc-hz", "test"), "parse_ast_diff"),
        import_script(os.path.join("huzc-hz", "test"), "hzir_diff"),
    ]
    # 注：parse_diff.py 操作解码后 str，无 split_lines，不在五脚本之列。
    import inspect
    texts = [norm_fn(inspect.getsource(m.split_lines)) for m in mods]
    note(all(t == texts[0] for t in texts), "agree.split_lines.five")
    with open(os.path.join(REPO, "check.sh"), encoding="utf-8") as f:
        sh = f.read()
    m = re.search(r"<<'P3EOF'[^\n]*\n(.*)\nP3EOF", sh, re.S)
    f2 = re.search(r"def split_lines\(raw\):\n(?:.*\n)*?    return parts\n", m.group(1)) if m else None
    note(f2 is not None and norm_fn(f2.group(0)) == texts[0], "agree.split_lines.check_sh")
    spec = load("split_lines.json")
    ok = True
    for v in spec["vectors"]:
        want = [bytes.fromhex(h) for h in v["out_hex"]]
        for m2 in mods:
            if m2.split_lines(bytes.fromhex(v["in_hex"])) != want:
                ok = False
    note(ok, "agree.split_lines.vectors", "%d vectors x 5 impls" % len(spec["vectors"]))


# 注：verbatim.* 门禁已移除（ica-4 后续修复）。该组门禁曾用正则在 `git HEAD`
# 源码中搜硬编码字面量并与 JSON 表逐字比对，以证明“表值 == 迁移前字面量”。
# 但 ica-4 本体已把五脚本改为从表加载（`_contract_load`），提交后 HEAD 再无
# 字面量可搜——门禁按构造必然失败（提交前过、提交后永不过），属 commit-fragile。
# 迁移等值性证明在重构当时已成立，现由执行门禁承接同值验证（exec.* 双侧运行
# 字节断言 + agree.* 三方一致 + oracle.* 三回声），它们对活二进制断言而非死字面量。

def check_pipeline():
    pipe = load("pipeline.json")
    stages = pipe.get("stages", {})
    note(set(stages) == {"lex", "parse", "parse_ast", "symbols_json", "symbols_eval", "lower"},
         "agree.pipeline.stages", ",".join(sorted(stages)))
    corp = load("corpus.json")
    vec = load("vector_ids.json")
    split = load("split_lines.json")
    ok_counts = (
        stages.get("lex", {}).get("count", {}).get("split_vectors") == len(split["vectors"]) == 5
        and stages.get("lex", {}).get("count", {}).get("corpus_files") == len(corp["corpus_files"]) == 133
        and stages.get("parse", {}).get("count", {}).get("corpus_files") == len(corp["corpus_files"]) == 133
        and stages.get("parse", {}).get("count", {}).get("negatives") == len(corp["negatives"]) == 4
        and stages.get("symbols_json", {}).get("count", {}).get("ast") == len(vec["ast"]) == 36
        and stages.get("symbols_eval", {}).get("count", {}).get("eval") == len(vec["eval"]) == 20
        and stages.get("lower", {}).get("count", {}).get("cases") == len(corp["hzir"]["cases"]) == 3
        and stages.get("lower", {}).get("count", {}).get("templates") == len(corp["hzir"]["templates"]) == 5
    )
    note(ok_counts, "agree.pipeline.counts", "lex5/corpus133/neg4/ast36/eval20/hzir3+5")
    adapters = [stages[k].get("adapter", "") for k in
                ("lex", "parse", "parse_ast", "symbols_json", "symbols_eval", "lower")]
    ok_ad = all(a and os.path.isfile(os.path.join(REPO, *a.split("/"))) for a in adapters)
    note(ok_ad, "agree.pipeline.adapters", "%d adapters" % len(adapters))
    with open(os.path.join(REPO, "check.sh"), encoding="utf-8") as f:
        sh = f.read()
    m_pos = re.search(r'POS_SRC\s*=\s*"([^"]+)"', sh)
    m_neg = re.search(r'NEG_SRC\s*=\s*"([^"]+)"', sh)
    m_js = re.search(r"NEG_JSON\s*=\s*'([^']+)'", sh)
    ok_probes = (
        m_pos is not None and m_neg is not None and m_js is not None
        and m_pos.group(1) == corp["parse_ast_builtin"]["pos_src"]
        and m_neg.group(1) == corp["parse_ast_builtin"]["neg_src"]
        and m_js.group(1) == pipe["probes"]["neg_json"]
        and pipe["probes"]["pos_src_ref"] == "corpus.json:parse_ast_builtin.pos_src"
        and pipe["probes"]["neg_src_ref"] == "corpus.json:parse_ast_builtin.neg_src"
    )
    note(ok_probes, "agree.pipeline.p1_probes", "pos/neg/neg_json == check.sh P3EOF")
    try:
        dump_mod = import_script(os.path.join("huzc-hz", "test"), "dump_diff")
        dump_mod.check_contract_single_source()
        ok_dump = True
    except Exception as e:
        ok_dump = False
        print("  pipeline.dump_gate %s" % e)
    note(ok_dump, "agree.pipeline.lex_gate", "dump_diff split gate silent-pass")
    try:
        ast_mod = import_script(os.path.join("huzc-hz", "test"), "ast_diff")
        ok_unk = ast_mod.UNKNOWN_ID == vec["unknown_id"]
    except Exception:
        ok_unk = False
    note(ok_unk, "agree.pipeline.unknown_id", "ast_diff.UNKNOWN_ID == table")


def check_oracles(huzc, hzast, hzparse):
    scripts = [
        ("ast", os.path.join(REPO, "huzc-hz", "test", "ast_diff.py"), [huzc, hzast]),
        ("eval", os.path.join(REPO, "huzc-hz", "test", "eval_diff.py"), [huzc, hzast]),
        ("parse", os.path.join(REPO, "huzc-hz", "test", "parse_diff.py"), [huzc, hzparse]),
    ]
    for tag, script, bins in scripts:
        r = run([sys.executable, script] + bins)
        tail = (r.stdout or b"").decode("utf-8", "replace").strip().splitlines()[-1:]
        note(r.returncode == 0, "oracle.%s" % tag, (tail or ["rc=%d" % r.returncode])[0][:80])


def main():
    check_shapes()
    bins = resolve_binaries()
    if bins is None:
        print("-----------------------------")
        print("contract_check: FAIL")
        return 1
    huzc, hzast, hzparse = bins
    check_escapes_exec(huzc, hzast)
    check_keyorder_exec(huzc, hzast)
    check_filemode_exec(huzc, hzast)
    check_three_way()
    check_split_lines()
    check_pipeline()
    check_oracles(huzc, hzast, hzparse)
    print("-----------------------------")
    if FAILED:
        print("contract_check: %d FAIL (%s)" % (len(FAILED), ", ".join(FAILED)))
        return 1
    print("contract_check: all pass")
    return 0


if __name__ == "__main__":
    sys.exit(main())
