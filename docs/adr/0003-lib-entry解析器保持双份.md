# 0003 lib-entry 解析器保持双份

- 状态：已接受

## 背景

`huzc/src/modules/resolve.rs::manifest_lib_entry` 经完整
`huzc/src/pkg/manifest.rs::parse_manifest`（节感知、注释/`[package]`
节内 `lib_entry`/`lib`）解析；`huzi-lsp/src/stditems/roots.rs`
用最小行解析 `parse_lib_entry`（逐行 `lib_entry`/`lib = value`，
无节概念）。二者在边缘输入下行为不同。

## 决定

- 两份解析器各自保留，逐字节同行为胜，不强行统一。
- 共享收敛到两处：`huzi-resolve/src/tables.rs` 的顺序表
 （`STEM_CANDIDATES`、`HUZI_SRC_SUBS`、`EXE_PROBE_SUBS`、
  `HOME_PROBE_SUBS`、`STD_LIB_RELS`）与无 IO 纯探查原语
  `huzi-resolve/src/probe.rs`（`probe_entry_file` /
  `resolve_in_roots` / `prefer_locked`，`Fs::lib_entry_of` 注入）。
- 各调用方的搜索顺序组合故意不同并冻结：huzc 侧
  `resolve_module_full`（相对→标准库→包）与 LSP 侧
  `module_file_roots` + `imports/mod.rs::resolve_module_path`
  各按存量顺序组装共享表，不对齐。

## 后果

- 正面：边缘清单行为零漂移；单测在 `huzi-resolve` 锁表顺序（`tables_keep_frozen_order`）。
- 代价：解析器双份维护，改动需双侧核对。
- 重访触发：出现双方逐字节一致的等价证明 + 全量回归对拍时，方可合并解析器；搜索顺序组合仍保持冻结。
