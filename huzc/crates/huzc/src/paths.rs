use std::path::{Path, PathBuf};

/// 单次编译的中间产物与最终输出文件路径。
pub struct OutputPaths {
    pub exe_path: PathBuf,
    pub ll_path: PathBuf,
    pub obj_path: PathBuf,
}

impl OutputPaths {
    pub fn new(output: &str) -> Result<Self, String> {
        Ok(Self {
            exe_path: build_output_path(output),
            ll_path: build_intermediate_path(output, "ll")?,
            obj_path: build_intermediate_path(output, get_obj_ext())?,
        })
    }

    /// 确保可执行文件、IR 与目标文件所在的父目录均已存在。
    pub fn ensure_parent_dirs(&self) -> Result<(), String> {
        ensure_parent_dir(&self.exe_path)?;
        ensure_parent_dir(&self.ll_path)?;
        ensure_parent_dir(&self.obj_path)?;
        Ok(())
    }
}

/// 确保路径的父目录存在（无父目录或空父路径表示当前目录，无需创建）。
fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建输出目录 {} 失败: {}", parent.display(), e))?;
    }
    Ok(())
}

/// 将路径转换为 UTF-8 字符串切片；非 UTF-8 路径返回携带原路径 lossy 显示的错误。
pub fn path_to_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("路径不是合法的 UTF-8: {}", path.to_string_lossy()))
}

/// 获取平台特定的可执行文件扩展名
fn get_exe_ext() -> &'static str {
    if cfg!(target_os = "windows") {
        "exe"
    } else {
        ""
    }
}

/// 获取平台特定的目标文件扩展名
fn get_obj_ext() -> &'static str {
    if cfg!(target_os = "windows") {
        "obj"
    } else {
        "o"
    }
}

/// 构建带平台特定扩展名的输出路径
fn build_output_path(output: &str) -> PathBuf {
    if output.ends_with(".exe") || output.ends_with(".o") || output.ends_with(".obj") {
        PathBuf::from(output)
    } else {
        let ext = get_exe_ext();
        if ext.is_empty() {
            PathBuf::from(output)
        } else {
            PathBuf::from(format!("{}.{}", output, ext))
        }
    }
}

/// 获取中间产物文件路径（与输出位于同一目录）
fn build_intermediate_path(output: &str, ext: &str) -> Result<PathBuf, String> {
    let output_path = PathBuf::from(output);
    let output_dir = output_path.parent().unwrap_or(Path::new(""));
    let stem_os = output_path.file_stem().ok_or_else(|| {
        format!(
            "无法从输出路径提取文件名主干: {}",
            output_path.to_string_lossy()
        )
    })?;
    let stem = stem_os.to_str().ok_or_else(|| {
        format!(
            "输出路径不是合法的 UTF-8: {}",
            output_path.to_string_lossy()
        )
    })?;

    if output_dir.as_os_str().is_empty() {
        Ok(PathBuf::from(format!("{}.{}", stem, ext)))
    } else {
        Ok(output_dir.join(format!("{}.{}", stem, ext)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn ensure_parent_dirs_creates_nested_directory() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("huzc_paths_{}_{nanos}", std::process::id()));
        let nested = root.join("a/b/out");
        let paths = OutputPaths::new(nested.to_str().expect("temp path is UTF-8"))
            .expect("OutputPaths::new succeeds");

        assert!(!root.exists());
        paths.ensure_parent_dirs().expect("ensure_parent_dirs succeeds");
        assert!(root.join("a/b").is_dir());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ensure_parent_dirs_skips_empty_parent() {
        let paths = OutputPaths::new("app").expect("OutputPaths::new succeeds");
        paths.ensure_parent_dirs().expect("bare filename succeeds");
    }
}
