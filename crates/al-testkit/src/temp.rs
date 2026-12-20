//! テスト用ディレクトリの所有と、panic を含むスコープ終了時の回収。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const TEST_TMP_ENV: &str = "AL_TEST_TMP";

fn system_temp_dir() -> PathBuf {
    // Issue #559: fallback の std::env::temp_dir() はこの中央 helper に
    // だけ残し、各テストは直接呼ばない。
    std::env::temp_dir()
}

pub fn test_tmp_root() -> PathBuf {
    let root = std::env::var_os(TEST_TMP_ENV)
        .filter(|value| !value.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(system_temp_dir);
    let root = std::path::absolute(root).expect("absolutize test fixture root");
    std::fs::create_dir_all(&root).expect("create test fixture root");
    root
}

/// 作成直後からパスを所有する。fixture 構築途中の失敗も回収対象。
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = test_tmp_root().join(format!(
            "{tag}-{}-{epoch}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // 既存パスを引き継いで削除しないよう、create_dir_all は使わない。
        std::fs::create_dir(&path).expect("create fixture directory");
        Self(path)
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // unwind 中の二重 panic は避けるが、回収失敗は診断に残す。
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("fixture cleanup failed ({}): {error}", self.0.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_lock() -> MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner())
    }

    struct RestoreEnv(Option<OsString>);

    impl RestoreEnv {
        fn capture() -> Self {
            Self(std::env::var_os(TEST_TMP_ENV))
        }
    }

    impl Drop for RestoreEnv {
        fn drop(&mut self) {
            unsafe {
                if let Some(value) = &self.0 {
                    std::env::set_var(TEST_TMP_ENV, value);
                } else {
                    std::env::remove_var(TEST_TMP_ENV);
                }
            }
        }
    }

    #[test]
    fn test_tmp_root_prefers_al_test_tmp() {
        let _lock = env_lock();
        let _restore = RestoreEnv::capture();
        let parent = TempDir::new("al-testkit-env-parent");
        let root = parent.join("custom-root");
        unsafe {
            std::env::set_var(TEST_TMP_ENV, &root);
        }

        assert_eq!(test_tmp_root(), root);
        let dir = TempDir::new("al-testkit-env");
        assert!(dir.starts_with(&root));
    }

    #[test]
    fn test_tmp_root_absolutizes_relative_al_test_tmp() {
        let _lock = env_lock();
        let _restore = RestoreEnv::capture();
        let epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let relative = PathBuf::from("target").join(format!("al-testkit-relative-{epoch}"));
        unsafe {
            std::env::set_var(TEST_TMP_ENV, &relative);
        }

        let root = test_tmp_root();
        assert!(root.is_absolute());
        assert_eq!(root, std::path::absolute(&relative).unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_tmp_root_without_env_uses_system_temp_dir() {
        let _lock = env_lock();
        let _restore = RestoreEnv::capture();
        unsafe {
            std::env::remove_var(TEST_TMP_ENV);
        }

        assert_eq!(test_tmp_root(), system_temp_dir());
        let dir = TempDir::new("al-testkit-default");
        assert!(dir.starts_with(system_temp_dir()));
    }

    #[test]
    fn directories_are_removed_on_success_and_assertion_failure() {
        let _lock = env_lock();
        let path;
        {
            let dir = TempDir::new("al-testkit-success");
            path = dir.to_path_buf();
            std::fs::write(dir.join("fixture"), b"fixture").unwrap();
        }
        assert!(!path.exists());

        let mut failed_path = None;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let dir = TempDir::new("al-testkit-failure");
            failed_path = Some(dir.to_path_buf());
            std::fs::create_dir(dir.join("nested")).unwrap();
            std::fs::write(dir.join("nested/fixture"), b"fixture").unwrap();
            assert_eq!(1, 2, "simulate failed golden assertion");
        }));
        assert!(result.is_err());
        assert!(!failed_path.unwrap().exists());
    }
}
