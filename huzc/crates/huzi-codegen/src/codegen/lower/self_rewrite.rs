//! `Self` 改写与 impl 方法提升:将 `impl` 方法转换为顶层函数
//! (修饰为 `TargetType__method`),并把签名与体内的 `Self` 替换为目标类型。
//! (自原 `trait_/mod.rs` 纯搬移,零逻辑变化。)

use super::Lowerer;
use super::super::ModuleCode;
use huzi_ast::*;
use huzi_error::Result;

impl Lowerer {
    pub(super) fn generate_impl_functions(
        &self,
        program: &Program,
        modules: &[ModuleCode],
    ) -> Result<Vec<(FnStmt, Span)>> {
        let mut fns = Vec::new();
        for s in &program.statements {
            if let Stmt::Impl(i) = &s.node {
                for m in &i.methods {
                    let mut desugared = m.clone();
                    desugared.name = format!("{}__{}", i.target_type, m.name);
                    rewrite_self_in_fn(&mut desugared, &i.target_type);
                    fns.push((desugared, s.span));
                }
            }
        }
        for m in modules {
            if let Some(prog) = &m.program {
                for s in &prog.statements {
                    if let Stmt::Impl(i) = &s.node {
                        for m_fn in &i.methods {
                            let mut desugared = m_fn.clone();
                            desugared.name = format!("{}__{}", i.target_type, m_fn.name);
                            rewrite_self_in_fn(&mut desugared, &i.target_type);
                            fns.push((desugared, s.span));
                        }
                    }
                }
            }
        }
        Ok(fns)
    }
}

/// 函数签名与体内的 `Self` 替换为目标类型;收集 impl 方法模板前须先执行,
/// 与原管线生成脱糖函数时的处理一致。
pub(super) fn rewrite_self_in_fn(f: &mut FnStmt, target_type: &str) {
    if let Some(ret) = &mut f.return_type {
        *ret = ret.substitute_self(target_type);
    }
    for p in &mut f.params {
        p.param_type = p.param_type.substitute_self(target_type);
    }
    rewrite_self_in_block(&mut f.body, target_type);
}

fn rewrite_self_in_block(block: &mut Block, target_type: &str) {
    for s in &mut block.statements {
        rewrite_self_in_stmt(&mut s.node, target_type);
    }
}

fn rewrite_self_in_stmt(stmt: &mut Stmt, target_type: &str) {
    match stmt {
        Stmt::Let(l) => {
            if let Some(ann) = &mut l.type_annotation {
                *ann = ann.substitute_self(target_type);
            }
            if let Some(val) = &mut l.value {
                rewrite_self_in_expr(val, target_type);
            }
        }
        Stmt::Expr(e) => rewrite_self_in_expr(&mut e.expr, target_type),
        Stmt::Return(r) => {
            if let Some(val) = &mut r.value {
                rewrite_self_in_expr(val, target_type);
            }
        }
        Stmt::Block(b) => rewrite_self_in_block(b, target_type),
        Stmt::If(i) => {
            rewrite_self_in_expr(&mut i.condition, target_type);
            rewrite_self_in_block(&mut i.then_branch, target_type);
            for (cond, blk) in &mut i.elif_branches {
                rewrite_self_in_expr(cond, target_type);
                rewrite_self_in_block(blk, target_type);
            }
            if let Some(b) = &mut i.else_branch {
                rewrite_self_in_block(b, target_type);
            }
        }
        Stmt::While(w) => {
            rewrite_self_in_expr(&mut w.condition, target_type);
            rewrite_self_in_block(&mut w.body, target_type);
        }
        Stmt::For(f) => {
            match &mut f.source {
                ForSource::Range { start, end } => {
                    rewrite_self_in_expr(start, target_type);
                    rewrite_self_in_expr(end, target_type);
                }
                ForSource::Array(arr) => rewrite_self_in_expr(arr, target_type),
            }
            rewrite_self_in_block(&mut f.body, target_type);
        }
        Stmt::Defer(d) => rewrite_self_in_stmt(&mut d.node, target_type),
        _ => {}
    }
}

fn rewrite_self_in_expr(expr: &mut Expr, target_type: &str) {
    match expr {
        Expr::StructLiteral(s) => {
            if s.name == "Self" {
                s.name = target_type.to_string();
            }
            for (_, val) in &mut s.fields {
                rewrite_self_in_expr(val, target_type);
            }
        }
        Expr::EnumConstruct(e) => {
            if e.enum_name == "Self" {
                e.enum_name = target_type.to_string();
            }
            for a in &mut e.args {
                rewrite_self_in_expr(a, target_type);
            }
        }
        Expr::MethodCall(mc) => {
            rewrite_self_in_expr(&mut mc.receiver, target_type);
            for a in &mut mc.arguments {
                rewrite_self_in_expr(a, target_type);
            }
        }
        Expr::Call(c) => {
            rewrite_self_in_expr(&mut c.callee, target_type);
            for a in &mut c.arguments {
                rewrite_self_in_expr(a, target_type);
            }
        }
        Expr::Binary(b) => {
            rewrite_self_in_expr(&mut b.left, target_type);
            rewrite_self_in_expr(&mut b.right, target_type);
        }
        Expr::Unary(u) => rewrite_self_in_expr(&mut u.operand, target_type),
        Expr::Assign(a) => {
            rewrite_self_in_expr(&mut a.target, target_type);
            rewrite_self_in_expr(&mut a.value, target_type);
        }
        Expr::ArrayIndex(a) => {
            rewrite_self_in_expr(&mut a.array, target_type);
            rewrite_self_in_expr(&mut a.index, target_type);
        }
        Expr::ArrayLiteral(elems) | Expr::TupleLiteral(elems) => {
            for e in elems {
                rewrite_self_in_expr(e, target_type);
            }
        }
        Expr::BoxAlloc(inner) => rewrite_self_in_expr(inner, target_type),
        Expr::FieldAccess(f) => rewrite_self_in_expr(&mut f.base, target_type),
        Expr::If(i) => rewrite_self_in_if_expr(i, target_type),
        Expr::Match(m) => rewrite_self_in_match_expr(m, target_type),
        Expr::FString(fs) => {
            for a in &mut fs.args {
                rewrite_self_in_expr(a, target_type);
            }
        }
        _ => {}
    }
}

/// 条件表达式内的 `Self` 改写。
/// (自 `rewrite_self_in_expr` 提炼,纯搬移,零逻辑变化。)
fn rewrite_self_in_if_expr(i: &mut IfExpr, target_type: &str) {
    rewrite_self_in_expr(&mut i.condition, target_type);
    rewrite_self_in_block(&mut i.then_branch, target_type);
    rewrite_self_in_block(&mut i.else_branch, target_type);
}

/// match 表达式内的 `Self` 改写:scrutinee/守卫/臂体。
/// (自 `rewrite_self_in_expr` 提炼,纯搬移,零逻辑变化。)
fn rewrite_self_in_match_expr(m: &mut MatchExpr, target_type: &str) {
    rewrite_self_in_expr(&mut m.scrutinee, target_type);
    for arm in &mut m.arms {
        if let Some(guard) = &mut arm.guard {
            rewrite_self_in_expr(guard, target_type);
        }
        rewrite_self_in_block(&mut arm.body, target_type);
    }
}
