use clap::Parser;

/// 用于链接最终可执行文件的链接器/工具链
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkerKind {
    /// 自动探测当前平台最佳链接器（Windows: lld-link -> MSVC link.exe -> gcc -> clang；Unix: cc -> clang -> gcc）
    Auto,
    /// 系统默认 C 编译器驱动 `cc`（Linux/macOS 推荐）
    Cc,
    /// Windows MSVC 风格链接器（优先 lld-link，缺失时回退 MSVC link.exe）
    Msvc,
    /// 使用 clang 驱动作为链接器
    Clang,
    /// GCC / MinGW-w64 驱动（`gcc`）
    #[value(alias = "gcc")]
    Mingw,
}

impl std::fmt::Display for LinkerKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            LinkerKind::Auto => "auto",
            LinkerKind::Cc => "cc",
            LinkerKind::Msvc => "msvc",
            LinkerKind::Clang => "clang",
            LinkerKind::Mingw => "mingw",
        };
        f.write_str(s)
    }
}

impl LinkerKind {
    /// 平台默认值：全平台默认使用 `auto` 自动探测本机最佳链接器。
    pub fn platform_default() -> Self {
        LinkerKind::Auto
    }
}

#[derive(clap::Subcommand, Clone, Debug)]
pub enum Command {
    /// 格式化 Huzi 源码文件 (.hz)
    Fmt(FmtArgs),
    /// 使用 huzi.toml 清单构建项目
    Build(BuildArgs),
    /// 编译并立即运行可执行文件
    Run(RunArgs),
    /// 向 huzi.toml 添加依赖
    Add(AddArgs),
    /// 获取并本地缓存依赖包
    Fetch(FetchArgs),
    /// 显式重解闭包并刷新锁定(Matrix 只读预览或落盘重锁)
    Update(UpdateArgs),
    /// 运行 Huzi 测试套件
    Test(TestArgs),
}

#[derive(clap::Args, Clone, Debug)]
pub struct RunArgs {
    /// 输入源码文件 (.hz) 或包含 huzi.toml 的工程目录
    #[arg(default_value = ".")]
    pub target: String,

    /// 显式指定包含 huzi.toml 的工程目录
    #[arg(short, long)]
    pub path: Option<String>,

    /// 使用的链接器
    #[arg(short, long, value_enum, default_value_t = LinkerKind::platform_default())]
    pub linker: LinkerKind,

    /// 发布模式运行
    #[arg(short = 'r', long)]
    pub release: bool,

    /// 传递给被执行程序的参数
    #[arg(last = true)]
    pub args: Vec<String>,
}

#[derive(clap::Args, Clone, Debug)]
pub struct FmtArgs {
    /// 仅检查格式化，不覆盖文件
    #[arg(long)]
    pub check: bool,

    /// 目标文件或目录
    pub path: String,
}

#[derive(clap::Args, Clone, Debug)]
pub struct BuildArgs {
    /// 包含 huzi.toml 的项目目录（默认为当前目录）
    #[arg(short, long, default_value = ".")]
    pub path: String,

    /// 输出的可执行文件路径
    #[arg(short, long)]
    pub output: Option<String>,

    /// 使用的链接器
    #[arg(short, long, value_enum, default_value_t = LinkerKind::platform_default())]
    pub linker: LinkerKind,

    /// 发布模式
    #[arg(short = 'r', long)]
    pub release: bool,
}

#[derive(clap::Args, Clone, Debug)]
pub struct AddArgs {
    /// 依赖包名称
    pub package: String,

    /// 包版本（如 1.0.0）
    #[arg(default_value = "0.1.0")]
    pub version: String,

    /// 本地包路径
    #[arg(long)]
    pub path: Option<String>,
}

#[derive(clap::Args, Clone, Debug)]
pub struct FetchArgs {
    /// 包含 huzi.toml 的项目目录
    #[arg(short, long, default_value = ".")]
    pub path: String,

    /// 离线模式:仅用本地来源(显式 path/全局缓存/vendor)求解,不访问网络
    /// (当前本就零网络,属断言式占位,行为与默认一致)
    #[arg(long)]
    pub offline: bool,

    /// 冻结模式:锁必须已存在且与求解一致,一致则直接成功(不动 vendor/锁),
    /// 不一致直接报错,不写锁(与 `--offline` 互斥)
    #[arg(long)]
    pub frozen: bool,
}

#[derive(clap::Args, Clone, Debug)]
pub struct UpdateArgs {
    /// 仅展示可更新矩阵,不写 vendor/huzi.lock(只读)
    #[arg(long)]
    pub dry_run: bool,

    /// 仅展示指定包的矩阵行(默认全部;求解仍为全闭包,不改写 huzi.toml)
    pub package: Option<String>,

    /// 包含 huzi.toml 的项目目录
    #[arg(short, long, default_value = ".")]
    pub path: String,
}

#[derive(clap::Args, Clone, Debug)]
pub struct TestArgs {
    /// 测试文件或目录路径（默认自动探测 test/cases）
    #[arg(default_value = ".")]
    pub path: String,

    /// 过滤测试用例名称（子串匹配）
    #[arg(short, long)]
    pub filter: Option<String>,

    /// 使用的链接器
    #[arg(short, long, value_enum, default_value_t = LinkerKind::platform_default())]
    pub linker: LinkerKind,

    /// 发布模式运行测试
    #[arg(short = 'r', long)]
    pub release: bool,
}

/// Huzi 编程语言编译器
#[derive(Parser, Debug)]
#[command(name = "huzc")]
#[command(about = "将 Huzi 源码编译为可执行文件")]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// 输入源码文件 (.hz)
    #[arg(short, long)]
    pub input: Option<String>,

    /// 输出文件名（不含扩展名）。默认使用输入文件主干名（`--input foo/bar.hz` -> 当前目录下的 `bar[.exe]`）
    #[arg(short, long)]
    pub output: Option<String>,

    /// 使用的链接器（默认 auto：Windows 优先 lld-link/link.exe，Linux/macOS 优先系统 cc）
    #[arg(short, long, value_enum, default_value_t = LinkerKind::platform_default())]
    pub linker: LinkerKind,

    /// 发布模式：在进程内运行 LLVM `-O2` 优化流水线并开启后端优化。未指定此标志（开发模式）时保持 `-O0` 快速编译
    #[arg(short = 'r', long)]
    pub release: bool,

    /// LLVM 优化级别 (0-3)。优先级高于 `--release`：0 保持未优化，2 对应 `--release`
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..4))]
    pub opt_level: Option<u8>,

    /// 调试模式：嵌入 DWARF 调试信息（编译单元、行号表、局部变量），以便使用 GDB/LLDB 调试可执行文件。由于优化会扰乱行号归属，该选项隐含优化级别 0
    #[arg(short = 'g', long)]
    pub debug: bool,

    /// 以 hzlex 兼容格式逐行打印词法结果（`行:列 类型 文本`）后退出，不做后续编译。
    #[arg(long)]
    pub dump_tokens: bool,

    /// 打印九维解析统计（`fns=.. structs=.. enums=.. traits=.. impls=.. imports=.. exports=.. lets=.. depth=..`）后退出。
    #[arg(long)]
    pub dump_parse_stats: bool,

    /// 以 hzast 兼容的紧凑 JSON 打印整程序（`{"fns":..,"main":..}`）后退出。
    #[arg(long)]
    pub dump_ast_json: bool,

    /// 打印 C2 向量 ID 的单行 JSON（与 `hzast --dump-json <id>` 同口径）后退出。
    #[arg(long)]
    pub ast_json_test: Option<String>,

    /// 仅生成并输出 LLVM IR 文件（`.ll`）后退出，不做后续目标文件生成与链接。
    #[arg(long)]
    pub emit_ir: bool,
}

impl Args {
    /// 有效输出基名：显式 `--output` 优先，否则使用输入文件主干名（`foo/bar.hz` -> `bar`）。若输入路径无法推导主干名则报错退出。
    pub fn effective_output(&self) -> String {
        if let Some(out) = &self.output {
            return out.clone();
        }
        let input = self.input.as_deref().unwrap_or("");
        std::path::Path::new(input)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                crate::die(format!(
                    "无法从输入路径推导输出名,请显式指定 --output: {}",
                    input
                ))
            })
    }

    /// 有效 LLVM 优化级别：显式 `--opt-level` 优先于 `--release`。`-g` 强制为 0 级别以保持行号信息精确。
    pub fn effective_opt_level(&self) -> u8 {
        if self.debug {
            return 0;
        }
        self.opt_level.unwrap_or(if self.release { 2 } else { 0 })
    }
}
