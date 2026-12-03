# Huzi 自举子集技术规范（SPEC）

> 本文档合并自原 `hzparse-RFC.md`、`hzast-RFC.md` 与 `hzir-RFC.md`，作为 `huzc-hz` 自举子集的统一技术规范；机读契约表位于 `huzc-hz/test/contract/*.json`。

---

## 一、词法与语法子集（`hzlex` / `hzparse`）

### 1.1 Token 约定
- `kind ∈ { kw | ident | int | float | string | char | punct | eof }`，`text` 为原文或解码值。
- 关键字即 `kind == "kw"` 的文本（`fn/struct/enum/trait/impl/let/mut/if/elif/else/for/in/while/return/break/continue/defer/import/export/match/true/false` 等）。
- 多字符标点由词法层合并：`== != <= >= && || -> => :: ..`；`char` 的 `text` 为码点十进制串，解析器只看 `kind`。

### 1.2 语法子集（EBNF）
```ebnf
program   ::= stmt* eof
stmt      ::= import | export | fn_def | struct_def | enum_def | trait_def | impl_def
            | let_stmt | return | if_stmt | for_stmt | while_stmt | break | continue
            | defer stmt | block | expr ("=" expr)?
block     ::= "{" stmt* "}"
type      ::= "[" type ";" int "]" | "(" ")" | "(" type ("," type)* ")"
            | "fn" "(" (type ("," type)*)? ")" ("->" type)?
            | ident ("::" ident)* ("<" type ("," type)* ">")?
expr      ::= assign
assign    ::= or ("=" assign)?
or        ::= and ("||" and)*            (* 其余层级：&& → ==,!= → <,<=,>,>= *)
            (* → |,^ → & → +,- → *,/,% → 一元 !,-,* → 后缀 *)
postfix   ::= primary ("[" expr "]" | "." (int | ident ["(" args ")"])
                      | "(" args ")" | "?")*
primary   ::= int | float | string | char | true | false | ident_expr
            | "(" expr ("," expr)* ")" | "[" (expr ("," expr)*)? "]"
            | closure_expr | if_expr | match_expr
closure   ::= "||" (block | expr)
            | "|" (ident [":" type] ("," ident [":" type])*)? "|" ("->" type)? (block | expr)
ident_expr::= "box" "(" expr ")" | "null" | "vec" "<" type ">" "(" ")"
            | ident ("<" type ("," type)* ">" (call | struct_lit | ("::" ident (call)?)) | ("::" ident)+ (call)? | struct_lit)?
call      ::= "(" (expr ("," expr)*)? ")"
struct_lit::= "{" ident ":" expr ("," ident ":" expr)* ","? "}"
if_expr   ::= "if" expr block ("elif" expr block)* "else" (if_expr | block)
match_expr::= "match" expr "{" (pattern ("if" expr)? "=>" (block | expr) ","?)* "}"
pattern   ::= "_" | ("-")? (int | float) | string | char | true | false
            | ident ("::" ident)? ("(" (ident ("," ident)*)? ")")?
```

- 顶层条目形状：`import a.b / a::b`；`export p / p::* / p::q`；`fn f<T>(x: T) -> R block`；`struct S<T> { f: T }`；`enum E<T> { V, W(T) }`；`trait T { fn m(self, ...) -> R }`；`impl [T for] S<T> { fn m(self: S<T>, ...) -> R block }`；`let [mut] x [: T] [= expr]`；`for x in expr [".." expr] block`；`while expr block`。
- 边界：不做 `match` 穷尽检查、不做泛型单态化/约束求解、不做上下文变量/作用域检查（只查结构）；游标与深度采用单元素 `vec<i32>` 可变单元实现回溯与 `<` 二义消解。

---

## 二、AST 与 Canonical JSON 规范（`hzast`）

### 2.1 子集边界（P1 子集）
- `Expr`（7 种）：`num` / `bool` / `str` / `var` / `bin` / `un` / `call`
- `Stmt`（7 种）：`let` / `assign` / `if` / `while` / `return` / `print` / `expr`
- `Type`：本期不建模（JSON 不含类型与 Span 行列字段；`Box<Expr>` 内联展开）。
- 超子集节点（`struct/enum/trait/impl/match/closure/for/...`）两侧约定非零退出，不进行比对。

### 2.2 Canonical JSON 形状（紧凑、无空白、键序固定、末尾单 `\n`）
```text
prog := {"fns":[fn,...],"main":[stmt,...]}
expr := {"kind":"num","value":INT}
      | {"kind":"bool","value":true|false}
      | {"kind":"str","value":STRING}
      | {"kind":"var","name":STRING}
      | {"kind":"bin","op":STRING,"left":expr,"right":expr}
      | {"kind":"un","op":STRING,"operand":expr}
      | {"kind":"call","name":STRING,"args":[expr,...]}
stmt := {"kind":"let","name":STRING,"expr":expr}
      | {"kind":"assign","name":STRING,"expr":expr}
      | {"kind":"if","cond":expr,"then":[stmt,...],"else":[stmt,...]}
      | {"kind":"while","cond":expr,"body":[stmt,...]}
      | {"kind":"return","expr":expr}
      | {"kind":"print","expr":expr}
      | {"kind":"expr","expr":expr}
```

### 2.3 字符串转义（与 `huzc` / `std.jsonq` 同口径）
- 仅转义 5 种：`"` → `\"`、`\` → `\\`、`\n` → `\n`、`\r` → `\r`、`\t` → `\t`。
- 非 ASCII 按 UTF-8 字节原样透传（不做 `\u` 转义）。

---

## 三、LLVM 文本 IR 映射与 Lowering 规范（`hzir`）

### 3.1 基础子集（`i32` + 基础控制流）
| Huzi 结构 | LLVM IR 映射 |
| --- | --- |
| `let x = 10` / 遮蔽 | `%x = alloca i32` + `store i32 10, ptr %x`（遮蔽分配新槽 `%x1`） |
| `x + y` 等算术 | `add / sub / mul / sdiv / srem i32` |
| `if c {a} else {b}` | `icmp s* + br i1, label %then, label %else` |
| `while c {b}` | `br label %loop.cond` + `loop.cond` / `loop.body` / `loop.end` |
| `fn f(a:i32)->i32` | `define i32 @f(i32 %a)` |
| `print(i)` / `print("s")` | `call @printf(...)`（`@.fmt.d = c"%d\0A\00"`、`@.fmt.s = c"%s\0A\00"`） |

### 3.2 阶段性扩展模板
- **P4-a（JSON → 文本 IR）**：支持 `s1_hello`、`s2_arith`、`s5_sum` 的 JSON AST 直接 Lowering 为 `.ll` 并经 `clang` 编译。
- **P4-b（`for in ..` 脱糖）**：`for i in a..b` 脱糖为 `i = a` 初值 + `loop.cond (slt b)` + `loop.body` + `loop.end`。
- **P4-c（`vec<i32>` 堆模板）**：`malloc(16 + cap * 4)`，对齐 16 字节双计数头部布局（`[raw+0]` 弱计数、`[raw+8]` 强计数、用户区起于 `raw+16`）。
- **P4-d（泛型单态化与方法直调）**：`id<i32>` 改名单态化为 `@id_i32`；方法调用按修饰名 `@Wrap__get(%struct.Wrap)` 静态直调。
