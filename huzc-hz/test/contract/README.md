# Contract（Canonical JSON / eval / parse-stats / 管线阶段 契约唯一机读家）

本目录是三处回声（Rust `huzc`、Huzi 自举、Python 对拍脚本）共享契约的**唯一机读家**。
所有值逐字派生自当前代码（见“来源”），未重设计；行为冻结，改值即改字节。

## 本目录拥有的（6 表 + 1 校验器）

- `escapes.json`：Canonical JSON 转义表（仅 5 种：`"` `\` `\n` `\r` `\t`）。
- `key_order.json`：Canonical JSON 键序（30 形紧凑无空白，末尾单 LF 由 `print` 带）。
- `vector_ids.json`：合成向量 ID（`ast` 36 向量 + `eval` 20 行名前缀 + `unknown_id` 双非零探针）。
- `corpus.json`：语料清单（133 文件，顺序与 `corpus.hz` 一致）/ fd==corpus 覆盖域 /
  parser 4 内置负例 / parse-ast 内置正超例 / hzir 3 对拍 + 5 模板用例。
- `split_lines.json`：行切分规则 + 十六进制向量（参照本为 `dump_diff.py split_lines`）。
- `pipeline.json`：管线深模块（lex→parse→parse_ast→symbols_json→symbols_eval→lower 六阶段的表/适配器/计数 + P1 探针引用；`neg_json` 为 `check.sh` P3 超集 JSON 的逐字抄录归家）。
- `contract_check.py`：唯一校验器（表↔生产者一致 + 三回声字节一致 + `agree.pipeline.*` 六阶段锁），`check.sh [11/10]` 调用它。

## 保持冻结的（不在此改）

- Canonical JSON 字节、转义集、键序、向量/语料 ID、STATUS.md P0–P4 范围。
- `*.hz` 源码、fixtures/expected 输出、`huzc/crates/**`（Rust 侧无编译期文件 IO，
  故 Rust 代码不动，由校验器覆盖）。
- `split_lines` 语义（二进制安全，不 strip；禁 `diff --strip-trailing-cr`/sed 改写）。

## 适配器（机械引用，未改值未改行为；阶段划分见 `pipeline.json[stages]`）

- `huzc-hz/crates/hzlex/dump_diff.py` ← `split_lines.json[vectors]`（lex 阶段；启动即验五向量同效，删 contract 则 FAIL；无其他硬编码常量）
- `huzc-hz/crates/hzparse/parse_diff.py` ← `corpus.json[coverage, negatives]`（parse 阶段；语料清单仍读 `corpus.hz` 本体，防假绿）
- `huzc-hz/crates/hzparse/parse_ast_diff.py` ← `corpus.json[parse_ast_builtin]`（parse_ast 阶段）
- `huzc-hz/crates/hzast/ast_diff.py` ← `vector_ids.json[ast, unknown_id]`（symbols_json 阶段；`UNKNOWN_ID` 单源自表）
- `huzc-hz/crates/hzast/eval_diff.py` ← `vector_ids.json[eval]`（symbols_eval 阶段）
- `huzc-hz/crates/hzir/hzir_diff.py` ← `corpus.json[hzir]`（lower 阶段；期望字节仍在 `expected/*.stdout` 与 `json/*.json` 原位，contract 只 pin 清单）
- Rust `huzc/crates/huzc/src/ast_json/*` 未动（`include_str!` 有摩擦风险，零警告优先），由校验器覆盖。

## 校验器门禁说明（verbatim.* 已退役）

校验器曾含 `verbatim.*` 五门禁（正则搜 `git HEAD` 源码硬编码字面量，与表逐字
比对，作迁移等值证明）。ica-4 本体把五脚本改为从表加载后，HEAD 再无字面量
可搜，门禁按构造提交后永不过（commit-fragile），故已移除。等值性由执行门禁
承接：`exec.*`（双侧运行字节断言）+ `agree.*`（三方一致，含 `agree.pipeline.*`
六阶段锁：阶段/计数/适配器/P1 探针/`lex_gate`/`unknown_id`）+ `oracle.*`（三回声），
它们对活二进制断言，覆盖与 verbatim 相同的取值。三态语义冻结，新增只落在 `agree.pipeline.*`。

## 来源（派生链，校验器逐项执行 prefer executing）

- 转义：`ast_json/mod.rs escape`、`hzast/src/json.hz json_escape` 的实际输出（`expr_str_esc` 双侧运行比对）。
- 键序：`--ast-json-test` 36 向量 + 文件模式整程序的实际输出逐层键序断言（双侧）。
- 向量/行名：`ast_diff.py IDS`、`eval_diff.py names`、`eval_ref.hz`/`dump.hz` 行前缀（运行 + 解析）。
- 语料：`corpus.hz` 正则清单、`parse_diff.py expected_files` fd 枚举（运行三方一致）。
- 换行：五脚本 `split_lines` 文本一致 + 十六进制向量执行 + `check.sh` P3 内联段一致
 （`parse_diff.py` 操作解码后 `str`，无此函数，不在列）。
- 管线：pipeline.json 六阶段声明与各表计数一致 + 适配器文件存在 + P1 正/超/neg_json 与 check.sh P3EOF 同值 + dump_diff 启动门静默过 + ast_diff.UNKNOWN_ID 同值（agree.pipeline.*, 删 contract 则各适配器加载即 FAIL）。
