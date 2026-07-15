use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePaths {
    pub working_dir: PathBuf,
    pub config_path: PathBuf,
}

pub fn resolve(
    explicit_config: Option<&Path>,
    launch_dir: &Path,
    executable: &Path,
) -> RuntimePaths {
    let executable_dir = executable.parent().unwrap_or(launch_dir);
    let working_dir = if executable_dir.join("profiles").is_dir() {
        executable_dir.to_path_buf()
    } else {
        launch_dir.to_path_buf()
    };
    let config_path = explicit_config.map_or_else(
        || working_dir.join("config.yaml"),
        |path| {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                launch_dir.join(path)
            }
        },
    );
    RuntimePaths {
        working_dir,
        config_path,
    }
}

pub fn prepare(explicit_config: Option<&Path>) -> Result<RuntimePaths, String> {
    let launch_dir = std::env::current_dir()
        .map_err(|e| format!("failed to determine launch directory: {e}"))?;
    let executable =
        std::env::current_exe().map_err(|e| format!("failed to determine executable path: {e}"))?;
    let paths = resolve(explicit_config, &launch_dir, &executable);

    #[cfg(windows)]
    std::env::set_current_dir(&paths.working_dir).map_err(|e| {
        format!(
            "failed to use portable working directory {}: {e}",
            paths.working_dir.display()
        )
    })?;

    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_layout_uses_executable_directory() {
        let temp = tempfile::tempdir().unwrap();
        let launch = temp.path().join("launch");
        let portable = temp.path().join("Mech Comm Превью");
        std::fs::create_dir_all(&launch).unwrap();
        std::fs::create_dir_all(portable.join("profiles")).unwrap();

        let paths = resolve(None, &launch, &portable.join("mech-comm.exe"));

        assert_eq!(paths.working_dir, portable);
        assert_eq!(paths.config_path, paths.working_dir.join("config.yaml"));
    }

    #[test]
    fn explicit_relative_config_stays_relative_to_launch_directory() {
        let temp = tempfile::tempdir().unwrap();
        let launch = temp.path().join("launch");
        let portable = temp.path().join("portable");
        std::fs::create_dir_all(&launch).unwrap();
        std::fs::create_dir_all(portable.join("profiles")).unwrap();

        let paths = resolve(
            Some(Path::new("custom/config.yaml")),
            &launch,
            &portable.join("mech-comm.exe"),
        );

        assert_eq!(paths.working_dir, portable);
        assert_eq!(paths.config_path, launch.join("custom/config.yaml"));
    }

    #[test]
    fn development_layout_keeps_launch_directory() {
        let temp = tempfile::tempdir().unwrap();
        let launch = temp.path().join("repo");
        let target = temp.path().join("target/release");
        std::fs::create_dir_all(&launch).unwrap();
        std::fs::create_dir_all(&target).unwrap();

        let paths = resolve(None, &launch, &target.join("mech-comm.exe"));

        assert_eq!(paths.working_dir, launch);
    }
}
