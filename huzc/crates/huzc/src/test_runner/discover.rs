//! 测试用例发现:用例种类判定、测试名提取、期望输出定位、目录扫描。

use super::{TestCase, TestCaseKind};
use std::fs;
use std::path::{Path, PathBuf};

fn determine_test_kind(filename: &str) -> TestCaseKind {
    if filename.ends_with(".compile_fail.hz") {
        TestCaseKind::CompileFail
    } else if filename.ends_with(".runtime_fail.hz") {
        TestCaseKind::RuntimeFail
    } else {
        TestCaseKind::Regular
    }
}

fn extract_test_name(filename: &str) -> String {
    if let Some(s) = filename.strip_suffix(".compile_fail.hz") {
        return s.to_string();
    }
    if let Some(s) = filename.strip_suffix(".runtime_fail.hz") {
        return s.to_string();
    }
    if let Some(s) = filename.strip_suffix(".hz") {
        return s.to_string();
    }
    filename.to_string()
}

/// 期望文件的候选路径(按优先级):
/// 用例同级 `<subdir>/`、用例上级 `<subdir>/`、`test/<subdir>/`、
/// `huzc/test/<subdir>/`,最后是用例旁挂的同名文件。
fn expected_candidates(case_path: &Path, name: &str, subdir: &str, ext: &str) -> Vec<PathBuf> {
    let file = format!("{}.{}", name, ext);
    let mut candidates = Vec::new();

    if let Some(parent) = case_path.parent() {
        candidates.push(parent.join(subdir).join(&file));
        if let Some(grandparent) = parent.parent() {
            candidates.push(grandparent.join(subdir).join(&file));
        }
    }
    candidates.push(PathBuf::from("test").join(subdir).join(&file));
    candidates.push(PathBuf::from("huzc/test").join(subdir).join(&file));
    candidates.push(case_path.with_extension(ext));

    candidates
}

fn find_expected_stdout(case_path: &Path, name: &str) -> Option<PathBuf> {
    expected_candidates(case_path, name, "expected", "stdout")
        .into_iter()
        .find(|c| c.is_file())
}

/// 负例首选的 `.expect` 位置,仅在缺文件时报错提示路径时使用。
pub(super) fn expected_diag_path(case_path: &Path, name: &str) -> PathBuf {
    expected_candidates(case_path, name, "expect", "expect")
        .into_iter()
        .next()
        .unwrap_or_default()
}

fn find_expected_diag(case_path: &Path, name: &str) -> Option<PathBuf> {
    expected_candidates(case_path, name, "expect", "expect")
        .into_iter()
        .find(|c| c.is_file())
}

fn build_case(path: PathBuf) -> TestCase {
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = extract_test_name(&filename);
    let kind = determine_test_kind(&filename);
    let expected_stdout = find_expected_stdout(&path, &name);
    let expected_diag = if kind == TestCaseKind::Regular {
        None
    } else {
        find_expected_diag(&path, &name)
    };
    TestCase {
        path,
        name,
        kind,
        expected_stdout,
        expected_diag,
    }
}

fn collect_cases_from_dir(dir: &Path, out: &mut Vec<TestCase>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().is_some_and(|ext| ext == "hz") {
            out.push(build_case(p));
        }
    }
}

pub(super) fn discover_tests(target_str: &str, filter: Option<&str>) -> Vec<TestCase> {
    let mut cases = Vec::new();
    let target = Path::new(target_str);

    if target_str.ends_with(".hz") {
        if !target.is_file() {
            eprintln!("错误: 测试文件未找到: {}", target_str);
            return cases;
        }
        cases.push(build_case(target.to_path_buf()));
    } else {
        let base_dir = if target_str == "." {
            if Path::new("test/cases").is_dir() {
                PathBuf::from("test/cases")
            } else if Path::new("huzc/test/cases").is_dir() {
                PathBuf::from("huzc/test/cases")
            } else {
                PathBuf::from(".")
            }
        } else {
            target.to_path_buf()
        };

        collect_cases_from_dir(&base_dir, &mut cases);

        // Check if there is an adjacent neg directory
        let mut neg_dir = None;
        if let Some(parent) = base_dir.parent() {
            let adj = parent.join("neg");
            if adj.is_dir() {
                neg_dir = Some(adj);
            }
        }
        if neg_dir.is_none() && target_str == "." {
            if Path::new("test/neg").is_dir() {
                neg_dir = Some(PathBuf::from("test/neg"));
            } else if Path::new("huzc/test/neg").is_dir() {
                neg_dir = Some(PathBuf::from("huzc/test/neg"));
            }
        }
        if let Some(neg) = neg_dir {
            if neg != base_dir {
                collect_cases_from_dir(&neg, &mut cases);
            }
        }
    }

    if let Some(f) = filter {
        cases.retain(|c| c.name.contains(f));
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    cases
}
