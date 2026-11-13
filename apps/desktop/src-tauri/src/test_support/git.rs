//! 真实临时仓库夹具。系统 git 只用于摆设测试，不是产品读取入口。
use crate::data_area::AppDataArea;
use crate::store::CoreStore;
use crate::workspace::{ProtectedDirs, Workbench};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

pub struct GitFixture {
    pub area: tempfile::TempDir,
    pub root: PathBuf,
}

impl GitFixture {
    pub fn new() -> Self {
        let area = tempfile::tempdir().unwrap();
        let root = area.path().join("repository");
        std::fs::create_dir(&root).unwrap();
        let fixture = Self { area, root };
        fixture.git(&["init", "-b", "main"]);
        fixture.git(&["config", "user.name", "Fixture"]);
        fixture.git(&["config", "user.email", "fixture@example.invalid"]);
        fixture
    }

    pub fn command_at(&self, root: &Path, args: &[&str]) -> Output {
        let mut command = Command::new("/Library/Developer/CommandLineTools/usr/bin/git");
        // 清除所有 Git 路由/配置/身份变量，包括调用方的 GIT_CONFIG_COUNT/KEY_n/VALUE_n。
        for (key, _) in
            std::env::vars_os().filter(|(key, _)| key.to_string_lossy().starts_with("GIT_"))
        {
            command.env_remove(key);
        }
        command
            .current_dir(root)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                self.area.path().join("empty-global-config"),
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("HOME", self.area.path())
            .env("XDG_CONFIG_HOME", self.area.path())
            .output()
            .unwrap()
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.git_at(&self.root, args)
    }

    pub fn git_at(&self, root: &Path, args: &[&str]) -> String {
        let result = self.command_at(root, args);
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim().to_owned()
    }

    pub fn write(&self, path: &str, text: &str) {
        let target = self.root.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, text).unwrap();
    }

    pub fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "-m", "fixture"]);
    }

    pub fn workbench(&self) -> Workbench {
        let home = self.area.path().join("synthetic-home");
        std::fs::create_dir_all(&home).unwrap();
        let area =
            Arc::new(AppDataArea::acquire(&self.area.path().join("application-data")).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        Workbench::new(store, ProtectedDirs::new(&home, area.root()))
    }
}
