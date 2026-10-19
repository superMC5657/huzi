//! 闭包构造编译:捕获环境组装与 `{ fn_ptr, env_ptr }` 胖指针返回。

use super::CodeGen;
use super::super::VarSlot;
use huzi_ast::*;
use huzi_error::{HuziError, Result};
use inkwell::types::{BasicMetadataTypeEnum, BasicType, BasicTypeEnum, StructType};
use inkwell::values::{BasicValueEnum, FunctionValue, PointerValue};
use inkwell::AddressSpace;

impl<'ctx> CodeGen<'ctx> {
    /// 编译闭包构造表达式，返回 `{ fn_ptr, env_ptr }` 胖指针值。
    pub(in super::super) fn compile_closure(
        &mut self,
        closure: &ClosureExpr,
    ) -> Result<BasicValueEnum<'ctx>> {
        let free_vars = self.find_closure_free_variables(closure);

        // 1. 确定闭包参数与返回值 LLVM 类型，登记闭包函数
        let ret_llvm_ty = self.closure_return_llvm_ty(closure)?;
        let closure_fn = self.define_closure_fn(closure, ret_llvm_ty)?;

        // 2. 编译闭包函数体代码，返回调用点复用的环境结构体类型
        let env_struct_ty = self.emit_closure_body(closure, closure_fn, ret_llvm_ty, &free_vars)?;

        // 3. 在调用点创建闭包环境并构造 `{ fn_ptr, env_ptr }`
        let env_ptr = self.build_closure_env(env_struct_ty, &free_vars)?;
        self.build_closure_struct_value(closure_fn, env_ptr)
    }

    /// 闭包返回值 LLVM 类型:显式标注优先，否则按函数体推断。
    fn closure_return_llvm_ty(&mut self, closure: &ClosureExpr) -> Result<BasicTypeEnum<'ctx>> {
        let ret_llvm_ty = if let Some(ret_ast) = &closure.return_type {
            self.type_to_llvm(ret_ast)?
        } else {
            self.infer_closure_body_return_type(&closure.body)?
        };
        Ok(ret_llvm_ty)
    }

    /// 组装闭包函数签名(首参为环境指针)并登记到模块。
    fn define_closure_fn(
        &mut self,
        closure: &ClosureExpr,
        ret_llvm_ty: BasicTypeEnum<'ctx>,
    ) -> Result<FunctionValue<'ctx>> {
        let mut param_llvms: Vec<BasicMetadataTypeEnum<'ctx>> =
            Vec::with_capacity(closure.params.len() + 1);
        // 第一个形参为环境指针 `env: ptr`
        param_llvms.push(self.context.ptr_type(AddressSpace::default()).into());
        for p in &closure.params {
            let ty = if let Some(pt) = &p.param_type {
                self.type_to_llvm(pt)?
            } else {
                self.context.i32_type().into()
            };
            param_llvms.push(ty.into());
        }

        let fn_name = format!("__huzi_closure_{}", self.closure_counter);
        self.closure_counter += 1;
        let fn_ty = ret_llvm_ty.fn_type(&param_llvms, false);
        Ok(self.module.add_function(&fn_name, fn_ty, None))
    }

    /// 编译闭包函数体:切换返回上下文与作用域，绑定捕获/形参，编主体后复原。
    /// 返回环境结构体类型，供调用点分配同构环境。
    fn emit_closure_body(
        &mut self,
        closure: &ClosureExpr,
        closure_fn: FunctionValue<'ctx>,
        ret_llvm_ty: BasicTypeEnum<'ctx>,
        free_vars: &[(String, Type, BasicTypeEnum<'ctx>)],
    ) -> Result<StructType<'ctx>> {
        let cur_bb = self.builder.get_insert_block();
        let prev_ret_ty = self.current_return_type;
        let prev_ret_ast = self.current_return_ast.clone();
        self.current_return_type = Some(ret_llvm_ty);
        self.current_return_ast = closure.return_type.clone();

        let entry_bb = self.context.append_basic_block(closure_fn, "entry");
        self.builder.position_at_end(entry_bb);
        self.scopes.push(std::collections::HashMap::new());

        let env_fields: Vec<BasicTypeEnum<'ctx>> = free_vars.iter().map(|(_, _, ty)| *ty).collect();
        let env_struct_ty = self.context.struct_type(&env_fields, false);

        self.bind_closure_captures(closure_fn, env_struct_ty, free_vars)?;
        self.bind_closure_params(closure_fn, closure)?;
        self.emit_closure_body_stmts(closure)?;

        self.scopes.pop();
        self.current_return_type = prev_ret_ty;
        self.current_return_ast = prev_ret_ast;
        if let Some(bb) = cur_bb {
            self.builder.position_at_end(bb);
        }

        Ok(env_struct_ty)
    }

    /// 绑定捕获的自由变量:按环境字段序 GEP 取值，装入当前作用域的局部槽。
    fn bind_closure_captures(
        &mut self,
        closure_fn: FunctionValue<'ctx>,
        env_struct_ty: StructType<'ctx>,
        free_vars: &[(String, Type, BasicTypeEnum<'ctx>)],
    ) -> Result<()> {
        if !free_vars.is_empty() {
            let env_param = self
                .param_at(closure_fn, 0, "closure environment")?
                .into_pointer_value();
            for (i, (name, ast_ty, llvm_ty)) in free_vars.iter().enumerate() {
                let gep = self
                    .builder
                    .build_struct_gep(env_struct_ty, env_param, i as u32, &format!("gep_{}", name))
                    .map_err(|_| HuziError::new_global("Failed to GEP closure env"))?;
                let loaded = self
                    .builder
                    .build_load(*llvm_ty, gep, &format!("cap_{}", name))
                    .map_err(|_| HuziError::new_global("Failed to load capture"))?;
                let slot = self.build_alloca(*llvm_ty, name)?;
                self.builder.build_store(slot, loaded).map_err(|_| HuziError::new_global("Failed to store capture"))?;
                self.scope_insert(
                    name.clone(),
                    VarSlot {
                        ptr: slot,
                        ty: *llvm_ty,
                        elem: None,
                        array_len: None,
                        mutable: true,
                        box_inner: None,
                        map_kind: None,
                    },
                );
                self.local_ast.insert(name.clone(), ast_ty.clone());
            }
        }
        Ok(())
    }

    /// 绑定闭包形参:环境指针之后各形参逐个建槽并入作用域。
    fn bind_closure_params(
        &mut self,
        closure_fn: FunctionValue<'ctx>,
        closure: &ClosureExpr,
    ) -> Result<()> {
        for (i, p) in closure.params.iter().enumerate() {
            let param_val = self.param_at(
                closure_fn,
                (i + 1) as u32,
                &format!("closure parameter {}", p.name),
            )?;
            let param_ty = param_val.get_type();
            let slot = self.build_alloca(param_ty, &p.name)?;
            self.builder.build_store(slot, param_val).map_err(|_| HuziError::new_global("Failed to store param"))?;
            self.scope_insert(
                p.name.clone(),
                VarSlot {
                    ptr: slot,
                    ty: param_ty,
                    elem: None,
                    array_len: None,
                    mutable: true,
                    box_inner: None,
                    map_kind: None,
                },
            );
            if let Some(pt) = &p.param_type {
                self.local_ast.insert(p.name.clone(), pt.clone());
            }
        }
        Ok(())
    }

    /// 编译闭包主体:表达式体直接返回其值，块体在开口端补零值返回。
    fn emit_closure_body_stmts(&mut self, closure: &ClosureExpr) -> Result<()> {
        match &closure.body {
            ClosureBody::Expr(e) => {
                let ret_val = self.compile_expr(e)?;
                self.builder.build_return(Some(&ret_val)).map_err(|_| HuziError::new_global("Failed to build return"))?;
            }
            ClosureBody::Block(b) => {
                self.compile_block(b)?;
                if let Some(bb) = self.builder.get_insert_block() {
                    if bb.get_terminator().is_none() {
                        let zero = self.context.i32_type().const_zero();
                        self.builder.build_return(Some(&zero)).map_err(|_| HuziError::new_global("Failed to build return"))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// 调用点环境组装:分配环境结构体并写入各自由变量当前值；无捕获时为空指针。
    fn build_closure_env(
        &mut self,
        env_struct_ty: StructType<'ctx>,
        free_vars: &[(String, Type, BasicTypeEnum<'ctx>)],
    ) -> Result<PointerValue<'ctx>> {
        let env_ptr = if free_vars.is_empty() {
            self.context.ptr_type(AddressSpace::default()).const_null()
        } else {
            let env_alloc = self
                .builder
                .build_malloc(env_struct_ty, "env_alloc")
                .map_err(|_| HuziError::new_global("Failed to malloc closure env"))?;
            for (i, (name, _, _)) in free_vars.iter().enumerate() {
                let val = self.compile_expr(&Expr::Ident(name.clone()))?;
                let gep = self
                    .builder
                    .build_struct_gep(env_struct_ty, env_alloc, i as u32, &format!("env_store_{}", name))
                    .map_err(|_| HuziError::new_global("Failed to GEP env store"))?;
                self.builder.build_store(gep, val).map_err(|_| HuziError::new_global("Failed to store env field"))?;
            }
            env_alloc
        };
        Ok(env_ptr)
    }

    /// 胖指针构造:`{ fn_ptr, env_ptr }` 逐字段填充。
    fn build_closure_struct_value(
        &mut self,
        closure_fn: FunctionValue<'ctx>,
        env_ptr: PointerValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>> {
        let closure_ty = self.closure_struct_type();
        let mut val = closure_ty.get_undef();
        val = self
            .builder
            .build_insert_value(val, closure_fn.as_global_value().as_pointer_value(), 0, "fn_ptr")
            .map_err(|_| HuziError::new_global("Failed to insert fn_ptr"))?
            .into_struct_value();
        val = self
            .builder
            .build_insert_value(val, env_ptr, 1, "env_ptr")
            .map_err(|_| HuziError::new_global("Failed to insert env_ptr"))?
            .into_struct_value();

        Ok(val.into())
    }

    fn infer_closure_body_return_type(&self, body: &ClosureBody) -> Result<BasicTypeEnum<'ctx>> {
        match body {
            ClosureBody::Expr(e) => match &**e {
                Expr::Literal(Literal::Bool(_)) => Ok(self.context.bool_type().into()),
                Expr::Literal(Literal::Float(_)) => Ok(self.context.f64_type().into()),
                Expr::Literal(Literal::String(_)) => {
                    Ok(self.context.ptr_type(AddressSpace::default()).into())
                }
                _ => Ok(self.context.i32_type().into()),
            },
            ClosureBody::Block(_) => Ok(self.context.i32_type().into()),
        }
    }
}
