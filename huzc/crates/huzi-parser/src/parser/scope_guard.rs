use super::Parser;
use huzi_error::Result;

/// 作用域守卫：拥有 `in_function` / `in_defer` / 泛型形参栈的不变式。
///
/// 各语法分类文件只经 [`Parser::guard`] 只读检查、不再直读写裸 flag；
/// 写入一律经 [`Parser::with_function`] / [`Parser::with_defer`] /
/// [`Parser::with_type_params`] RAII 闭包（进出成对，`Err` 路径亦恢复），
/// 保证 `parse_recoverable` 跨语句续解时状态不泄漏。
pub(super) struct ScopeGuard {
    in_function: bool,
    in_defer: bool,
    type_params: Vec<String>,
}

impl ScopeGuard {
    pub(super) fn new() -> Self {
        Self {
            in_function: false,
            in_defer: false,
            type_params: Vec::new(),
        }
    }

    pub(super) fn is_in_function(&self) -> bool {
        self.in_function
    }

    pub(super) fn is_in_defer(&self) -> bool {
        self.in_defer
    }

    pub(super) fn is_type_param(&self, name: &str) -> bool {
        self.type_params.iter().any(|p| p == name)
    }
}

impl Parser {
    /// 只读窄接缝：返回作用域守卫的共享借用。
    pub(super) fn guard(&self) -> &ScopeGuard {
        &self.scope
    }

    /// RAII：闭包体内 `in_function = true`，退出（含 `Err`）恢复旧值。
    pub(super) fn with_function<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let prev = std::mem::replace(&mut self.scope.in_function, true);
        let res = f(self);
        self.scope.in_function = prev;
        res
    }

    /// RAII：闭包体内 `in_defer = true`，退出（含 `Err`）恢复旧值。
    pub(super) fn with_defer<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let prev = std::mem::replace(&mut self.scope.in_defer, true);
        let res = f(self);
        self.scope.in_defer = prev;
        res
    }

    /// RAII：闭包体内压入泛型形参，退出（含 `Err`）按计数弹出。
    pub(super) fn with_type_params<T>(
        &mut self,
        params: &[String],
        f: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let count = params.len();
        self.scope.type_params.extend(params.iter().cloned());
        let res = f(self);
        let new_len = self.scope.type_params.len().saturating_sub(count);
        self.scope.type_params.truncate(new_len);
        res
    }
}
