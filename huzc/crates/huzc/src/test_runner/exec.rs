//! 测试执行:单用例编译/运行、输出比对、超时控制、输出目录解析。

use super::TestCase;
use super::TestCaseKind;
use super::discover::expected_diag_path;
use crate::cli::TestArgs;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// 编译上限:整包编译比单例运行慢,给足余量。
const COMPILE_TIMEOUT: Duration = Duration::from_secs(60);
/// 运行上限:与旧脚本的 `timeout 10` 保持一致。
const RUN_TIMEOUT: Duration = Duration::from_secs(10);
/// 等待子进程退出的轮询间隔。
const POLL_INTERVAL: Duration = Duration::from_millis(20);

fn format_diff(expected: &str, actual: &str) -> String {
    let exp_lines: Vec<&str> = expected.lines().collect();
    let act_lines: Vec<&str> = actual.lines().collect();
    let max = exp_lines.len().max(act_lines.len());
    let mut diff = String::new();
    let mut diff_count = 0;
    for i in 0..max {
        let e = exp_lines.get(i).copied().unwrap_or("<EOF>");
        let a = act_lines.get(i).copied().unwrap_or("<EOF>");
        if e != a {
            if diff_count < 5 {
                diff.push_str(&format!(
                    "  line {}:\n    expected: {:?}\n    actual:   {:?}\n",
                    i + 1,
                    e,
                    a
                ));
            }
            diff_count += 1;
        }
    }
    if diff_count > 5 {
        diff.push_str(&format!(
            "  ... and {} more differing lines\n",
            diff_count - 5
        ));
    }
    diff
}

// ---------------------------------------------------------------------------
// 子进程执行:并发读管道 + 超时
// ---------------------------------------------------------------------------

/// 子进程输出的原始快照。
struct RunOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl RunOutput {
    /// 按旧 runner 的顺序拼接 stdout 与 stderr(已有用例对拍依赖此顺序)。
    fn combined(&self) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&self.stdout),
            String::from_utf8_lossy(&self.stderr)
        )
    }
}

/// 测试基建层面的失败,与「被测程序自己失败」区分开。
enum RunError {
    /// 子进程无法启动
    Spawn(String),
    /// 等待子进程异常
    Wait(String),
    /// 超过上限,子进程已被杀死并回收
    Timeout(Duration),
}

impl RunError {
    fn describe(&self) -> String {
        match self {
            RunError::Spawn(e) => format!("启动子进程失败: {}", e),
            RunError::Wait(e) => format!("等待子进程异常: {}", e),
            RunError::Timeout(d) => format!("子进程超时（超过 {} 秒）", d.as_secs()),
        }
    }
}

/// 在独立线程里把管道读干净。
///
/// 必须先并发读再等待退出:否则子进程写满管道缓冲(Windows 约 64KiB)
/// 后会阻塞在写调用上永不退出,表现成一次假超时。
fn read_pipe(pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut pipe = pipe;
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

fn join_pipe(handle: JoinHandle<Vec<u8>>) -> Vec<u8> {
    handle.join().unwrap_or_default()
}

/// 轮询等待退出;超时则 kill + 回收,并返回独立的超时类别。
fn wait_with_deadline(child: &mut Child, timeout: Duration) -> Result<ExitStatus, RunError> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunError::Timeout(timeout));
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(e) => return Err(RunError::Wait(e.to_string())),
        }
    }
}

/// 运行任意子进程:编译与运行共用,只有超时上限不同。
fn run_with_timeout(
    cmd: &mut Command,
    stdin_content: Option<&str>,
    timeout: Duration,
) -> Result<RunOutput, RunError> {
    cmd.stdin(if stdin_content.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| RunError::Spawn(e.to_string()))?;

    if let Some(input) = stdin_content {
        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
    }

    let stdout_reader = child.stdout.take().map(read_pipe);
    let stderr_reader = child.stderr.take().map(read_pipe);

    let status = wait_with_deadline(&mut child, timeout)?;

    Ok(RunOutput {
        status,
        stdout: stdout_reader.map(join_pipe).unwrap_or_default(),
        stderr: stderr_reader.map(join_pipe).unwrap_or_default(),
    })
}

// ---------------------------------------------------------------------------
// 编译
// ---------------------------------------------------------------------------

/// 编译失败的两种性质:编译器给出的诊断,或测试基建自身的问题。
enum CompileFailure {
    /// 编译器走完流程并输出诊断(非 0 退出码 + 非空 stderr)
    Diagnostic { stderr: String },
    /// 启动失败/超时/无诊断输出:一律按基建失败处理,不进入断言
    Harness(String),
}

impl CompileFailure {
    fn describe(&self) -> String {
        match self {
            CompileFailure::Diagnostic { stderr } => first_error_line(stderr),
            CompileFailure::Harness(e) => e.clone(),
        }
    }
}

fn first_error_line(stderr: &str) -> String {
    stderr
        .lines()
        .find(|l| l.contains("error") || l.contains("Error"))
        .or_else(|| stderr.lines().next())
        .unwrap_or("compile error")
        .to_string()
}

fn compile_case(case: &TestCase, out_exe: &Path, args: &TestArgs) -> Result<(), CompileFailure> {
    let huzc_exe = std::env::current_exe()
        .map_err(|e| CompileFailure::Harness(format!("无法获取当前编译器可执行文件路径: {}", e)))?;

    let mut cmd = Command::new(&huzc_exe);
    cmd.arg("-i").arg(&case.path);
    cmd.arg("-o").arg(out_exe);
    cmd.arg("--linker").arg(args.linker.to_string());
    if args.release {
        cmd.arg("--release");
    }
    cmd.env("HUZI_TEST_ENV", "huzi_env_ok");

    let run = run_with_timeout(&mut cmd, None, COMPILE_TIMEOUT)
        .map_err(|e| CompileFailure::Harness(e.describe()))?;

    if run.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&run.stderr).to_string();
    if stderr.trim().is_empty() {
        let code = run.status.code().unwrap_or(-1);
        return Err(CompileFailure::Harness(format!(
            "编译器以非零状态退出（{}）但没有诊断输出",
            code
        )));
    }
    Err(CompileFailure::Diagnostic { stderr })
}

// ---------------------------------------------------------------------------
// 负例断言文件
// ---------------------------------------------------------------------------

/// 解析 `.expect`:每行 `键: 子串`,`#` 注释与空行跳过,行尾空白剔除。
fn parse_assertions(path: &Path, key: &str) -> Result<Vec<String>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("读取期望断言失败: {}", e))?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.replace('\r', "");
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once(':') {
            Some((k, v)) if k.trim() == key && !v.trim().is_empty() => {
                out.push(v.trim().to_string());
            }
            Some((k, _)) => {
                return Err(format!(
                    "断言键 `{}` 与用例类型不符（此处应为 `{}`）: {}",
                    k.trim(),
                    key,
                    line
                ));
            }
            None => return Err(format!("断言缺少 `键: 子串` 结构: {}", line)),
        }
    }
    Ok(out)
}

/// 匹配前的归一:删掉 `\r`,再逐行剔除行尾空白。
fn normalize_for_match(text: &str) -> String {
    text.replace('\r', "")
        .lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 校验负例的期望子串;`.expect` 缺失一律按失败处理(强制覆盖)。
fn check_negative_assertions(
    case: &TestCase,
    actual: &str,
    key: &str,
    label: &str,
) -> Result<(), String> {
    let Some(path) = case.expected_diag.as_ref() else {
        let hint = expected_diag_path(&case.path, &case.name);
        return Err(format!(
            "FAIL(neg-missing-expect): {}\n  负例缺少期望断言文件（缺失即失败）: {}",
            case.name,
            hint.display()
        ));
    };

    let wanted = parse_assertions(path, key)
        .map_err(|e| format!("FAIL(neg-expect-format): {} ({})", case.name, e))?;
    let normalized = normalize_for_match(actual);
    for substring in &wanted {
        if !normalized.contains(substring) {
            return Err(format!(
                "FAIL(neg-{}): {}\n  expected substring: {:?}\n  actual output:\n{}",
                label, case.name, substring, normalized
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 单例执行
// ---------------------------------------------------------------------------

fn resolve_exe_path(out_exe: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        let mut s = out_exe.to_path_buf().into_os_string();
        s.push(".exe");
        PathBuf::from(s)
    } else {
        out_exe.to_path_buf()
    }
}

/// 若可执行文件位于 `<root>/test/out/` 下且 `<root>` 非空,返回 `<root>` 作为子进程工作目录,
/// 使测试内硬编码的 `"test/out/..."` 相对路径与输出目录一致(无论从仓库根还是子工程目录启动)。
fn suite_root_for_exe(exe: &Path) -> Option<&Path> {
    let out_dir = exe.parent()?;
    if out_dir.file_name()?.to_str()? != "out" {
        return None;
    }
    let test_dir = out_dir.parent()?;
    if test_dir.file_name()?.to_str()? != "test" {
        return None;
    }
    let root = test_dir.parent()?;
    if root.as_os_str().is_empty() || !root.is_dir() {
        return None;
    }
    Some(root)
}

fn run_program(exe: &Path, stdin_content: Option<&str>) -> Result<RunOutput, RunError> {
    let suite_root = suite_root_for_exe(exe);
    let resolved_exe = if suite_root.is_some() && exe.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(exe))
            .unwrap_or_else(|_| exe.to_path_buf())
    } else {
        exe.to_path_buf()
    };
    let mut cmd = Command::new(&resolved_exe);
    if let Some(root) = suite_root {
        cmd.current_dir(root);
    }
    cmd.env("HUZI_TEST_ENV", "huzi_env_ok");
    run_with_timeout(&mut cmd, stdin_content, RUN_TIMEOUT)
}

pub(super) fn run_single_test(
    case: &TestCase,
    out_dir: &Path,
    args: &TestArgs,
) -> Result<(), String> {
    if case.name == "10_guess_number_game" {
        println!("SKIP(interactive): {}", case.name);
        return Ok(());
    }

    let out_exe_base = out_dir.join(&case.name);
    let compile_res = compile_case(case, &out_exe_base, args);

    match case.kind {
        TestCaseKind::CompileFail => match compile_res {
            Ok(()) => Err(format!("FAIL(neg-compile-should-fail): {}", case.name)),
            Err(CompileFailure::Diagnostic { stderr }) => {
                check_negative_assertions(case, &stderr, "stderr_contains", "compile-output")?;
                println!("PASS(neg-compile): {}", case.name);
                Ok(())
            }
            Err(failure @ CompileFailure::Harness(_)) => Err(format!(
                "FAIL(neg-compile-harness): {} ({})",
                case.name,
                failure.describe()
            )),
        },
        TestCaseKind::RuntimeFail => {
            if let Err(e) = compile_res {
                return Err(format!(
                    "FAIL(neg-runtime-compile): {} ({})",
                    case.name,
                    e.describe()
                ));
            }
            let real_exe = resolve_exe_path(&out_exe_base);
            let run = run_program(&real_exe, None).map_err(|e| {
                format!("FAIL(neg-runtime-harness): {} ({})", case.name, e.describe())
            })?;
            if run.status.success() {
                return Err(format!("FAIL(neg-runtime-should-fail): {}", case.name));
            }
            let stdout = String::from_utf8_lossy(&run.stdout).to_string();
            check_negative_assertions(case, &stdout, "stdout_contains", "runtime-output")?;
            println!("PASS(neg-runtime): {}", case.name);
            Ok(())
        }
        TestCaseKind::Regular => run_regular_test_case(case, &out_exe_base, compile_res),
    }
}

/// 运行并校验常规正向测试用例。
fn run_regular_test_case(
    case: &TestCase,
    out_exe_base: &Path,
    compile_res: Result<(), CompileFailure>,
) -> Result<(), String> {
    if let Err(e) = compile_res {
        return Err(format!("FAIL(compile): {} ({})", case.name, e.describe()));
    }
    let real_exe = resolve_exe_path(out_exe_base);
    let stdin_data = if case.name == "24_pipe_read" {
        Some("a\nb\n")
    } else {
        None
    };
    let run = run_program(&real_exe, stdin_data)
        .map_err(|e| format!("FAIL(harness): {} ({})", case.name, e.describe()))?;
    let code = run.status.code().unwrap_or(1);
    if code != 0 {
        return Err(format!("FAIL(run/{}): {}", code, case.name));
    }
    if let Some(expected_path) = &case.expected_stdout {
        let exp = fs::read_to_string(expected_path)
            .map_err(|e| format!("读取期望输出失败: {}", e))?;
        compare_stdout(&case.name, &exp, &run.combined())?;
    }
    println!("PASS: {}", case.name);
    Ok(())
}

/// 将 `程序名: <路径>` 行归一为 `程序名: <basename>`(并去 `.exe` 后缀),
/// 使 Windows/Unix 路径差异不影响比对。非程序名行原样返回。
fn normalize_prog_name_line(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("程序名: ") {
        let base = rest.rsplit(['/', '\\']).next().unwrap_or(rest);
        let base = base.strip_suffix(".exe").unwrap_or(base);
        format!("程序名: {}", base)
    } else {
        line.to_string()
    }
}

fn normalize_stdout(text: &str) -> String {
    let norm = text.replace("\r\n", "\n");
    let trailing = norm.ends_with('\n');
    let mut out = norm
        .lines()
        .map(normalize_prog_name_line)
        .collect::<Vec<_>>()
        .join("\n");
    if trailing {
        out.push('\n');
    }
    out
}

fn compare_stdout(case_name: &str, exp: &str, output: &str) -> Result<(), String> {
    let exp_norm = normalize_stdout(exp);
    let act_norm = normalize_stdout(output);
    if exp_norm == act_norm {
        return Ok(());
    }
    let diff = format_diff(&exp_norm, &act_norm);
    Err(format!("FAIL(stdout): {}\n{}", case_name, diff))
}

pub(super) fn resolve_output_dir(case: &TestCase) -> PathBuf {
    if let Some(parent) = case.path.parent() {
        if let Some(grandparent) = parent.parent() {
            let candidate = grandparent.join("out");
            let _ = fs::create_dir_all(&candidate);
            return candidate;
        }
    }
    let fallback = PathBuf::from("test/out");
    let _ = fs::create_dir_all(&fallback);
    fallback
}
