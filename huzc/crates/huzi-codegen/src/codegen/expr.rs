use super::CodeGen;
use huzi_ast::*;
use huzi_error::{HuziError, Result};

impl<'ctx> CodeGen<'ctx> {
    pub(super) fn compile_expr(&mut self, expr: &Expr) -> Result<inkwell::values::BasicValueEnum<'ctx>> {
        match expr {
            Expr::Literal(lit) => self.compile_literal(lit),
            Expr::Ident(name) => match self.scope_lookup(name) {
                Some(slot) => {
                    let loaded = self
                        .builder
                        .build_load(slot.ty, slot.ptr, "load")
                        .unwrap();
                    if self.is_weak_var(name) && loaded.is_pointer_value() {
                        let valid = self.heap_load_weak(loaded.into_pointer_value())?;
                        return Ok(valid.into());
                    }
                    Ok(loaded)
                }
                None => {
                    let qname = self.qualify_name(name);
                    if self.functions.contains_key(&qname) {
                        self.get_named_function_closure(name)
                    } else {
                        Err(self.unknown_variable_error(name))
                    }
                }
            },
            Expr::Binary(bin_expr) => self.compile_binary(bin_expr),
            Expr::Unary(unary_expr) => self.compile_unary(unary_expr),
            Expr::Call(call_expr) => self.compile_call(call_expr),
            Expr::Assign(assign_expr) => self.compile_assign(assign_expr),
            Expr::ArrayIndex(idx_expr) => self.compile_array_index(idx_expr),
            Expr::ArrayLiteral(elements) => self.compile_array_literal(elements),
            Expr::VecEmpty(elem_ty) => self.compile_vec_empty_value(elem_ty),
            Expr::BoxAlloc(inner) => Ok(self.compile_box_alloc(inner, None)?.0),
            Expr::Null => self.compile_null(),
            Expr::TupleLiteral(elements) => self.compile_tuple_literal(elements),
            Expr::If(if_expr) => self.compile_if_expr(if_expr),
            Expr::FieldAccess(fa) => self.compile_field_access(fa),
            Expr::StructLiteral(sl) => self.compile_struct_literal(sl),
            Expr::EnumConstruct(ec) => self.compile_enum_construct(ec),
            Expr::Match(m) => self.compile_match_expr(m),
            Expr::MethodCall(mc) => Err(HuziError::new_global(format!(
                "Unresolved method call '{}'",
                mc.method
            ))),
            Expr::Try(t) => self.compile_try(t),
            Expr::Closure(c) => self.compile_closure(c),
            Expr::FString(_) => unreachable!("f-string must be desugared before codegen"),
        }
    }

    pub(super) fn compile_literal(&self, lit: &Literal) -> Result<inkwell::values::BasicValueEnum<'ctx>> {
        match lit {
            Literal::Int(n) => {
                // 能容纳在 i32 内的整数使用 i32；更大的使用 i64。
                if *n >= i32::MIN as i64 && *n <= i32::MAX as i64 {
                    Ok(self.context.i32_type().const_int(*n as u64, false).into())
                } else {
                    Ok(self.context.i64_type().const_int(*n as u64, false).into())
                }
            }
            Literal::Float(f) => Ok(self.context.f64_type().const_float(*f).into()),
            Literal::Bool(b) => Ok(self.context.bool_type().const_int(*b as u64, false).into()),
            Literal::String(s) => {
                let g = unsafe { self.builder.build_global_string(s, "str").unwrap() };
                Ok(g.as_pointer_value().into())
            }
            Literal::Char(c) => Ok(self.context.i8_type().const_int(*c as u64, false).into()),
        }
    }

    pub(super) fn compile_short_circuit(
        &mut self,
        left: &Expr,
        right: &Expr,
        is_and: bool,
    ) -> Result<inkwell::values::BasicValueEnum<'ctx>> {
        let function = self.current_function()?;

        let rhs_block = self.context.append_basic_block(function, "sc_rhs");
        let short_block = self.context.append_basic_block(function, "sc_short");
        let end_block = self.context.append_basic_block(function, "sc_end");

        let result_ptr = self.build_alloca(self.context.bool_type().into(), "sc_result")?;

        let lhs_value = self.compile_expr(left)?;
        let lhs = self.to_i1(lhs_value)?;
        if is_and {
            self.builder
                .build_conditional_branch(lhs, rhs_block, short_block)
                .unwrap();
        } else {
            self.builder
                .build_conditional_branch(lhs, short_block, rhs_block)
                .unwrap();
        }

        // 短路分支：对于 && 结果为 false，对于 || 结果为 true。
        self.builder.position_at_end(short_block);
        let short_val = self.context.bool_type().const_int(!is_and as u64, false);
        self.builder.build_store(result_ptr, short_val).unwrap();
        self.builder
            .build_unconditional_branch(end_block)
            .unwrap();

        // 仅在必要时才对右操作数求值。
        self.builder.position_at_end(rhs_block);
        let rhs_value = self.compile_expr(right)?;
        let rhs = self.to_i1(rhs_value)?;
        self.builder.build_store(result_ptr, rhs).unwrap();
        self.builder
            .build_unconditional_branch(end_block)
            .unwrap();

        self.builder.position_at_end(end_block);
        let result = self
            .builder
            .build_load(self.context.bool_type(), result_ptr, "sc_load")
            .unwrap();

        Ok(result)
    }

    pub(super) fn compile_unary(
        &mut self,
        expr: &UnaryExpr,
    ) -> Result<inkwell::values::BasicValueEnum<'ctx>> {
        // 解引用独占路径(内部自行编译操作数并逐层空检查)。
        if expr.operator == UnOp::Deref {
            return self.compile_deref(&expr.operand);
        }
        let operand = self.compile_expr(&expr.operand)?;

        let value = match expr.operator {
            UnOp::Neg => {
                if operand.is_int_value() {
                    self.builder
                        .build_int_neg(operand.into_int_value(), "neg")
                        .unwrap()
                        .into()
                } else {
                    self.builder
                        .build_float_neg(operand.into_float_value(), "fneg")
                        .unwrap()
                        .into()
                }
            }
            UnOp::Not => {
                let cond = self.to_i1(operand)?;
                self.builder.build_not(cond, "not").unwrap().into()
            }
            // 解引用已在函数入口独占返回,此处不可达。
            UnOp::Deref => unreachable!("deref handled above"),
        };

        Ok(value)
    }

    pub(super) fn compile_call(
        &mut self,
        expr: &CallExpr,
    ) -> Result<inkwell::values::BasicValueEnum<'ctx>> {
        let callee_name = match &*expr.callee {
            Expr::Ident(name) => {
                if self.scope_lookup(name).is_some() {
                    return self.compile_closure_call(&expr.callee, &expr.arguments);
                }
                name.clone()
            }
            _ => return self.compile_closure_call(&expr.callee, &expr.arguments),
        };

        if let Some(res) = self.compile_builtin_call(&callee_name, &expr.arguments) {
            return res;
        }

        // 模块内调用同模块函数时按 `模块::名` 查找;主程序中限定名
        // (`mod::fn`,由模块调度传入)本身已带前缀,qualify 原样返回。
        let lookup_key = self.qualify_name(&callee_name);
        let (function, param_types) = self
            .functions
            .get(&lookup_key)
            .cloned()
            .ok_or_else(|| self.unknown_function_error(&callee_name))?;

        if expr.arguments.len() != param_types.len() {
            return Err(HuziError::new_global(format!(
                "Function '{}' expects {} argument(s), got {}",
                callee_name,
                param_types.len(),
                expr.arguments.len()
            )));
        }

        let mut args: Vec<inkwell::values::BasicMetadataValueEnum> = Vec::new();
        self.validate_call_arg_ast(&lookup_key, &expr.arguments)?;
        let ast_params_opt = self.fn_param_ast.get(&lookup_key).cloned();
        for (idx, (arg_expr, param_type)) in expr.arguments.iter().zip(param_types.iter()).enumerate() {
            let is_container = ast_params_opt.as_ref().is_some_and(|ast_p| {
                idx < ast_p.len() && Self::is_container_handle_type(&ast_p[idx])
            });
            if is_container {
                let expected_ast = ast_params_opt
                    .as_ref()
                    .and_then(|ast_p| ast_p.get(idx))
                    .ok_or_else(|| {
                        HuziError::new_global(format!(
                            "call to {}: no AST type recorded for container argument #{}",
                            lookup_key, idx
                        ))
                    })?;
                let ptr_val = self.compile_container_arg_ptr(arg_expr, expected_ast)?;
                args.push(ptr_val.into());
            } else {
                let value = self.compile_expr(arg_expr)?;
                let value = self.coerce_value(*param_type, value)?;
                args.push(value.into());
            }
        }

        let call = self.builder.build_call(function, &args, "call").unwrap();

        Ok(call.try_as_basic_value().unwrap_basic())
    }

    /// 校验调用实参的 AST 约束（`box(..)`/`null` 赋值兼容性及含堆结构体按值传参禁令）。
    fn validate_call_arg_ast(&self, lookup_key: &str, arguments: &[Expr]) -> Result<()> {
        if let Some(ast_params) = self.fn_param_ast.get(lookup_key).cloned() {
            for (arg_expr, expected) in arguments.iter().zip(ast_params.iter()) {
                self.check_box_assignable(arg_expr, expected)?;
                // 门卫:含堆结构体禁按值传参(含行列)。
                self.reject_heap_struct_byvalue(expected, "按值传参")?;
                self.reject_heap_value_expr(arg_expr, "按值传参")?;
            }
        }
        Ok(())
    }

    /// 编译并校验传给容器句柄形参的指针实参。
    fn compile_container_arg_ptr(
        &mut self,
        arg_expr: &Expr,
        expected_ty: &Type,
    ) -> Result<inkwell::values::PointerValue<'ctx>> {
        let is_map = matches!(expected_ty, Type::Named(ref n) | Type::Applied(ref n, _) if n == "Map" || n == "HashMap" || n == "map");
        match arg_expr {
            Expr::Ident(name) => self.compile_ident_container_arg_ptr(name, expected_ty, is_map),
            Expr::FieldAccess(fa) => {
                let (base_ptr, base_ty) = self.compile_addr_deref(&fa.base)?;
                let (field_ptr, field_ty) = self.gep_field(base_ptr, base_ty, &fa.field)?;
                if field_ty != self.vec_struct_type().into() {
                    return Err(HuziError::new_global(
                        "Type mismatch: field is not a container",
                    ));
                }
                // 字段为 map 时校验键值特化一致。
                if is_map {
                    if let Some(field_ast) = self.field_ast_type(&fa.base, &fa.field) {
                        if let (Some(exp_k), Some(act_k)) = (
                            super::MapKind::from_ast(expected_ty),
                            super::MapKind::from_ast(&field_ast),
                        ) {
                            if exp_k != act_k {
                                return Err(HuziError::new_global(format!(
                                    "Type mismatch: expected Map({}), found Map({})",
                                    exp_k.display(),
                                    act_k.display()
                                )));
                            }
                        }
                    }
                }
                Ok(field_ptr)
            }
            _ => {
                let val = self.compile_expr(arg_expr)?;
                if !val.is_struct_value() {
                    return Err(HuziError::new_global("Type mismatch: expected container value"));
                }
                let tmp = self.build_alloca(self.vec_struct_type().into(), "tmp_container_arg")?;
                self.builder.build_store(tmp, val).unwrap();
                Ok(tmp)
            }
        }
    }

    /// 标识符容器实参的槽位查找与类型校验。
    fn compile_ident_container_arg_ptr(
        &self,
        name: &str,
        expected_ty: &Type,
        is_map: bool,
    ) -> Result<inkwell::values::PointerValue<'ctx>> {
        let slot = self
            .scope_lookup(name)
            .ok_or_else(|| self.unknown_variable_error(name))?;
        if is_map {
            if !Self::is_map_slot(&slot) {
                return Err(HuziError::new_global(format!(
                    "Type mismatch: expected Map, found '{}'",
                    name
                )));
            }
            // Map 键值特化须一致(`Map<str,str>` 实参不可进 `Map` 形参)。
            if let Some(expected_kind) = super::MapKind::from_ast(expected_ty) {
                let actual_kind = slot.map_kind.unwrap_or(super::MapKind::StrI32);
                if actual_kind != expected_kind {
                    return Err(HuziError::new_global(format!(
                        "Type mismatch: expected Map({}), found Map({})",
                        expected_kind.display(),
                        actual_kind.display()
                    )));
                }
            }
        } else {
            if !Self::is_vec_slot(&slot) {
                return Err(HuziError::new_global(format!(
                    "Type mismatch: expected vec, found '{}'",
                    name
                )));
            }
            if let Type::Applied(_, ref type_args) = expected_ty {
                if let Some(expected_elem_ast) = type_args.first() {
                    let expected_elem_ty = self.type_to_llvm(expected_elem_ast)?;
                    if slot.elem != Some(expected_elem_ty) {
                        return Err(HuziError::new_global(
                            "Type mismatch: vec element type does not match",
                        ));
                    }
                }
            }
        }
        Ok(slot.ptr)
    }

}
