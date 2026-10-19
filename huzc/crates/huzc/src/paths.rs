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
