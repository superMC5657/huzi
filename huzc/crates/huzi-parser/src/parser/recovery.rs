use huzi_lexer::SpannedToken;
use huzi_lexer::Token;

/// 恢复预算：拥有 32-error 上限、表达式深度峰值与同步点策略。
///
/// `parse_recoverable` 循环只经 [`Recovery::should_stop`] 做预算扣减判定、
/// 经 [`Recovery::sync`] 做 resync，二者与深度计数集中一处；
/// `max_expr_depth` 同属预算类，一并归此拥有。
pub(super) struct Recovery {
    depth: usize,
    peak: usize,
}

impl Recovery {
    /// 单次 `parse_recoverable` 最多收集的错误数（防级联误报刷屏）。
    pub(super) const MAX_ERRORS: usize = 32;

    pub(super) fn new() -> Self {
        Self { depth: 0, peak: 0 }
    }

    /// 进入一层表达式：深度 +1 并刷新峰值。
    pub(super) fn enter_expr(&mut self) {
        self.depth += 1;
        if self.depth > self.peak {
            self.peak = self.depth;
        }
    }

    /// 退出一层表达式：深度 -1（与 `enter_expr` 成对）。
    pub(super) fn exit_expr(&mut self) {
        self.depth -= 1;
    }

    /// 当前解析中的表达式嵌套峰值。
    pub(super) fn max_expr_depth(&self) -> usize {
        self.peak
    }

    /// 预算是否耗尽：已收集错误数达到上限即停。
    pub(super) fn should_stop(&self, errors_len: usize) -> bool {
        errors_len >= Self::MAX_ERRORS
    }

    /// 错误同步：跳到下一个 `;` / `}` / EOF 或下一行行首。
    /// 至少前进一步，避免失败语句原地空转。
    pub(super) fn sync(&mut self, tokens: &[SpannedToken], pos: &mut usize) {
        let start = *pos;
        let fail_line = tokens.get(start).map(|t| t.line);
        let is_at_end = |p: usize| {
            p >= tokens.len() || tokens.get(p).map(|t| &t.token) == Some(&Token::Eof)
        };
        while !is_at_end(*pos) {
            let tok = &tokens[*pos].token;
            if matches!(tok, Token::Semi) {
                *pos += 1;
                break;
            }
            if matches!(tok, Token::RBrace) {
                break;
            }
            let line = tokens.get(*pos).map(|t| t.line);
            if line != fail_line {
                break;
            }
            *pos += 1;
        }
        if *pos == start && !is_at_end(*pos) {
            *pos += 1;
        }
    }
}
