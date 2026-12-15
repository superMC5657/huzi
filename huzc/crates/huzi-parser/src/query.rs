//! lex→parse→symbol-collect 共享查询:全文源码 -> (程序, 符号表, 诊断)。
//!
//! 供 `huzc fmt` 与 LSP 复用的前三段入口(词法 → `parse_recoverable` → `collect_symbols`)。
//! `MAX_RECOVERY_ERRORS=32` 与 `synchronize` 语义由
//! [`Parser::parse_recoverable`] 单一定义,此处只做编排,不复制策略。

use huzi_ast::{Program, Symbol, collect_symbols};
use huzi_error::HuziError;
use huzi_lexer::Lexer;

use crate::Parser;

/// 源码文本 -> (程序, 符号表, 诊断列表)。
///
/// - 词法失败:空程序 + 空符号表 + 单条词法诊断(调用方按需吞错或上抛)。
/// - 语法层:固定走 `parse_recoverable`(残缺程序仍保留已成功语句及其符号);
///   需首错即停语义的调用方取首条即可(等价于 [`Parser::parse`])。
pub fn parse_with_symbols(source: &str) -> (Program, Vec<Symbol>, Vec<HuziError>) {
    let tokens = match Lexer::new(source.to_string()).tokenize() {
        Ok(tokens) => tokens,
        Err(err) => {
            return (Program { statements: Vec::new() }, Vec::new(), vec![err]);
        }
    };
    let (program, errors) = Parser::new(tokens).parse_recoverable();
    let symbols = collect_symbols(&program);
    (program, symbols, errors)
}
