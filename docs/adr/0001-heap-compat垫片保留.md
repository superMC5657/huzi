# 0001 heap-compat 垫片保留

- 状态：已接受

## 背景

`huzc/crates/huzi-codegen/src/codegen/heap/` 收拢堆所有权后，
`heap/layout.rs`、`heap/retain.rs`、`heap/scope.rs` 的实现均为
`pub(super)`（如 `heap_alloc_box_impl`、`heap_rc_query_impl`、
`heap_register_impl`、`heap_drop_*_impl`），仅堆内可见。

## 决定

保留 `heap/mod.rs` 的 6 个创建/查询兼容包装作为可见性桥：

- `heap_alloc_box_cell` / `heap_alloc_vec_buffer`
- `heap_realloc_vec_buffer`
- `heap_load_weak` / `heap_ref_count` / `heap_weak_count`

域外调用方（`expr.rs`、`expr_place/*`、`builtins_*`、`map_*`、
`stmt/mod.rs` 等）经 `rc.rs` / `drop.rs` / `boxed/alloc.rs`
垫片跨过单接缝；句柄生命周期严格走 5 操作
（`acquire_handle` / `alias_handle` / `move_handle` /
`drop_scope` / `exempt_return`）。

## 后果

- 正面：不放宽堆私有实现的可见性；删除包装反而要把 impl 提为更宽可见性，更差。
- 代价：多一层薄委托（零行为差异）。
- 重访触发：堆外再无旧名调用（垫片零引用）且全仓确认时，方可删除垫片；实现侧放宽可见性永不作为替代方案。
- 后续演进注：原 `rc.rs` 与 `drop.rs` 中的旧垫片已随调用方迁移清理（`rc.rs` 已删除），当前仅保留 `heap/mod.rs` 6 个包装及 `boxed/alloc.rs`。
