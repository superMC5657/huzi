# Huzi 语言与标准库参考手册 (Reference Manual)

本文档为 Huzi 编程语言的规范与内置标准库函数速查参考。

快速入门与编译器选项请参阅 [`USAGE.md`](../USAGE.md)；循序渐进的语言教程请参阅 [`tutorial.md`](tutorial.md)。

---

## 1. 关键字与语法规范

| 关键字 | 说明 |
|--------|------|
| `fn` | 函数定义 |
| `let` | 变量声明与元组解构绑定（支持 `let (a, b) = ...`、独立 `mut`、嵌套及 `_` 通配） |
| `mut` | 可变变量修饰符 |
| `if` / `elif` / `else` | 条件分支控制 |
| `for` / `in` | 范围或集合循环遍历 |
| `while` | 条件循环 |
| `break` / `continue` | 循环控制跳转 |
| `return` | 函数退出并返回值 |
| `defer` | 函数退出前延迟执行（LIFO） |
| `struct` | 命名结构体声明 |
| `enum` | 枚举（代数数据类型）声明 |
| `match` | 模式匹配表达式 |
| `trait` / `impl` | 接口抽象与静态分发实现 |
| `import` | 模块导入 |
| `export` | 模块导出，与 `import` 对应 |
| `weak` | 弱引用修饰（详见 §4.10） |
| `box(...)` / `null`（非关键字：前者为堆构造语法/builtin，后者为空指针字面量） | 堆指针构造与空值 |

---

## 2. 类型系统与内存语义

| 类型 | 说明 | LLVM IR 表达 | 内存语义 |
|------|------|-------------|---------|
| `i32` / `i64` | 32/64 位有符号整数 | `i32` / `i64` | 值传递 |
| `f32` / `f64` | 32/64 位单/双精度浮点数 | `float` / `double` | 值传递 |
| `bool` | 布尔类型 (`true` / `false`) | `i1` | 值传递 |
| `char` | 8 位字符 | `i8` | 值传递 |
| `str` | 字符串指针（`\0` 结尾） | `ptr` | 指针传递，不可直接原地修改 |
| `[T; N]` | 固定长度数组 | `[N x T]` | 栈分配，按指针寻址传递 |
| `(T1, T2, ...)` | 匿名元组 | `{ T1, T2, ... }` | 栈分配紧凑连续布局 |
| `struct Name` | 命名结构体 | `%struct.Name` | 栈上连续布局，赋值与传参逐字段拷贝 |
| `enum Name` / `enum Name<T>` | 枚举（支持泛型与 payload） | `%enum.Name = { i32, [M x i8] }` | 判别码与 payload 联合存储区，泛型枚举按需单态化特化 |
| `vec<T>` | 动态数组 | `{ ptr, i32, i32 }` | 栈上元数据（指针、长度、容量），底层堆缓冲带 16 字节双计数头部布局（`[-16..-8]` 弱引用计数，`[-8..0]` 强引用计数），确定性作用域析构 (RAII Drop)，赋值自动 retain |
| `Map` / `HashMap` | 键值映射表（默认 `str->i32`） | `{ ptr, i32, i32 }` | 堆上哈希槽与元数据，支持参数与字段 |
| `Map<str, str>` | 键值映射表（`str->str`） | `{ ptr, i32, i32 }` | 值字段为 `ptr`；`map_get` 返回 `(bool, str)` |
| `Map<i32, i32>` | 键值映射表（`i32->i32`） | `{ ptr, i32, i32 }` | 键哈希直接用键值；`map_keys` 返回 `vec<i32>` |
| `Box<T>` | 堆指针泛型 | `ptr` | 堆分配，`T` 为具名结构体或标量（`i32`/`i64`/`f64`/`bool`/`str`）；结构体字段点号自动解引用，标量经前缀 `*b` 显式解引用（直达最内层，逐层空检查），引用计数 (RC) 追踪 |
| `weak Box<T>` | 自动置零弱引用 | `ptr` | 不增加强引用计数，强引用对象析构后读取自动置零为 `null`；两阶段销毁消除循环引用 |
| `fn(T1, T2) -> Ret` | 一等函数与闭包类型 | `{ ptr, ptr }` | 胖指针（函数指针与环境上下文指针），统一支持闭包与顶层函数升格 |

---

## 3. 运算符与优先级

| 类别 | 运算符 | 语义说明 |
|------|--------|---------|
| 算术运算符 | `+`, `-`, `*`, `/`, `%` | 支持整数与浮点数；整数除以零触发 panic |
| 复合赋值运算符 | `+=`, `-=`, `*=`, `/=`, `%=` | 原地算术修改并写回目标，支持变量、数组索引、结构体字段与 Box 解引用 |
| 比较运算符 | `==`, `!=`, `<`, `<=`, `>`, `>=` | 数值、布尔、枚举、指针比较；字符串按字典序对比 |
| 逻辑运算符 | `&&`, `\|\|`, `!` | 布尔逻辑与、或、非 |
| 解引用运算符 | `*b` | `Box<T>` 穿透全部嵌套层直达最内层值；`*b = v` 写回 |
| 位运算符 | `&`, `\|`, `^`, `<<`, `>>` | 整数按位运算与移位 |

> 换行规则：行首 `*` 恒为解引用，不与上一行粘连成乘法。乘法跨行请将 `*` 留在上一行末尾。 |

---

## 4. 标准库内置函数全览

### 4.1 输入输出 (I/O)
- `print(...)`: 打印任意基本类型、`vec`、结构体与 `Box`（自动换行）。
- `read_line() -> str`: 从标准输入读取一行（包含管道重定向）。
- `read_int() -> i32`: 读取整数。
- `read_float() -> f64`: 读取浮点数。
- `is_eof() -> bool`: 标准输入是否读取到 EOF。

### 4.2 命令行参数 (CLI Args)
- `arg_count() -> i32`: 获取参数总数（含程序名）。
- `arg(i: i32) -> str`: 获取第 i 个参数（下标越界返回空串）。
- `arg_ok(i: i32) -> bool`: 检查下标是否有效 (`0 <= i < arg_count()`)。

### 4.3 字符串操作
- `len(s: str) -> i32`: 字符串字节长度。
- `concat(a: str, b: str) -> str`: 字符串拼接。
- `format(tpl: str, args...) -> str`: 字符串模板格式化，以 `{}` 为占位符（支持 `{{` 和 `}}` 转义），编译期校验占位符数量并自动转换为高效拼接。
- `to_string(x) -> str`: 整数或浮点数转换为字符串。
- `split(s: str, d: str) -> vec<str>`: 按分隔符切分字符串。
- `substring(s: str, start: i32, end: i32) -> str`: 取 `[start, end)` 字节子串。
- `trim(s: str) -> str`: 移除首尾 ASCII 空白字符。
- `contains(s: str, sub: str) -> bool`: 是否包含子串。
- `parse_int(s: str) -> (bool, i32)`: 尝试解析整数，失败返回 `(false, 0)`。
- `parse_float(s: str) -> (bool, f64)`: 尝试解析浮点数，失败返回 `(false, 0.0)`。

### 4.4 数学函数 (`math::*`)
- `abs(x)`, `sqrt(x)`, `pow(x, y)`, `sin(x)`, `cos(x)`, `tan(x)`, `floor(x)`, `ceil(x)`, `round(x)`。

### 4.5 系统与进程
- `process_run(cmd: str) -> (i32, str)`: 执行系统 shell 命令行并阻塞捕获其退出码与标准输出。
- `time() -> i64`: 当前 Unix 时间戳（秒）。
- `localtime(ts: i64) -> str`: 将时间戳格式化为 `YYYY-MM-DD hh:mm:ss` 本地时间字符串。
- `env_get(key: str) -> (bool, str)`: 读取环境变量，不存在返回 `(false, "")`。
- `rand() -> i32` / `srand(seed: i32)`: 伪随机数发生器。
- `sleep_ms(ms: i32)`: 毫秒级进程睡眠。
- `exit(code: i32)`: 立即退出进程并返回退出码。
- `panic(msg: str)`: 输出运行时错误信息并以退出码 1 终止。

### 4.6 文件 I/O
- `read_file(path: str) -> str`: 读入全部文件文本（≤2GB）。
- `read_file_ok(path: str) -> bool`: 文件是否存在且可读。
- `read_file_err(path: str) -> str`: 读取失败原因诊断文本。
- `write_file(path: str, content: str) -> bool`: 覆盖写入文件内容。

### 4.7 哈希表 (HashMap)
- `map_new() -> Map`: 创建哈希表（裸 `Map` 为 `str->i32`；`let m: Map<str, str> = map_new()` / `let m: Map<i32, i32> = map_new()` 切换特化）。
- `map_put(m: Map, k: str, v: i32)` / `map_get(m: Map, k: str) -> (bool, i32)`: 插入或更新 / 读取键值（不存在返回 `(false, 0)`）。
- `map_put(m: Map<str, str>, k: str, v: str)` / `map_get(m: Map<str, str>, k: str) -> (bool, str)`: 字符串值特化。
- `map_put(m: Map<i32, i32>, k: i32, v: i32)` / `map_get(m: Map<i32, i32>, k: i32) -> (bool, i32)`: 整数键特化。
- `map_has(m, k) -> bool`: 检查键是否存在（键类型随特化）。
- `map_remove(m, k) -> bool`: 删除指定键。
- `map_len(m) -> i32`: 当前键值对数量。
- `map_keys(m) -> vec<K>`: 提取哈希表全部非空键列表（`K` 为 `str` 或 `i32`，随特化）。

### 4.8 网络通信 (TCP)
- `tcp_connect(host: str, port: i32) -> i32`: 连接服务器，返回套接字描述符（失败返回 `-1`）。
- `tcp_listen(port: i32) -> i32`: 开启 TCP 监听。
- `tcp_accept(listener: i32) -> i32`: 接受传入连接。
- `tcp_send(sock: i32, data: str) -> i32`: 发送字符串；实参个数/类型不匹配编译期拒绝（负例 `tcp_send_arity`）。
- `tcp_recv(sock: i32, max_len: i32) -> str`: 接收最多指定字节数。
- `tcp_close(sock: i32)`: 关闭套接字。

### 4.9 多线程并发 (Threading)
- `spawn(func, [arg: i32|i64]) -> i64`: 创建子线程并可选传入参数，返回线程句柄。
- `join(handle: i64) -> i32`: 等待子线程结束并获取返回值；句柄须为整数，否则编译期拒绝（负例 `join_bad_type`）。
- `chan_new(cap: i32) -> i64`: 创建字符串通道（容量收敛到 1..=4096），返回句柄。
- `chan_send(ch: i64, msg: str) -> bool`: 发送消息；缓冲满时阻塞直至有空间；句柄为 null 返回 false（非 null 无效句柄未做校验，勿传垃圾值）；句柄/消息类型不匹配编译期拒绝（负例 `chan_send_bad_handle`）。
- `chan_recv(ch: i64) -> str`: 接收消息；缓冲空时阻塞直至有消息；句柄为 null 返回空串（非 null 无效句柄未做校验，勿传垃圾值）。

### 4.10 内存管理与引用计数

Huzi 采用确定性作用域析构（RAII Drop）与双计数弱引用（Swift 风格）统一内存模型：
- `vec<T>` 与 `Box<T>` 采用底层统一的 16 字节头部布局（`[-16..-8]` 为弱引用计数 `weak_count`，`[-8..0]` 为强引用计数 `strong_count`）。出局部作用域块、循环单次迭代、函数返回或 `?` 报错短路时确定性全自动释放，零 GC 停顿与无开销即时回收。
- **自动置零弱引用 (Zeroing Weak References)**：语法支持 `weak Box<T>` 作为结构体字段或局部变量类型。弱引用不增加强引用计数，从根本上打破父子节点、双向链表、树形结构或观察者模式中的循环引用。
- **Auto-Zeroing 安全机制**：当目标对象的强引用计数归零并析构后，所有指向该对象的 `weak Box<T>` 引用在被访问时均会自动求值为 `null`，彻底杜绝野指针与悬垂指针。
- **两阶段物理销毁 (Cascade Deinit & Free)**：强引用清零时立即触发析构并释放隐式弱计数；当全部弱引用也清零时彻底 `free` 释放底层 16 字节堆外壳。若对象未被任何 weak 引用关联，强引用归零当场释放内存，零性能回退。
- 赋值别名（如 `let v2 = v1`）底层自动 retain 递增引用计数，各自出作用域时 release 递减，引用计数归零时安全自动 free 底层缓冲区，杜绝野指针与 double-free。
- 原生内置 `free_str(s: str)`, `free_vec(v: vec<T>)`, `free_box(b: Box<T>)` 提供显式手动释放能力，释放后槽位置安全空态（二次 `free` 为 no-op），与自动 Drop 100% 兼容。
- `ref_count(b: Box<T>) -> i32`: 检查当前 `Box` 的强引用计数（`null` 返回 0）。
- `weak_count(b: Box<T> | weak Box<T>) -> i32`: 检查当前对象的弱引用计数（含强引用集合持有的 1 个隐式弱计数；`null` 返回 0）。

**浅释放泄漏陷阱**：`free_vec` 只释放 `vec` 自身的 `data` 缓冲区，不释放元素内部的堆内存；`free_box` 只释放 `Box` 自身槽，不递归释放其字段中的堆内存。因此 `vec<str>`、`vec<vec<T>>` 或含堆字段的 `Box`，必须先逐元素 / 逐字段调用 `free_*`，再释放外层容器，否则内部堆内存泄漏。

**Box 标量与嵌套**：`Box<T>` 的 `T` 可为具名结构体或标量（`i32`/`i64`/`f64`/`bool`/`str`，另含 `u32`/`u64`/`f32`/`char`）；`Box<Box<T>>` 每层独立堆单元与 RC 头，不退化。标量经 `*b` 读写（`let mut b = box(42)`，`print(*b)`，`*b = 100`），结构体字段仍点号自动解引用。`print(b)` 直接打印内容（空为 `null`）。

**Box 循环引用与弱引用解决方案**：本语言无精确 GC（不做 tracing 收集）。过去若使用强引用 `Box<T>` 双向互指（A → B → A），RC 无法自动回收，需手动 `free_box` 打破环。**现推荐完全使用 `weak Box<T>`**（例如子节点持有父节点 `parent: weak Box<Node>`），强弱配合彻底消除循环引用，无需任何手动 `free_box` 或 `defer` 打破环，作用域结束 100% 全自动确定性回收（测试用例参见 `test/cases/74_weak_reference.hz`）。诊断时用 `ref_count` 与 `weak_count` 做快照。编译器仅在类型定义层面拦截按值无限递归（A → B → A 的结构体 / 枚举字段，负例 `box_cycle_value`）。

**含堆结构体按值使用编译错**：含 `vec` / `Box` 字段的结构体禁止按值传递/返回/`let` 绑定/赋值/字面量构造（按值拷贝会导致堆内存别名且引用计数未跟进，曾致 `0xC0000374` 堆损坏）。顶层 `Box` / `weak` 与纯标量结构体不受影响。报错会给出 `Box<...>` 改法或拆参指引（负例 `env_byvalue_chain.compile_fail`、`env_byvalue_let_assign.compile_fail`，对照正例 `huzc/test/cases/env_box_ok.hz`）。

### 4.11 HTTP 客户端（自举标准库 `std.http`，基于 TCP）

- `http_build_request(host: str, path: str) -> str`：构造 GET 请求报文（`path` 为空时取 `/`）。
- `http_build_request_with_headers(host: str, method: str, path: str, headers: str, body: str) -> str`：构造通用请求报文（`method` 为空取 `GET`，`path` 为空取 `/`；`headers` 为附加头行，可为空串，末尾缺 `\r\n` 自动补齐；`body` 长度自动拼 `Content-Length` 并原样追加请求体）。
- `http_status_code(resp: str) -> i32`：解析响应首行状态码；非 HTTP 响应或无法解析返回 `0`。
- `http_body(resp: str) -> str`：取 `\r\n\r\n` 之后的 body；未找到头部结束符返回空串。
- `http_parse(resp: str) -> Result<str>`：状态码 2xx 返回 `Ok(body)`，否则返回 `Err("http status <code>")`；**非 2xx 不得当成功使用**（负例 `http_status_non2xx`）。
- `http_get(host: str, port: i32, path: str) -> Result<str>`：发起 GET 请求，返回完整 body（2xx）或错误信息。
- `http_request(method: str, host: str, port: i32, path: str, headers: str, body: str) -> Result<str>`：发起任意方法请求（`headers`/`body` 可为空串），返回完整 body（2xx）或错误信息；自定义头经此传入。
- `http_post(host: str, port: i32, path: str, body: str) -> Result<str>`：发起 POST 请求（固定 `Content-Type: text/plain`），返回完整 body（2xx）或错误信息。
- 限制：仅文本响应（NUL 字节会截断）、无 chunked、无 keep-alive、无 TLS；错误类型固定为 `Result<str>`。

### 4.12 高阶迭代与闭包原语 (自举标准库 `alloc.vec_algo`)

- `vec_map<T, U>(v: vec<T>, f: fn(T) -> U) -> vec<U>`: 对动态数组中每个元素应用函数/闭包 `f`，收集并返回新的映射数组。
- `vec_filter<T>(v: vec<T>, pred: fn(T) -> bool) -> vec<T>`: 过滤动态数组，仅保留使谓词 `pred` 返回 `true` 的元素。
- `vec_fold<T, Acc>(v: vec<T>, init: Acc, f: fn(Acc, T) -> Acc) -> Acc`: 从初始累加值 `init` 开始，依次结合元素应用折叠函数 `f`，返回最终累积结果。
- `vec_any<T>(v: vec<T>, pred: fn(T) -> bool) -> bool`: 检查动态数组中是否存在任意元素满足谓词 `pred`。
- `vec_all<T>(v: vec<T>, pred: fn(T) -> bool) -> bool`: 检查动态数组中是否所有元素均满足谓词 `pred`。
- `vec_count<T>(v: vec<T>, pred: fn(T) -> bool) -> i32`: 统计动态数组中满足谓词 `pred` 的元素数量。
- `vec_take<T>(v: vec<T>, n: i32) -> vec<T>`: 获取动态数组前 `n` 个元素（若 `n <= 0` 返回空向量，若 `n >= len` 返回全量拷贝）。
- `vec_skip<T>(v: vec<T>, n: i32) -> vec<T>`: 跳过动态数组前 `n` 个元素，返回由剩余元素组成的新动态数组。
- `vec_for_each<T>(v: vec<T>, f: fn(T) -> ())`: 依次对动态数组每个元素执行副作用闭包 `f`。

### 4.13 核心枚举与结构体流式固有方法 (`core.option`, `core.result`)

- **`Option<T>`**（代数数据类型：`enum Option<T> { Some(T), None }`）：
  - `opt.is_some() -> bool`: 判断是否为 `Some`。
  - `opt.is_none() -> bool`: 判断是否为 `None`。
  - `opt.unwrap() -> T`: 获取内部值；若为 `None` 则触发 `panic("called Option::unwrap on a None value")`。
  - `opt.unwrap_or(default: T) -> T`: 获取内部值；若为 `None` 则返回提供的默认值 `default`。
  - `opt.map(f: fn(T) -> U) -> Option<U>`: 对内部值应用变换函数，返回映射后的 `Option<U>`。
  - `opt.and_then(f: fn(T) -> Option<U>) -> Option<U>`: 链式绑定函数（Monadic bind），支持级联可能返回 None 的后续步骤。
- **`Result<T>`**（错误处理结构体：`struct Result<T> { ok: bool, value: T, err: str }`）：
  - `res.is_ok() -> bool`: 判断计算是否成功。
  - `res.is_err() -> bool`: 判断计算是否失败。
  - `res.unwrap() -> T`: 获取成功值；若失败则触发 `panic("called Result::unwrap on an Err value: ...")`。
  - `res.unwrap_or(default: T) -> T`: 获取成功值；若失败则返回默认值 `default`。
  - `res.err_msg() -> str`: 获取错误描述字符串。与后缀 `?` 运算符完全互通互补。

### 4.14 进程创建与子进程管理 (自举标准库 `std.process`)

- `process_run(cmd: str) -> (i32, str)`：执行系统命令并阻塞捕获其退出码与标准输出。
- `command_new(program: str) -> Command`：创建 `Command` 构建器实例。
- `command_arg(self: Command, a: str) -> Command`：追加单个命令行实参。
- `command_output(self: Command) -> Output`：执行构建的命令，返回 `Output` 结构体。
- `run(cmd: str) -> Output`：直接执行命令行字符串，返回 `Output` 结构体。
- `output_is_success(out: Output) -> bool`：判断退出码是否为 `0`。
- `output_exit_code(out: Output) -> i32`：获取命令退出码（`0` 表示成功）。
- `output_stdout(out: Output) -> str`：获取子进程捕获的标准输出文本。

### 4.15 跨平台路径处理 (自举标准库 `std.path`)

- `is_sep(ch: str) -> bool`：判断单字符字符串是否为路径分隔符（`/` 或 `\`）。
- `is_abs(p: str) -> bool`：判断路径是否为绝对路径（支持 POSIX `/`、Windows 盘符 `C:\` 及 UNC 共享路径 `\\`）。
- `path_join(a: str, b: str) -> str`：安全拼接两个路径分量，自动规范化分隔符。
- `base(p: str) -> str`：提取路径的文件名或末级目录名。
- `dir(p: str) -> str`：提取父目录路径（若无父级或为空串返回 `"."`）。
- `ext(p: str) -> str`：提取文件扩展名（不含点号 `.`，无扩展名返回空串）。
- `stem(p: str) -> str`：提取文件名主干（不含扩展名，保留前导点如 `.gitignore`）。
- `normalize(p: str) -> str`：路径正规化（消除冗余的 `./` 分量并折叠 `../` 父级跳转）。

---

## 5. 运行时错误列表

| 错误信息 | 触发条件 |
|---------|---------|
| `division by zero` | 整数除以 0 |
| `modulo by zero` | 整数对 0 取模 |
| `array index out of bounds` | 数组访问越界 |
| `vec index out of bounds` | 动态数组下标越界 |
| `vec pop from empty vec` | 空 `vec` 执行 `pop` 弹出 |
| `string index out of bounds` | 字符串字符下标越界 |
| `substring out of bounds` | 子串切片区间越界或倒置 |
| `dereference of null Box` | 对空 `Box` 执行 `*b` 解引用 |

---

## 6. 代码格式化规范与归一化范围说明

- **工具命令**：`huzc fmt [files/dirs]` 与 `huzc fmt --check`。
- **排版归一化**：统一采用 4 空格缩进；规范二元运算符与逗号两侧空格；括号与大括号格式归一化；保持严格幂等性（第二次运行零 diff）。
- **注释保留范围说明**：当前版本 `huzc fmt` 为基于 AST 语法树的代码美化器（AST Pretty Printer）。`//` 与 `#` 行注释格式化后原样保留（整行注释按语句回插，行尾注释随语句拼接）；个别位置如结构体字段间可能整体偏移但不丢失。

---

## 7. 新增 builtin 同步 checklist（与代码同提交）

- `reference.md` 补签名：按第 4 节分组追加 `签名 + 语义 + 返回约定`。
- `STATUS.md` 打勾：在"标准库内置"清单对应分组同步勾选。
- `test/cases/` 补示例：正例可运行、非法输入不 abort（配负例）。

---

## 8. 方法调用、固有实现块与 UFCS (统一函数调用)

### 8.1 固有实现块 (Inherent `impl`) 与关联静态方法
无需声明 `trait`，即可直接为具名结构体定义专属固有方法与关联静态函数：
```huzi
struct Point {
    x: i32,
    y: i32,
}

impl Point {
    # 静态构造函数: 首参数无需 self，返回类型支持标注 Self
    fn new(x: i32, y: i32) -> Self {
        return Point { x: x, y: y }
    }

    # 静态工厂方法: 方法体内支持使用 Self { ... } 构造
    fn origin() -> Self {
        return Self { x: 0, y: 0 }
    }

    # 实例方法: 首参数为 self，参数与返回类型均支持 Self 别名
    fn add(self: Point, other: Self) -> Self {
        return Self { x: self.x + other.x, y: self.y + other.y }
    }

    fn scale(self, factor: i32) -> Self {
        return Self { x: self.x * factor, y: self.y * factor }
    }
}
```
- **静态方法调用**：通过 `Type::method(args...)`（如 `Point::new(3, 4)`、`Point::origin`）直接调用关联静态方法；返回值无缝支持后续实例链式调用（如 `Point::new(1, 2).scale(3)`）。
- **`Self` 类型别名**：在 `impl TargetType` 块的方法参数、返回类型（`-> Self`）以及方法体内部字面量构造（`Self { ... }`）中，`Self` 均作为目标类型的规范别名，编译期自动映射。
- **`self` 形参**：实例方法首参数可简写为 `self`（编译器自动赋予目标结构体类型）或显式标注 `self: Point`。
- **命名规整**：内部脱糖为 `Point__new(x, y)` 与 `Point__scale(self, factor)` 等顶层静态函数，零额外运行时抽象开销。

### 8.2 UFCS (Uniform Function Call Syntax) 统一函数调用
Huzi 支持点号方法调用语法 `receiver.method(args...)` 的多阶分派：
1. **固有 / Trait 方法**：优先查找接收者类型上的固有方法或已实现的 Trait 方法，重写为 `Type__method(receiver, args...)`。
2. **向量专属前缀降解**：当接收者推导为 `vec` 且存在 `vec_{method}`（如 `vec_map`, `vec_filter`, `vec_fold`, `vec_take`, `vec_skip` 等）时，自动降解为 `vec_{method}(receiver, args...)`。
3. **顶层/内置函数降解**：查找同名自由函数或内置操作（如 `v.len()`, `v.push(x)`, `v.pop()`, `s.trim()`, `s.contains(...)`，以及用户自定义 `fn double(x: i32) -> i32` 后的 `5.double()`），重写为 `func(receiver, args...)`。
4. **自然链式调用**：支持流畅的链式方法级联，如 `p.scale(2).length_sq()`、`v.filter(|x| x > 2).take(3).map(|x| x * 10)` 或 `opt.map(|x| x + 1).unwrap_or(0)`。

### 8.3 模式匹配、字面量与 Match Guards 守卫
Huzi 提供了强大的模式匹配能力，支持对枚举、标量值（整数、浮点、布尔、字符、字符串）进行解构与条件分流：

1. **字面量模式与变量绑定**：
   - 标量值直接匹配：`0 => ...`, `-1 => ...`, `true => ...`, `'a' => ...`, `"hello" => ...`。
   - 变量捕获模式：`ident => ...` 将待匹配项捕获为分支内的局部变量。
2. **Match Guards 守卫表达式**：
   - 语法：`pattern if condition => body`。
   - 语义：仅当模式匹配且守卫表达式求值为 `true` 时才进入该分支体；若守卫求值为 `false`，则自动回退并继续尝试后续匹配分支。
   - 示例：
     ```huzi
     match opt {
         Option::Some(x) if x > 0 => print("positive: ", x),
         Option::Some(x) if x == 0 => print("zero"),
         Option::Some(x) => print("negative: ", x),
         Option::None => print("none"),
     }
     ```
3. **穷尽性保证与类型兼容**：
   - 枚举匹配要求所有变体均被**无守卫**的分支覆盖，或提供无守卫的通配符 `_` / 变量兜底分支。
   - 标量值（取值空间无限）匹配强制要求包含无守卫的 `_` 或变量兜底分支。
   - 布尔类型匹配要求同时包含无守卫的 `true` 与 `false` 分支，或提供通配符兜底。
   - 守卫表达式必须求值为 `bool` 类型，模式与待匹配项类型必须严格兼容。

### 8.4 元组解构变量绑定
支持在 `let` 语句中对元组进行直接解构绑定：
- **基础与独立可变性**：`let (a, b) = expr`，支持元素级声明 `mut`，如 `let (mut a, b) = (1, 2)`。
- **整组继承修饰**：`let mut (a, b) = expr`，整组所有解构出的变量均为可变。
- **嵌套与通配忽略**：支持多层嵌套解构 `let (a, (b, c)) = expr` 与使用 `_` 忽略不需要的字段 `let (x, _) = expr`。

### 8.5 字符串插值 (f-string) 与格式化
Huzi 原生支持插值字符串与格式化内置函数：
- **`format(tpl, args...)` 内置函数**：首参数为模板字符串字面量，后续参数与 `{}` 占位符一一对应；大括号字面量使用 `{{` 与 `}}` 转义；编译期自动解糖为零额外开销的 `concat` 与 `to_string` 调用，若占位符与参数数量不匹配在编译期报错。
- **`f"..."` 字符串插值语法糖**：在双引号字符串前加 `f` 或 `F` 前缀，花括号内可嵌入任意合法表达式（如 `f"Point({self.x}, {self.y})"`、`f"Math: {a} + {b} = {a + b}"`）；解析器直接将其脱糖展开为对 `format` 内置函数的调用；支持链式方法调用（如 `f"Hello, {name}!".len()`）。

### 8.6 复合赋值运算符
支持对各类左值目标执行原地算术计算并写回：
- **操作符集合**：`+=`（加法赋值）、`-=`（减法赋值）、`*=`（乘法赋值）、`/=`（除法赋值）、`%=`（取模赋值）。
- **左值目标支持**：
  - 普通局部变量：`x += 1`
  - 数组/向量元素索引：`arr[idx] += 10`（索引表达式只求值一次，无重复副作用）
  - 结构体字段：`p.x += 5`
  - 堆指针解引用：`*b += 1`
- **类型系统**：严格遵守静态强类型安全，右值整型向左值浮点数支持自动隐式拓宽。



