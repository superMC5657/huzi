use super::*;
use huzi_ast::*;
use huzi_error::HuziError;
use huzi_lexer::Lexer;

fn parse(src: &str) -> Program {
    let tokens = Lexer::new(src.to_string())
        .tokenize()
        .unwrap_or_else(|e| panic!("unexpected lex error: {}", e));
    Parser::new(tokens)
        .parse()
        .unwrap_or_else(|e| panic!("unexpected parse error: {}", e))
}

fn parse_recoverable(src: &str) -> (Program, Vec<HuziError>) {
    let tokens = Lexer::new(src.to_string())
        .tokenize()
        .unwrap_or_else(|e| panic!("unexpected lex error: {}", e));
    Parser::new(tokens).parse_recoverable()
}

#[test]
fn multiplication_binds_tighter_than_addition() {
    let program = parse("let r = 1 + 2 * 3");
    let Stmt::Let(let_stmt) = &program.statements[0].node else {
        panic!("expected a let statement");
    };
    let Some(Expr::Binary(add)) = &let_stmt.value else {
        panic!("expected a binary expression");
    };
    assert!(matches!(add.operator, BinOp::Add));
    let Expr::Literal(Literal::Int(1)) = &*add.left else {
        panic!("expected literal 1 as the left operand");
    };
    let Expr::Binary(mul) = &*add.right else {
        panic!("expected `2 * 3` as the right operand");
    };
    assert!(matches!(mul.operator, BinOp::Mul));
}

#[test]
fn let_mut_is_parsed_as_mutable() {
    let program = parse("let mut x = 1
let y = 2");
    let Stmt::Let(mutable) = &program.statements[0].node else {
        panic!("expected a let statement");
    };
    assert!(mutable.mutable);
    let Stmt::Let(immutable) = &program.statements[1].node else {
        panic!("expected a let statement");
    };
    assert!(!immutable.mutable);
}

#[test]
fn if_elif_else_structure() {
    let program = parse(
        "if x > 0 { let a = 1 } elif x < 0 { let b = 2 } else { let c = 3 }",
    );
    let Stmt::If(if_stmt) = &program.statements[0].node else {
        panic!("expected an if statement");
    };
    assert_eq!(if_stmt.then_branch.statements.len(), 1);
    assert_eq!(if_stmt.elif_branches.len(), 1);
    assert!(if_stmt.else_branch.is_some());
}

#[test]
fn import_parses_dotted_name() {
    let program = parse("import mods.helpers");
    let Stmt::Import(imp) = &program.statements[0].node else {
        panic!("expected an import statement");
    };
    assert_eq!(imp.name, "mods.helpers");
}

#[test]
fn export_parses_module_wildcard_and_item() {
    let p1 = parse("export calc");
    let Stmt::Export(exp1) = &p1.statements[0].node else { panic!("expected export"); };
    assert_eq!(exp1.path, "calc");
    assert!(!exp1.is_wildcard);

    let p2 = parse("export calc::*");
    let Stmt::Export(exp2) = &p2.statements[0].node else { panic!("expected export"); };
    assert_eq!(exp2.path, "calc");
    assert!(exp2.is_wildcard);

    let p3 = parse("export calc::add");
    let Stmt::Export(exp3) = &p3.statements[0].node else { panic!("expected export"); };
    assert_eq!(exp3.path, "calc::add");
    assert!(!exp3.is_wildcard);
}

#[test]
fn parse_error_reports_real_position() {
    let tokens = Lexer::new("let x = ;".to_string())
        .tokenize()
        .expect("lexing must succeed");
    let err = Parser::new(tokens)
        .parse()
        .expect_err("`;` is not a valid expression");
    assert_eq!((err.line(), err.column()), (1, 9));
}

#[test]
fn statements_carry_source_span() {
    let program = parse("let x = 1\nlet y = 2");
    assert_eq!(program.statements[0].span.line, 1);
    assert_eq!(program.statements[0].span.column, 1);
    assert_eq!(program.statements[1].span.line, 2);
    assert_eq!(program.statements[1].span.column, 1);
}

/// `for x in arr` 应解析为 ForSource::Array。
#[test]
fn parses_for_in_array() {    let program = parse("fn main() -> i32 {\n    for x in nums {\n        print(x)\n    }\n    return 0\n}");
    let Stmt::Fn(fn_stmt) = &program.statements[0].node else {
        panic!("expected fn main");
    };
    let mut found_array = false;
    for s in &fn_stmt.body.statements {
        if let Stmt::For(for_stmt) = &s.node {
            assert!(
                matches!(&for_stmt.source, ForSource::Array(_)),
                "for x in nums should parse as array iteration"
            );
            found_array = true;
        }
    }
    assert!(found_array, "for statement should be present");
}

/// 双错同报:一次返回 2 个带真实行列的错误,失败语句不入 Program。
#[test]
fn recoverable_reports_both_errors_with_positions() {
    let (program, errors) = parse_recoverable("let x = ; let y = ;");
    assert_eq!(errors.len(), 2);
    assert_eq!((errors[0].line(), errors[0].column()), (1, 9));
    assert_eq!((errors[1].line(), errors[1].column()), (1, 19));
    assert!(program.statements.is_empty());
}

/// 错后好语句仍保留,且区间为 `with_range` 起止(第 2 行起始)。
#[test]
fn recoverable_keeps_good_statement_after_error() {
    let (program, errors) = parse_recoverable("let x = ;\nlet y = 2");
    assert_eq!(errors.len(), 1);
    assert_eq!(program.statements.len(), 1);
    let Stmt::Let(let_stmt) = &program.statements[0].node else {
        panic!("expected the good let statement to survive");
    };
    assert_eq!(let_stmt.name, "y");
    assert_eq!(program.statements[0].span.line, 2);
    assert_eq!(program.statements[0].span.column, 1);
}

/// 错误上限截断:40 个坏语句只收集 32 个错后停。
#[test]
fn recoverable_caps_errors_at_32() {
    let src = "let x = ;\n".repeat(40);
    let (program, errors) = parse_recoverable(&src);
    assert_eq!(errors.len(), 32);
    assert!(program.statements.is_empty());
}

/// 兼容入口仍首错即停:双错下 `parse` 返回第一个错。
#[test]
fn parse_still_returns_first_error() {
    let tokens = Lexer::new("let x = ; let y = ;".to_string())
        .tokenize()
        .expect("lexing must succeed");
    let err = Parser::new(tokens)
        .parse()
        .expect_err("double fault must still fail fast");
    assert_eq!((err.line(), err.column()), (1, 9));
}

/// 形参栈泄漏锁定：坏 struct 的 `<T>` 在错误路径也必须弹出，后续 `T` 应为具名类型而非泛型。
#[test]
fn recoverable_pops_type_params_on_struct_error() {
    let (program, errors) = parse_recoverable("struct Foo<T> {\nbad\n}\nlet x: T = 1");
    assert!(!errors.is_empty(), "broken struct field must error");
    let let_stmt = program
        .statements
        .iter()
        .find_map(|s| match &s.node {
            Stmt::Let(l) if l.name == "x" => Some(l),
            _ => None,
        })
        .expect("let x after the broken struct must survive recovery");
    assert!(
        matches!(&let_stmt.type_annotation, Some(Type::Named(name)) if name == "T"),
        "T outside the broken struct must be Named, not Generic"
    );
}

/// 行首 `*` 为前缀解引用,不与上一行粘连成乘法;同行 `*` 仍为乘法。
#[test]
fn leading_star_is_deref_not_mul_continuation() {
    let src = "fn main() -> i32 {\n let mut b = box(42)\n *b = 100\n return *b\n}";
    let program = parse(src);
    let Stmt::Fn(f) = &program.statements[0].node else {
        panic!("expected a fn statement");
    };
    assert_eq!(f.body.statements.len(), 3);
    let Stmt::Expr(es) = &f.body.statements[1].node else {
        panic!("expected an expression statement");
    };
    let Expr::Assign(a) = &es.expr else {
        panic!("expected an assignment, got {:?}", es.expr);
    };
    let Expr::Unary(u) = &*a.target else {
        panic!("expected a deref target, got {:?}", a.target);
    };
    assert_eq!(u.operator, UnOp::Deref);
}

/// 同行 `*` 仍为乘法(`a * b` 不受行首规则影响)。
#[test]
fn same_line_star_is_still_mul() {
    let program = parse("fn main() -> i32 { let r = 2 * 3 return r }");
    let Stmt::Fn(f) = &program.statements[0].node else {
        panic!("expected a fn statement");
    };
    let Stmt::Let(l) = &f.body.statements[0].node else {
        panic!("expected a let statement");
    };
    let Some(Expr::Binary(b)) = &l.value else {
        panic!("expected a binary expression");
    };
    assert_eq!(b.operator, BinOp::Mul);
}

#[test]
fn closure_expression_parses() {
    let program = parse("fn main() -> i32 {\n let f = |x, y| x + y\n let g = || 42\n let h = |x: i32| -> i32 { return x + 1 }\n return 0\n}");
    let Stmt::Fn(main_fn) = &program.statements[0].node else { panic!("expected fn"); };
    let Stmt::Let(l0) = &main_fn.body.statements[0].node else { panic!("expected let"); };
    let Some(Expr::Closure(c0)) = &l0.value else { panic!("expected closure"); };
    assert_eq!(c0.params.len(), 2);
    assert_eq!(c0.params[0].name, "x");
    assert_eq!(c0.params[1].name, "y");
    assert!(matches!(&c0.body, ClosureBody::Expr(_)));

    let Stmt::Let(l1) = &main_fn.body.statements[1].node else { panic!("expected let"); };
    let Some(Expr::Closure(c1)) = &l1.value else { panic!("expected closure"); };
    assert_eq!(c1.params.len(), 0);

    let Stmt::Let(l2) = &main_fn.body.statements[2].node else { panic!("expected let"); };
    let Some(Expr::Closure(c2)) = &l2.value else { panic!("expected closure"); };
    assert_eq!(c2.params.len(), 1);
    assert_eq!(c2.params[0].param_type, Some(Type::Named("i32".to_string())));
    assert_eq!(c2.return_type, Some(Type::Named("i32".to_string())));
    assert!(matches!(&c2.body, ClosureBody::Block(_)));
}

#[test]
fn fn_type_parses() {
    let program = parse("fn apply(f: fn(i32, str) -> bool) -> bool { return false }");
    let Stmt::Fn(f) = &program.statements[0].node else { panic!("expected fn"); };
    assert_eq!(
        f.params[0].param_type,
        Type::Fn(
            vec![Type::Named("i32".to_string()), Type::Named("str".to_string())],
            Box::new(Type::Named("bool".to_string()))
        )
    );
}

#[test]
fn tuple_destructuring_parses() {
    let program = parse("let (a, mut b) = (1, 2)\nlet (x, (y, mut z)) = pair\nlet mut (m, n) = t");
    let Stmt::Let(l0) = &program.statements[0].node else { panic!("expected let"); };
    let items0 = l0.tuple_pattern.as_ref().expect("expected tuple pattern");
    assert_eq!(items0.len(), 2);
    assert_eq!(items0[0], LetPatternItem::Ident { name: "a".to_string(), mutable: false });
    assert_eq!(items0[1], LetPatternItem::Ident { name: "b".to_string(), mutable: true });

    let Stmt::Let(l1) = &program.statements[1].node else { panic!("expected let"); };
    let items1 = l1.tuple_pattern.as_ref().expect("expected tuple pattern");
    assert_eq!(items1.len(), 2);
    assert_eq!(items1[0], LetPatternItem::Ident { name: "x".to_string(), mutable: false });
    match &items1[1] {
        LetPatternItem::Tuple(sub) => {
            assert_eq!(sub.len(), 2);
            assert_eq!(sub[0], LetPatternItem::Ident { name: "y".to_string(), mutable: false });
            assert_eq!(sub[1], LetPatternItem::Ident { name: "z".to_string(), mutable: true });
        }
        _ => panic!("expected nested tuple"),
    }

    let Stmt::Let(l2) = &program.statements[2].node else { panic!("expected let"); };
    let items2 = l2.tuple_pattern.as_ref().expect("expected tuple pattern");
    assert_eq!(items2[0], LetPatternItem::Ident { name: "m".to_string(), mutable: true });
    assert_eq!(items2[1], LetPatternItem::Ident { name: "n".to_string(), mutable: true });
}

#[test]
fn fstring_parses_to_fstring_expr() {
    let program = parse("let s = f\"ID: {id}, Name: {name}, Escaped: {{}}\"");
    let Stmt::Let(l) = &program.statements[0].node else { panic!("expected let"); };
    let Expr::FString(fs) = l.value.as_ref().expect("expected value") else { panic!("expected fstring"); };
    assert_eq!(fs.template, "ID: {}, Name: {}, Escaped: {{}}");
    assert_eq!(fs.args.len(), 2);
    let Expr::Ident(id) = &fs.args[0] else { panic!("expected ident id"); };
    assert_eq!(id, "id");
    let Expr::Ident(name) = &fs.args[1] else { panic!("expected ident name"); };
    assert_eq!(name, "name");
}

#[test]
fn compound_assignment_parses() {
    let program = parse("x += 1\ny -= 2\nz *= 3\nw /= 4\nm %= 5");
    assert_eq!(program.statements.len(), 5);
    let ops = [
        AssignOp::AddAssign,
        AssignOp::SubAssign,
        AssignOp::MulAssign,
        AssignOp::DivAssign,
        AssignOp::ModAssign,
    ];
    for (i, expected_op) in ops.iter().enumerate() {
        let Stmt::Expr(es) = &program.statements[i].node else {
            panic!("expected expression statement");
        };
        let Expr::Assign(a) = &es.expr else {
            panic!("expected assign expression");
        };
        assert_eq!(a.operator, *expected_op);
    }
}

#[test]
fn weak_box_type_parses() {
    let program = parse("struct Node { next: Box<Node>, weak parent: Box<Node>, child: weak Box<Node> }");
    let Stmt::Struct(s) = &program.statements[0].node else { panic!("expected struct"); };
    assert_eq!(s.fields.len(), 3);
    assert_eq!(s.fields[0].field_type, Type::Box(Box::new(Type::Named("Node".to_string()))));
    assert_eq!(s.fields[1].field_type, Type::Weak(Box::new(Type::Box(Box::new(Type::Named("Node".to_string()))))));
    assert_eq!(s.fields[2].field_type, Type::Weak(Box::new(Type::Box(Box::new(Type::Named("Node".to_string()))))));
}
