use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cli::LinkerKind;
use crate::paths::{OutputPaths, path_to_str};

/// 宿主机平台分类，决定默认链接器探测顺序与系统库列表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostPlatform {
    Windows,
    Linux,
    MacOs,
}

impl HostPlatform {
    fn current() -> Self {
        if cfg!(target_os = "windows") {
            HostPlatform::Windows
        } else if cfg!(target_os = "macos") {
            HostPlatform::MacOs
        } else {
            HostPlatform::Linux
        }
    }
}

/// 链接输入与调试开关描述。
#[derive(Clone, Copy, Debug)]
struct LinkSpec<'a> {
    exe_path: &'a Path,
    obj_path: &'a Path,
    debug: bool,
}

/// 经探测解析后的实际外部链接驱动。
#[derive(Clone, Debug, PartialEq, Eq)]
enum ResolvedDriver {
    LldLink,
    MsvcLink(String),
    Cc,
    CcWindowsMsvc,
    Clang,
    Gcc,
}

/// 结构化的外部链接器调用参数，便于纯单元测试校验。
#[derive(Clone, Debug, PartialEq, Eq)]
struct LinkInvocation {
    program: String,
    args: Vec<String>,
}

/// 链接阶段入口：解析平台链接器驱动、构造参数并执行链接。
pub fn link(paths: &OutputPaths, linker: LinkerKind, debug: bool, quiet: bool) -> Result<(), String> {
    let platform = HostPlatform::current();
    let driver = resolve_driver(linker, platform)?;
    let spec = LinkSpec {
        exe_path: &paths.exe_path,
        obj_path: &paths.obj_path,
        debug,
    };
    let invocation = build_invocation(&driver, platform, std::env::consts::ARCH, spec)?;
    if !quiet {
        let label = Path::new(&invocation.program)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&invocation.program);
        println!("  {} args: {}", label, invocation.args.join(" "));
    }
    let args_ref: Vec<&str> = invocation.args.iter().map(|s| s.as_str()).collect();
    run_command(&invocation.program, &args_ref)
}

/// 运行外部命令并在失败时返回包含标准输出/错误的诊断信息。
fn run_command(cmd: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run {}: {}", cmd, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("{} error:\nstdout: {}\nstderr: {}", cmd, stdout, stderr));
    }
    Ok(())
}

/// 按用户指定的 `LinkerKind` 与宿主机平台解析实际链接驱动。
fn resolve_driver(linker: LinkerKind, platform: HostPlatform) -> Result<ResolvedDriver, String> {
    resolve_driver_with(
        linker,
        platform,
        |name| find_in_path(name).is_some(),
        find_msvc_link,
        probe_cc_is_windows_msvc,
    )
}

/// 可注入探测函数的主解析逻辑，供正式流程与单元测试共用。
fn resolve_driver_with<FHas, FMsvc, FCcMsvc>(
    linker: LinkerKind,
    platform: HostPlatform,
    mut has_tool: FHas,
    mut probe_msvc_link: FMsvc,
    mut probe_cc_msvc: FCcMsvc,
) -> Result<ResolvedDriver, String>
where
    FHas: FnMut(&str) -> bool,
    FMsvc: FnMut() -> Option<PathBuf>,
    FCcMsvc: FnMut() -> bool,
{
    match linker {
        LinkerKind::Cc => {
            if platform == HostPlatform::Windows && probe_cc_msvc() {
                Ok(ResolvedDriver::CcWindowsMsvc)
            } else {
                Ok(ResolvedDriver::Cc)
            }
        }
        LinkerKind::Clang => Ok(ResolvedDriver::Clang),
        LinkerKind::Mingw => Ok(ResolvedDriver::Gcc),
        LinkerKind::Msvc => {
            if has_tool("lld-link") {
                return Ok(ResolvedDriver::LldLink);
            }
            if let Some(msvc_path) = probe_msvc_link() {
                return Ok(ResolvedDriver::MsvcLink(
                    msvc_path.to_string_lossy().into_owned(),
                ));
            }
            // 两者均缺失时仍回退 lld-link，交由执行期报出明确的缺工具错误。
            Ok(ResolvedDriver::LldLink)
        }
        LinkerKind::Auto => resolve_auto_driver(platform, has_tool, probe_msvc_link),
    }
}

/// `--linker auto` 下的宿主机自动探测回退链。
fn resolve_auto_driver<FHas, FMsvc>(
    platform: HostPlatform,
    mut has_tool: FHas,
    mut probe_msvc_link: FMsvc,
) -> Result<ResolvedDriver, String>
where
    FHas: FnMut(&str) -> bool,
    FMsvc: FnMut() -> Option<PathBuf>,
{
    match platform {
        HostPlatform::Windows => {
            if has_tool("lld-link") {
                Ok(ResolvedDriver::LldLink)
            } else if let Some(msvc_path) = probe_msvc_link() {
                Ok(ResolvedDriver::MsvcLink(
                    msvc_path.to_string_lossy().into_owned(),
                ))
            } else if has_tool("gcc") {
                Ok(ResolvedDriver::Gcc)
            } else if has_tool("clang") {
                Ok(ResolvedDriver::Clang)
            } else {
                Err(
                    "未在 PATH 中找到可用的链接器（已尝试 lld-link、MSVC link.exe、gcc、clang）；请安装任一工具链或通过 --linker 显式指定"
                        .to_string(),
                )
            }
        }
        HostPlatform::Linux | HostPlatform::MacOs => {
            if has_tool("cc") {
                Ok(ResolvedDriver::Cc)
            } else if has_tool("clang") {
                Ok(ResolvedDriver::Clang)
            } else if has_tool("gcc") {
                Ok(ResolvedDriver::Gcc)
            } else {
                Err(
                    "未在 PATH 中找到可用的链接器（已尝试 cc、clang、gcc）；请安装系统 C 工具链或通过 --linker 显式指定"
                        .to_string(),
                )
            }
        }
    }
}

/// 根据驱动类型、目标平台与架构构建完整的命令行调用参数。
fn build_invocation(
    driver: &ResolvedDriver,
    platform: HostPlatform,
    arch: &str,
    spec: LinkSpec<'_>,
) -> Result<LinkInvocation, String> {
    let exe_str = path_to_str(spec.exe_path)?;
    let obj_str = path_to_str(spec.obj_path)?;
    match driver {
        ResolvedDriver::LldLink => Ok(LinkInvocation {
            program: "lld-link".to_string(),
            args: msvc_link_args(false, exe_str, obj_str, spec.debug),
        }),
        ResolvedDriver::MsvcLink(path) => Ok(LinkInvocation {
            program: path.clone(),
            args: msvc_link_args(true, exe_str, obj_str, spec.debug),
        }),
        ResolvedDriver::Cc => Ok(LinkInvocation {
            program: "cc".to_string(),
            args: posix_cc_args(platform, exe_str, obj_str, spec.debug),
        }),
        ResolvedDriver::CcWindowsMsvc => Ok(LinkInvocation {
            program: "cc".to_string(),
            args: windows_cc_msvc_args(exe_str, obj_str, spec.debug),
        }),
        ResolvedDriver::Gcc => Ok(LinkInvocation {
            program: "gcc".to_string(),
            args: posix_cc_args(platform, exe_str, obj_str, spec.debug),
        }),
        ResolvedDriver::Clang => Ok(LinkInvocation {
            program: "clang".to_string(),
            args: clang_link_args(platform, arch, exe_str, obj_str, spec.debug),
        }),
    }
}

/// 构造 `lld-link` / MSVC `link.exe` 公共参数。
/// 不覆盖 `/ENTRY`：默认控制台入口 `mainCRTStartup` 会初始化 CRT 并以真实 `(argc, argv)` 调用 `main`。
fn msvc_link_args(nologo: bool, exe_str: &str, obj_str: &str, debug: bool) -> Vec<String> {
    let mut args = Vec::with_capacity(11);
    if nologo {
        args.push("/NOLOGO".to_string());
    }
    args.push(format!("/OUT:{}", exe_str));
    if debug {
        args.push("/DEBUG".to_string());
    }
    args.extend([
        "/DEFAULTLIB:ucrt.lib".to_string(),
        "/DEFAULTLIB:msvcrt.lib".to_string(),
        "/DEFAULTLIB:legacy_stdio_definitions.lib".to_string(),
        "/DEFAULTLIB:kernel32.lib".to_string(),
        // CommandLineToArgvW（main 中的 UTF-8 argv 修复逻辑）位于 shell32 中。
        "/DEFAULTLIB:shell32.lib".to_string(),
        "/DEFAULTLIB:ws2_32.lib".to_string(),
        obj_str.to_string(),
    ]);
    args
}

/// 构造通用 C 编译器驱动（`cc` / `gcc`）链接参数。
fn posix_cc_args(platform: HostPlatform, exe_str: &str, obj_str: &str, debug: bool) -> Vec<String> {
    let mut args = vec!["-o".to_string(), exe_str.to_string()];
    if debug {
        args.push("-g".to_string());
    }
    args.push(obj_str.to_string());
    match platform {
        HostPlatform::Windows => {
            args.push("-lshell32".to_string());
            args.push("-lws2_32".to_string());
        }
        HostPlatform::Linux => {
            args.push("-lm".to_string());
            args.push("-lpthread".to_string());
        }
        HostPlatform::MacOs => {
            // macOS libSystem 已内置数学函数与 pthread，无需额外 -lm / -lpthread。
        }
    }
    args
}

/// 构造 Windows 下指向 MSVC `clang` 的 `cc` 驱动参数（无需再强传 `-target`）。
fn windows_cc_msvc_args(exe_str: &str, obj_str: &str, debug: bool) -> Vec<String> {
    let mut args = vec!["-o".to_string(), exe_str.to_string()];
    if debug {
        args.push("-g".to_string());
    }
    args.push(obj_str.to_string());
    append_windows_msvc_clang_libs(&mut args);
    args
}

/// Windows MSVC ABI 下 clang 风格的默认系统链接库列表。
fn append_windows_msvc_clang_libs(args: &mut Vec<String>) {
    args.extend([
        "-lucrt".to_string(),
        "-llegacy_stdio_definitions".to_string(),
        "-lkernel32".to_string(),
        "-lshell32".to_string(),
        "-lws2_32".to_string(),
    ]);
}

/// 构造 `clang` 驱动链接参数（显式传入目标三元组与平台运行库）。
fn clang_link_args(
    platform: HostPlatform,
    arch: &str,
    exe_str: &str,
    obj_str: &str,
    debug: bool,
) -> Vec<String> {
    let mut args = vec![
        "-o".to_string(),
        exe_str.to_string(),
        "-target".to_string(),
        clang_target(platform, arch),
    ];
    if debug {
        args.push("-g".to_string());
    }
    args.push(obj_str.to_string());
    match platform {
        HostPlatform::Windows => append_windows_msvc_clang_libs(&mut args),
        HostPlatform::Linux => {
            args.push("-lm".to_string());
            args.push("-lpthread".to_string());
        }
        HostPlatform::MacOs => {}
    }
    args
}

/// clang 驱动的主机目标三元组（Host target triple）。
fn clang_target(platform: HostPlatform, arch: &str) -> String {
    let norm_arch = match arch {
        "aarch64" => "aarch64",
        _ => "x86_64",
    };
    match platform {
        HostPlatform::Windows => format!("{}-pc-windows-msvc", norm_arch),
        HostPlatform::MacOs => format!("{}-apple-darwin", norm_arch),
        HostPlatform::Linux => format!("{}-unknown-linux-gnu", norm_arch),
    }
}

/// 检查路径是否为可执行的普通文件。
#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

/// 按 `PATH` 顺序收集所有匹配的可执行文件候选路径。
fn find_in_path_candidates(name: &str) -> Vec<PathBuf> {
    let Some(path_var) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for dir in std::env::split_paths(&path_var) {
        let mut names = vec![name.to_string()];
        if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
            names.push(format!("{}.exe", name));
        }
        for cand_name in names {
            let cand = dir.join(cand_name);
            if is_executable_file(&cand) {
                hits.push(cand);
            }
        }
    }
    hits
}

/// 返回 `PATH` 中第一个匹配的可执行文件。
fn find_in_path(name: &str) -> Option<PathBuf> {
    find_in_path_candidates(name).into_iter().next()
}

/// 遍历 `PATH` 中全部 `link.exe`，跳过 Git Bash / MSYS2 的 GNU coreutils `link.exe`，
/// 仅当 `/?` 输出包含 Microsoft / `/DEFAULTLIB` 特征时认定为 MSVC 链接器。
fn find_msvc_link() -> Option<PathBuf> {
    for cand in find_in_path_candidates("link.exe") {
        let Ok(out) = Command::new(&cand).arg("/?").output() else {
            continue;
        };
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stdout.contains("Microsoft")
            || stdout.contains("/DEFAULTLIB")
            || stderr.contains("Microsoft")
            || stderr.contains("/DEFAULTLIB")
        {
            return Some(cand);
        }
    }
    None
}

/// 探测 Windows 上显式指定的 `cc` 是否指向 MSVC 目标三元组的 `clang`。
fn probe_cc_is_windows_msvc() -> bool {
    let Ok(out) = Command::new("cc").arg("-dumpmachine").output() else {
        return false;
    };
    let machine = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
    machine.contains("windows-msvc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_auto_windows_prefers_lld_link_then_msvc_then_gcc_then_clang() {
        let r1 = resolve_driver_with(
            LinkerKind::Auto,
            HostPlatform::Windows,
            |t| t == "lld-link" || t == "gcc",
            || Some(PathBuf::from("C:\\VS\\link.exe")),
            || false,
        );
        assert_eq!(r1, Ok(ResolvedDriver::LldLink));

        let r2 = resolve_driver_with(
            LinkerKind::Auto,
            HostPlatform::Windows,
            |t| t == "gcc",
            || Some(PathBuf::from("C:\\VS\\link.exe")),
            || false,
        );
        assert_eq!(
            r2,
            Ok(ResolvedDriver::MsvcLink("C:\\VS\\link.exe".to_string()))
        );

        let r3 = resolve_driver_with(
            LinkerKind::Auto,
            HostPlatform::Windows,
            |t| t == "gcc" || t == "clang",
            || None,
            || false,
        );
        assert_eq!(r3, Ok(ResolvedDriver::Gcc));

        let r4 = resolve_driver_with(
            LinkerKind::Auto,
            HostPlatform::Windows,
            |t| t == "clang",
            || None,
            || false,
        );
        assert_eq!(r4, Ok(ResolvedDriver::Clang));

        let r_err = resolve_driver_with(
            LinkerKind::Auto,
            HostPlatform::Windows,
            |_| false,
            || None,
            || false,
        );
        assert!(r_err.is_err());
    }

    #[test]
    fn resolve_explicit_cc_on_windows_distinguishes_msvc_from_mingw() {
        let msvc_cc = resolve_driver_with(
            LinkerKind::Cc,
            HostPlatform::Windows,
            |_| false,
            || None,
            || true,
        );
        assert_eq!(msvc_cc, Ok(ResolvedDriver::CcWindowsMsvc));

        let mingw_cc = resolve_driver_with(
            LinkerKind::Cc,
            HostPlatform::Windows,
            |_| false,
            || None,
            || false,
        );
        assert_eq!(mingw_cc, Ok(ResolvedDriver::Cc));

        let inv = build_invocation(
            &ResolvedDriver::CcWindowsMsvc,
            HostPlatform::Windows,
            "x86_64",
            LinkSpec {
                exe_path: Path::new("out/app.exe"),
                obj_path: Path::new("out/app.obj"),
                debug: true,
            },
        )
        .unwrap();
        assert_eq!(inv.program, "cc");
        assert!(inv.args.contains(&"-lucrt".to_string()));
        assert!(inv.args.contains(&"-lws2_32".to_string()));
        assert!(inv.args.contains(&"-g".to_string()));
    }

    #[test]
    fn resolve_auto_unix_prefers_cc_over_clang_and_gcc() {
        for plat in [HostPlatform::Linux, HostPlatform::MacOs] {
            let r1 = resolve_driver_with(
                LinkerKind::Auto,
                plat,
                |t| t == "cc" || t == "clang" || t == "gcc",
                || None,
                || false,
            );
            assert_eq!(r1, Ok(ResolvedDriver::Cc));

            let r2 = resolve_driver_with(
                LinkerKind::Auto,
                plat,
                |t| t == "clang" || t == "gcc",
                || None,
                || false,
            );
            assert_eq!(r2, Ok(ResolvedDriver::Clang));

            let r3 = resolve_driver_with(
                LinkerKind::Auto,
                plat,
                |t| t == "gcc",
                || None,
                || false,
            );
            assert_eq!(r3, Ok(ResolvedDriver::Gcc));

            let r_err = resolve_driver_with(
                LinkerKind::Auto,
                plat,
                |_| false,
                || None,
                || false,
            );
            assert!(r_err.is_err());
        }
    }

    #[test]
    fn build_invocation_covers_all_drivers_and_debug_flags() {
        let exe = Path::new("out/app");
        let obj = Path::new("out/app.o");

        let inv_lld = build_invocation(
            &ResolvedDriver::LldLink,
            HostPlatform::Windows,
            "x86_64",
            LinkSpec { exe_path: exe, obj_path: obj, debug: true },
        )
        .unwrap();
        assert_eq!(inv_lld.program, "lld-link");
        assert!(inv_lld.args.contains(&"/DEBUG".to_string()));
        assert!(inv_lld.args.contains(&"/DEFAULTLIB:ws2_32.lib".to_string()));
        assert_eq!(inv_lld.args.last().unwrap(), "out/app.o");

        let inv_msvc = build_invocation(
            &ResolvedDriver::MsvcLink("C:\\VS\\link.exe".to_string()),
            HostPlatform::Windows,
            "x86_64",
            LinkSpec { exe_path: exe, obj_path: obj, debug: false },
        )
        .unwrap();
        assert_eq!(inv_msvc.program, "C:\\VS\\link.exe");
        assert_eq!(inv_msvc.args[0], "/NOLOGO");
        assert!(!inv_msvc.args.contains(&"/DEBUG".to_string()));

        let inv_linux_cc = build_invocation(
            &ResolvedDriver::Cc,
            HostPlatform::Linux,
            "x86_64",
            LinkSpec { exe_path: exe, obj_path: obj, debug: true },
        )
        .unwrap();
        assert_eq!(
            inv_linux_cc.args,
            vec!["-o", "out/app", "-g", "out/app.o", "-lm", "-lpthread"]
        );

        let inv_macos_cc = build_invocation(
            &ResolvedDriver::Cc,
            HostPlatform::MacOs,
            "aarch64",
            LinkSpec { exe_path: exe, obj_path: obj, debug: false },
        )
        .unwrap();
        assert_eq!(inv_macos_cc.args, vec!["-o", "out/app", "out/app.o"]);

        let inv_clang_mac = build_invocation(
            &ResolvedDriver::Clang,
            HostPlatform::MacOs,
            "aarch64",
            LinkSpec { exe_path: exe, obj_path: obj, debug: true },
        )
        .unwrap();
        assert_eq!(
            inv_clang_mac.args,
            vec!["-o", "out/app", "-target", "aarch64-apple-darwin", "-g", "out/app.o"]
        );
    }
}
