//! 前端降低 (Frontend lowering):trait 脱糖与泛型单态化的统一入口。
//!
//! 原 `trait_` 与 `generic` 两个顺序 AST→AST pass 在此融合为一个模块、
//! 一道接缝、一个 `lower` 接口,对外保证输出无模板、无方法调用、无
//! trait/impl 残留。`mangle` 经由 `lower` 统一出口供 `codegen` 内 sibling
//! (`struct_value_guard`、`types`)使用;`subst` 为 `lower` 内部直引
//! (`dispatch`/`instantiate`/`infer` 经 `mangle::`/`subst::` 直径,不经重导出);
//! `codegen::generic` 垫片已退役,不再经由它进入降低管线。
//!
//! 内置签名单源:`builtins::registry::BUILTINS` 为唯一内置签名源,
//! `trait_validate::builtin_fn_return_types` 与 `infer` 推导均薄读出它
//! (值逐行一致,time 除外见 `infer` 注释;别名/方法族见 `trait_validate`,
//! 容器单态化直通见 `dispatch`);
//! `known_types` 初集为两者并集(accept-more-only),见 `INITIAL_KNOWN_TYPES`.
//!
//! 融合只在 pass 级(`collect`→`rewrite`→`emit`,见下):`desugar_*.rs`、
//! `dispatch`、`walk`、`infer/*` 保持切面分离,不合并;`collect()` 顺序不动
//! (见 ADR-0002)。
//!
//! 内部三阶段(实际执行顺序;接受/拒绝语义与原管线一致,但多错误并存时
//! 首个报错的位置可能与原两整轮管线不同,因收集与改写已交错):
//! 1. 收集 (`collect`):trait 收集→trait 校验→模块泛型模板→impl 方法模板
//!    (含 `Self` 改写)→主程序模板,收敛到同一 `Lowerer` 的共享表;
//! 2. 改写 (`rewrite`):单遍语句循环,逐条先做方法脱糖再做单态化(原两整轮
//!    改写在此逐条交错;模板函数体在实例化点幂等补脱糖,见 `instantiate.rs`);
//! 3. 发射 (`emit`):剔除模板定义,追加单态化产物。

mod desugar;
mod desugar_expr;
mod desugar_infer;
mod desugar_method;
mod desugar_stmt;
mod dispatch;
mod format;
mod generic_validate;
mod infer;
mod instantiate;
mod mangle;
mod self_rewrite;
mod subst;
mod trait_validate;
mod walk;

pub(super) use mangle::mangle_name;

use super::ModuleCode;
use huzi_ast::*;
use huzi_error::{HuziError, Result};
use std::collections::{HashMap, HashSet};

/// 初始已知类型:原 trait 侧与泛型侧初集的并集(accept-more-only)。
/// 单源真相:`Lowerer::new` 与校验均读此表,不各自维表;泛型侧的
/// `map`/`Map`/`HashMap` 亦对 trait 目标类型检查可见(有意只放宽不收紧)。
const INITIAL_KNOWN_TYPES: &[&str] = &[
    "i32", "i64", "u32", "u64", "f32", "f64", "bool", "str", "char", "unit", "vec", "Box",
    "map", "Map", "HashMap",
];

/// 是否为内置容器名(`vec`/`map` 族):单源真相,`dispatch` 单态化直通
/// 读此谓词,不各自硬编码名单(行为与旧字面量逐项一致;`types/llvm.rs`
/// 的 LLVM 映射名单属布局切面,见该处注释,有意不同源)。
pub(super) fn is_builtin_container(name: &str) -> bool {
    name == "vec" || name == "map" || name == "Map" || name == "HashMap"
}

/// 前端降低器:原 trait 脱糖器与单态化器的字段收敛体。
///
/// trait 相关表(性状/已知类型/字段/方法)与泛型模板表(结构体/枚举/函数
/// 模板及实例化产物)共存于此;`known_types` 为两者原来的并集
/// (泛型侧的 `map`/`Map`/`HashMap` 亦对 trait 目标类型检查可见)。
/// 该并集有意只放宽不收紧(accept-more-only):仅让更多目标类型通过校验,
/// 不拒绝任何原先接受的程序;已接受程序的降低产物逐字节不变。
/// 对外行为与原两 pass 串行完全一致,排序由 `lower` 接口强制。
pub(super) struct Lowerer {
    traits: HashMap<String, TraitDef>,
    known_types: HashSet<String>,
    struct_fields: HashMap<String, HashMap<String, Type>>,
    /// 目标类型 -> (方法名 -> trait 名)
    implemented_methods: HashMap<String, HashMap<String, String>>,
    /// 目标类型 -> (方法名 -> 返回类型)
    method_return_types: HashMap<String, HashMap<String, Option<Type>>>,
    /// 函数名 -> 返回类型
    fn_return_types: HashMap<String, Option<Type>>,
    struct_templates: HashMap<String, StructDef>,
    enum_templates: HashMap<String, EnumDef>,
    fn_templates: HashMap<String, (FnStmt, Span)>,
    instantiated_structs: HashMap<String, StructDef>,
    instantiated_enums: HashMap<String, EnumDef>,
    instantiated_fns: HashMap<String, (FnStmt, Span)>,
    inferrer: infer::TypeInferrer,
    /// 当前正在遍历的语句位置(调用点诊断用)。
    current_span: Option<Span>,
    /// 当前正在遍历的函数返回类型(供 return 表达式推导泛型枚举用)。
    current_fn_return: Option<Type>,
}

/// 单一 lowering 接口:输入含 trait/泛型模板的程序,输出模板无关的程序。
/// 排序由接口强制,调用方不再编排脱糖与单态化的先后。
pub(super) fn lower(program: &Program, modules: &mut [ModuleCode]) -> Result<Program> {
    let mut lowerer = Lowerer::new();
    lowerer.collect(program, modules)?;
    let mut new_program = lowerer.rewrite(program, modules)?;
    lowerer.emit(&mut new_program, modules);
    Ok(new_program)
}

impl Lowerer {
    fn new() -> Self {
        let mut known_types = HashSet::new();
        for s in INITIAL_KNOWN_TYPES {
            known_types.insert(s.to_string());
        }
        Self {
            traits: HashMap::new(),
            known_types,
            struct_fields: HashMap::new(),
            implemented_methods: HashMap::new(),
            method_return_types: HashMap::new(),
            fn_return_types: trait_validate::builtin_fn_return_types(),
            struct_templates: HashMap::new(),
            enum_templates: HashMap::new(),
            fn_templates: HashMap::new(),
            instantiated_structs: HashMap::new(),
            instantiated_enums: HashMap::new(),
            instantiated_fns: HashMap::new(),
            inferrer: infer::TypeInferrer::new(),
            current_span: None,
            current_fn_return: None,
        }
    }

    /// 以当前语句位置构造诊断:有位置则带行列,无则退回全局错误。
    pub(super) fn diag(&self, message: String) -> HuziError {
        match self.current_span {
            Some(span) => HuziError::new(message, span.line, span.column),
            None => HuziError::new_global(message),
        }
    }

    /// 唯一收集遍:traits + templates + known types 收敛到共享表。
    /// 子阶段按上述固定顺序执行;接受/拒绝语义与原管线一致,多错误并存时
    /// 首个报错的位置可能与原两整轮管线不同。
    fn collect(&mut self, program: &Program, modules: &[ModuleCode]) -> Result<()> {
        self.collect_types_and_traits(program, modules)?;
        self.validate_and_collect_impls(program, modules)?;
        for m in modules.iter() {
            if let Some(prog) = &m.program {
                self.collect_module_templates(&m.name, prog)?;
            }
        }
        // impl 方法模板:原管线中它们以脱糖生成的顶层函数形态(无模块前缀)
        // 进入单态化收集;此处直接从 impl 块读取,顺序与原生成顺序一致。
        self.collect_impl_method_templates(program, modules)?;
        self.collect_templates(program)?;
        Ok(())
    }

    /// 补收集 impl 方法中的函数模板(裸名登记,与无前缀收集分支同义)。
    /// 登记键为脱糖生成的修饰名(`Target__method`),登记前先做与原管线一致的
    /// `Self` 改写,否则 `Self` 会泄漏进模板并被模板校验拒绝。
    fn collect_impl_method_templates(
        &mut self,
        program: &Program,
        modules: &[ModuleCode],
    ) -> Result<()> {
        for s in &program.statements {
            if let Stmt::Impl(i) = &s.node {
                for method in &i.methods {
                    let mut renamed = method.clone();
                    renamed.name = format!("{}__{}", i.target_type, method.name);
                    self_rewrite::rewrite_self_in_fn(&mut renamed, &i.target_type);
                    self.collect_bare_fn_template(&renamed, s.span)?;
                }
            }
        }
        for m in modules {
            if let Some(prog) = &m.program {
                for s in &prog.statements {
                    if let Stmt::Impl(i) = &s.node {
                        for method in &i.methods {
                            let mut renamed = method.clone();
                            renamed.name = format!("{}__{}", i.target_type, method.name);
                            self_rewrite::rewrite_self_in_fn(&mut renamed, &i.target_type);
                            self.collect_bare_fn_template(&renamed, s.span)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// 无前缀函数模板登记:模板校验入库,具体函数登记推导签名。
    fn collect_bare_fn_template(&mut self, f: &FnStmt, span: Span) -> Result<()> {
        if !f.type_params.is_empty() {
            self.validate_fn_template(f)
                .map_err(|e| e.with_position(span.line, span.column))?;
            self.fn_templates.insert(f.name.clone(), (f.clone(), span));
        } else {
            self.inferrer.fn_signatures.insert(
                f.name.clone(),
                (
                    f.params.iter().map(|p| p.param_type.clone()).collect(),
                    f.return_type.clone(),
                ),
            );
        }
        Ok(())
    }

    /// 唯一改写遍:单遍语句循环,逐条先脱糖后单态化。
    /// 优先级与原管线一致:trait 改写按 生成函数→模块→主程序,
    /// 泛型改写按 模块→生成函数→主程序。
    fn rewrite(&mut self, program: &Program, modules: &mut [ModuleCode]) -> Result<Program> {
        let mut generated = self.generate_impl_functions(program, modules)?;
        for (f, span) in &mut generated {
            let span_copy = *span;
            let mut fn_stmt = Stmt::Fn(f.clone());
            self.resolve_stmt(&mut fn_stmt)
                .map_err(|e| e.with_position(span_copy.line, span_copy.column))?;
            if let Stmt::Fn(resolved) = fn_stmt {
                *f = resolved;
            }
        }
        self.rewrite_modules(modules)?;
        let mut new_statements = Vec::new();
        for (mut f, span) in generated {
            self.monomorphize_top_fn(&mut f, span)?;
            new_statements.push(Spanned::with_span(Stmt::Fn(f), span));
        }
        self.rewrite_program(program, &mut new_statements)?;
        Ok(Program {
            statements: new_statements,
        })
    }

    /// 改写各模块语句:逐条脱糖后单态化,丢弃 trait/impl 声明。
    fn rewrite_modules(&mut self, modules: &mut [ModuleCode]) -> Result<()> {
        for m in modules.iter_mut() {
            if let Some(prog) = &mut m.program {
                let mut lowered = Vec::new();
                for s in prog.statements.drain(..) {
                    match s.node {
                        Stmt::Trait(_) | Stmt::Impl(_) => {}
                        _ => {
                            let span = s.span;
                            let mut node = s.node;
                            self.lower_top_statement(&mut node, span)?;
                            lowered.push(Spanned::with_span(node, span));
                        }
                    }
                }
                prog.statements = lowered;
            }
        }
        Ok(())
    }

    /// 改写主程序语句并追加到输出,丢弃 trait/impl 声明。
    fn rewrite_program(&mut self, program: &Program, out: &mut Vec<Spanned<Stmt>>) -> Result<()> {
        for s in &program.statements {
            match &s.node {
                Stmt::Trait(_) | Stmt::Impl(_) => {}
                _ => {
                    let mut cloned = s.clone();
                    let span = s.span;
                    self.lower_top_statement(&mut cloned.node, span)?;
                    out.push(cloned);
                }
            }
        }
        Ok(())
    }

    /// 单条顶层语句的融合改写:先 trait 脱糖,再泛型单态化。
    fn lower_top_statement(&mut self, stmt: &mut Stmt, span: Span) -> Result<()> {
        self.resolve_stmt(stmt)
            .map_err(|e| e.with_position(span.line, span.column))?;
        if let Stmt::Fn(f) = stmt {
            self.monomorphize_top_fn(f, span)?;
        } else {
            self.current_span = Some(span);
            self.monomorphize_stmt(stmt)?;
        }
        Ok(())
    }

    /// 发射:剔除纯模板定义,追加单态化产物(仅主程序)。
    /// 确定性发射顺序:三类产物均按键排序后追加(HashMap 迭代本无序;
    /// 排序后同输入恒得同输出,语义等价,顺序无关行为)。
    fn emit(self, new_program: &mut Program, modules: &mut [ModuleCode]) {
        new_program.statements.retain(|s| match &s.node {
            Stmt::Struct(d) => d.type_params.is_empty(),
            Stmt::Enum(d) => d.type_params.is_empty(),
            Stmt::Fn(f) => f.type_params.is_empty(),
            _ => true,
        });
        for m in modules.iter_mut() {
            if let Some(prog) = &mut m.program {
                prog.statements.retain(|s| match &s.node {
                    Stmt::Struct(d) => d.type_params.is_empty(),
                    Stmt::Enum(d) => d.type_params.is_empty(),
                    Stmt::Fn(f) => f.type_params.is_empty(),
                    _ => true,
                });
            }
        }
        let mut structs: Vec<_> = self.instantiated_structs.into_iter().collect();
        structs.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, def) in structs {
            new_program.statements.push(Spanned::new(Stmt::Struct(def), 1, 1));
        }
        let mut enums: Vec<_> = self.instantiated_enums.into_iter().collect();
        enums.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, def) in enums {
            new_program.statements.push(Spanned::new(Stmt::Enum(def), 1, 1));
        }
        let mut fns: Vec<_> = self.instantiated_fns.into_iter().collect();
        fns.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, (f, span)) in fns {
            new_program.statements.push(Spanned::with_span(Stmt::Fn(f), span));
        }
    }
}
