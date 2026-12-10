use super::helpers::*;
use super::super::*;

#[test]
fn debug_info_emits_metadata_and_variables() {
    let context = Context::create();
    let mut codegen = CodeGen::new(&context, "test");
    codegen.enable_debug_info("src/demo.hz");
    let program = main_program(vec![
        let_stmt("count", Expr::Literal(Literal::Int(1))),
        sp(Stmt::Return(ReturnStmt {
            value: Some(Expr::Ident("count".to_string())),
        })),
    ]);
    codegen.compile(&program).expect("compile should succeed");
    assert!(codegen.verify());

    let ir = codegen.print_llvm_ir();
    assert!(ir.contains("!dbg"), "IR should carry dbg attachments");
    assert!(
        ir.contains("DICompileUnit"),
        "IR should contain a compile unit"
    );
    assert!(
        ir.contains("DISubprogram"),
        "IR should contain a subprogram"
    );
    assert!(ir.contains("DIFile"), "IR should contain a file entry");
    assert!(
        ir.contains("Dwarf Version"),
        "IR should declare Dwarf Version module flag"
    );
}

#[test]
fn emit_object_file_supports_plain_debug_and_optimized() {
    let cases = [(false, 0u8, "plain"), (true, 0u8, "debug"), (false, 2u8, "opt2")];
    let pid = std::process::id();
    for (with_debug, opt_level, tag) in cases {
        let context = Context::create();
        let mut codegen = CodeGen::new(&context, "test");
        if with_debug {
            codegen.enable_debug_info("src/demo.hz");
        }
        let program = main_program(vec![
            let_stmt("count", Expr::Literal(Literal::Int(1))),
            sp(Stmt::Return(ReturnStmt {
                value: Some(Expr::Ident("count".to_string())),
            })),
        ]);
        codegen.compile(&program).expect("compile should succeed");
        assert!(codegen.verify());
        if opt_level > 0 {
            codegen
                .optimize(opt_level, true)
                .expect("optimize should succeed");
        }
        let obj_path = std::env::temp_dir().join(format!("huzi_codegen_{}_{}.o", pid, tag));
        let _ = std::fs::remove_file(&obj_path);
        codegen
            .emit_object_file(&obj_path, opt_level)
            .expect("emit_object_file should succeed");
        let meta = std::fs::metadata(&obj_path).expect("object file should exist");
        assert!(meta.len() > 0, "object file should be non-empty");
        let _ = std::fs::remove_file(&obj_path);
    }
}

#[test]
fn optimize_and_emit_object_invokes_callback_only_when_optimized() {
    let pid = std::process::id();
    for (level, expect_cb, tag) in [(0u8, false, "o0"), (2u8, true, "o2")] {
        let context = Context::create();
        let mut codegen = CodeGen::new(&context, "test");
        let program = main_program(vec![
            let_stmt("count", Expr::Literal(Literal::Int(7))),
            sp(Stmt::Return(ReturnStmt {
                value: Some(Expr::Ident("count".to_string())),
            })),
        ]);
        codegen.compile(&program).expect("compile should succeed");
        let obj_path = std::env::temp_dir().join(format!("huzi_opt_emit_{}_{}.o", pid, tag));
        let _ = std::fs::remove_file(&obj_path);
        let mut called = false;
        codegen
            .optimize_and_emit_object(&obj_path, level, true, || called = true)
            .expect("optimize_and_emit_object should succeed");
        assert_eq!(called, expect_cb);
        let meta = std::fs::metadata(&obj_path).expect("object file should exist");
        assert!(meta.len() > 0);
        let _ = std::fs::remove_file(&obj_path);
    }
}

#[test]
fn no_debug_info_keeps_ir_clean() {
    let context = Context::create();
    let mut codegen = CodeGen::new(&context, "test");
    let program = main_program(vec![sp(Stmt::Return(ReturnStmt {
        value: Some(Expr::Literal(Literal::Int(0))),
    }))]);
    codegen.compile(&program).expect("compile should succeed");
    assert!(codegen.verify());
    assert!(
        !codegen.print_llvm_ir().contains("!dbg"),
        "plain build must not emit debug metadata"
    );
}
