//! 限定名助手。Huzi 的 `mod::fn(args)` 限定调用与 `Enum::Variant(args)`
//! 枚举构造在 AST 中同形(`EnumConstruct`),签名收录、类型推导与
//! 代码生成分派都必须按同一形状拼键与回退,集中在此防止各处拼写漂移。
//! 拼接单一定義于 `huzi_resolve`,此处薄包装保留原路径。

/// `prefix::name` 键拼接(模块限定与枚举构造共用)。
pub(super) fn qualified(prefix: &str, name: &str) -> String {
    huzi_resolve::qualified(prefix, name)
}

/// 限定名的末段裸名:`result::is_ok` → `is_ok`;无 `::` 时原样返回。
pub(super) fn bare_name(name: &str) -> &str {
    huzi_resolve::bare_name(name)
}
