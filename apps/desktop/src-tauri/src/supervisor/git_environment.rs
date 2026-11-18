//! 边界内的最小 Git 配置（票 25、87）。只通过 libgit2 解析账户配置，绝不运行 git。
//! 每次授权一份独立文件；不共享可变配置，随 Run/终端临时目录收回。

use std::path::{Path, PathBuf};

use git2::{Config, ConfigLevel, Error, ErrorCode};

pub(super) fn prepare(home: &Path, directory: &Path, workspace: &str) -> Result<PathBuf, String> {
    generate(home, directory, workspace)
        .map_err(|error| format!("无法准备边界内 Git 配置：{error}"))
}

fn generate(
    home: &Path,
    directory: &Path,
    workspace: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let source = account(home)?;
    let file = tempfile::NamedTempFile::new_in(directory)?;
    write(&source, file.path(), workspace)?;
    Ok(file.into_temp_path().keep()?)
}

/// 账户 Git 配置（XDG 与 ~/.gitconfig）；边界内的配置从这里复制身份，CommitBox 的身份预检也读它（票 105）。
pub(super) fn account(home: &Path) -> Result<Config, Error> {
    let mut config = Config::new()?;
    config.add_file(&home.join(".config/git/config"), ConfigLevel::XDG, false)?;
    config.add_file(&home.join(".gitconfig"), ConfigLevel::Global, false)?;
    Ok(config)
}

fn write(source: &Config, path: &Path, workspace: &str) -> Result<(), Error> {
    let mut target = Config::open(path)?;
    copy_identity(source, &mut target, "user.name")?;
    copy_identity(source, &mut target, "user.email")?;
    // 缺姓名或邮箱时 git 不得按用户名与主机名推断作者（票 87、41）：只认配置里的身份，缺了就拒绝提交。
    target.set_bool("user.useConfigOnly", true)?;
    target.set_str("credential.helper", "")?;
    target.set_str("safe.directory", workspace)
}

fn copy_identity(source: &Config, target: &mut Config, key: &str) -> Result<(), Error> {
    match source.get_string(key) {
        Ok(value) => target.set_str(key, &value),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
