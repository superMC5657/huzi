# 0002 lower 保持切面分离

- 状态：已接受

## 背景

`huzc/crates/huzi-codegen/src/codegen/lower/` 已把原 `trait_` 与
`generic` 两顺序 pass 融合为一个 `lower` 接口，但逐节点递归
（`desugar_*.rs`、`dispatch.rs`、`walk.rs`、`infer/*`）仍按切面分离。

## 决定

- 不把 trait 父节点逻辑与泛型改写合并到同一递归：trait 侧若观察到
  泛型改写后的名字（如 `mangle.rs::mangle_name` 产出的 `id__i32`），
  诊断文案与分派判定会改变。
- 融合点只在 pass 级：一个 `collect()`、一个语句循环
  （`rewrite()` → `lower_top_statement()`）、一个 `lower()` 接口，
  见 `lower/mod.rs`。
- `collect()` 诊断优先级即实现顺序（`collect_types_and_traits` →
  `validate_and_collect_impls` → `collect_module_templates` →
  `collect_impl_method_templates` → `collect_templates`），已在
  `lower/mod.rs` 注明；接受/拒绝语义不变，多错并存时首错位置可不同。
- `Lowerer::known_types` 取两者并集（泛型侧 `map`/`Map`/`HashMap`
  对 trait 目标检查亦可见）是有意的只放宽接受集。

## 后果

- 正面：诊断稳定，改写顺序可推演；模板体在实例化点幂等补脱糖（见 `instantiate.rs`）。
- 代价：切面文件数不变，阅读时需认准“pass 融合、节点分离”。
- 重访触发：诊断快照格式整体重定时，方可重排 `collect()` 顺序；届时同步更新 `lower/mod.rs` 文档与回归负例。
