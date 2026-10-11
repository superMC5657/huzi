//! 泛型模板与类型实参合法性校验(读共享 `Lowerer::known_types`,不自维表)。
//!
//! 单源:`known_types` 初集见 `super::INITIAL_KNOWN_TYPES`(trait/泛型并集,
//! accept-more-only);内置签名源为 `builtins::registry::BUILTINS`,本文件只做
//! 类型形参/实参合法性判定,不另存内置返回表(返回知识由 `trait_validate` 与
//! `infer` 薄读出注册表,见 `super::trait_validate`)。

use super::Lowerer;
use huzi_ast::*;
use huzi_error::{HuziError, Result, did_you_mean};

impl Lowerer {
    pub(super) fn collect_templates(&mut self, program: &Program) -> Result<()> {
        self.collect_scoped_templates(None, program)
    }

    pub(super) fn collect_module_templates(&mut self, mod_name: &str, program: &Program) -> Result<()> {
        self.collect_scoped_templates(Some(mod_name), program)
    }

    fn collect_scoped_templates(&mut self, mod_prefix: Option<&str>, program: &Program) -> Result<()> {
        for s in &program.statements {
            match &s.node {
                Stmt::Struct(d) => {
                    self.known_types.insert(d.name.clone());
                    self.inferrer
                        .struct_defs
                        .insert(d.name.clone(), d.clone());
                    if !d.type_params.is_empty() {
                        let span = s.span;
                        self.validate_struct_template(d)
                            .map_err(|e| e.with_position(span.line, span.column))?;
                        if let Some(prefix) = mod_prefix {
                            let qualified = format!("{}::{}", prefix, d.name);
                            self.struct_templates.insert(qualified, d.clone());
                        }
                        self.struct_templates.insert(d.name.clone(), d.clone());
                    }
                }
                Stmt::Enum(d) => {
                    self.known_types.insert(d.name.clone());
                    self.inferrer.known_enums.insert(d.name.clone());
                    if !d.type_params.is_empty() {
                        let span = s.span;
                        self.validate_enum_template(d)
                            .map_err(|e| e.with_position(span.line, span.column))?;
                        if let Some(prefix) = mod_prefix {
                            let qualified = format!("{}::{}", prefix, d.name);
                            self.enum_templates.insert(qualified, d.clone());
                        }
                        self.enum_templates.insert(d.name.clone(), d.clone());
                    }
                }
                Stmt::Fn(f) => {
                    if !f.type_params.is_empty() {
                        let span = s.span;
                        self.validate_fn_template(f)
                            .map_err(|e| e.with_position(span.line, span.column))?;
                        if let Some(prefix) = mod_prefix {
                            let qualified = format!("{}::{}", prefix, f.name);
                            self.fn_templates.insert(qualified, (f.clone(), s.span));
                        }
                        self.fn_templates
                            .insert(f.name.clone(), (f.clone(), s.span));
                    } else {
                        if let Some(prefix) = mod_prefix {
                            let qualified = format!("{}::{}", prefix, f.name);
                            self.inferrer.fn_signatures.insert(
                                qualified,
                                (
                                    f.params.iter().map(|p| p.param_type.clone()).collect(),
                                    f.return_type.clone(),
                                ),
                            );
                        }
                        self.inferrer.fn_signatures.insert(
                            f.name.clone(),
                            (
                                f.params.iter().map(|p| p.param_type.clone()).collect(),
                                f.return_type.clone(),
                            ),
                        );
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn validate_struct_template(&self, d: &StructDef) -> Result<()> {
        for field in &d.fields {
            self.validate_type_params(&field.field_type, &d.type_params, &d.name)?;
        }
        Ok(())
    }

    pub(super) fn validate_fn_template(&self, f: &FnStmt) -> Result<()> {
        for p in &f.params {
            self.validate_type_params(&p.param_type, &f.type_params, &f.name)?;
        }
        if let Some(ret) = &f.return_type {
            self.validate_type_params(ret, &f.type_params, &f.name)?;
        }
        Ok(())
    }

    pub(super) fn validate_enum_template(&self, d: &EnumDef) -> Result<()> {
        for variant in &d.variants {
            for payload in &variant.payloads {
                self.validate_type_params(payload, &d.type_params, &d.name)?;
            }
        }
        Ok(())
    }

    pub(super) fn validate_type_params(
        &self,
        ty: &Type,
        in_scope: &[String],
        def_name: &str,
    ) -> Result<()> {
        match ty {
            Type::Generic(n) | Type::Named(n) => {
                if !in_scope.contains(n) && !self.known_types.contains(n) {
                    let candidates = in_scope
                        .iter()
                        .map(|s| s.as_str())
                        .chain(self.known_types.iter().map(|s| s.as_str()));
                    let hint = did_you_mean(n, candidates);
                    let mut msg = format!(
                        "'{}' 中出现未定义的类型 '{}':期望为类型形参 {:?} 或已知类型,实际未找到",
                        def_name, n, in_scope
                    );
                    if let Some(h) = hint {
                        msg.push_str(&format!("\n  help: {}", h));
                    }
                    return Err(HuziError::new_global(msg));
                }
            }
            Type::Box(inner) | Type::Weak(inner) => self.validate_type_params(inner, in_scope, def_name)?,
            Type::Applied(_, args) => {
                for arg in args {
                    self.validate_type_params(arg, in_scope, def_name)?;
                }
            }
            Type::Array(elem, _) => self.validate_type_params(elem, in_scope, def_name)?,
            Type::Tuple(elems) => {
                for elem in elems {
                    self.validate_type_params(elem, in_scope, def_name)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn validate_type_arg(&self, ty: &Type) -> Result<()> {
        match ty {
            Type::Named(n) => {
                if !self.known_types.contains(n)
                    && !self.instantiated_structs.contains_key(n)
                    && !self.instantiated_enums.contains_key(n)
                {
                    let hint = did_you_mean(n, self.known_types.iter().map(|s| s.as_str()));
                    let mut msg = format!(
                        "未知类型 '{}':期望已知类型或已实例化的泛型,实际未找到",
                        n
                    );
                    if let Some(h) = hint {
                        msg.push_str(&format!("\n  help: {}", h));
                    }
                    return Err(self.diag(msg));
                }
            }
            Type::Box(inner) | Type::Weak(inner) => self.validate_type_arg(inner)?,
            Type::Applied(_, args) => {
                for a in args {
                    self.validate_type_arg(a)?;
                }
            }
            Type::Array(elem, _) => self.validate_type_arg(elem)?,
            Type::Tuple(elems) => {
                for elem in elems {
                    self.validate_type_arg(elem)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
