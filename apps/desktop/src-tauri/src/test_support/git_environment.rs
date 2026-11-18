//! 87：真实 Git 仓库的环境探针；账户目录和凭证均为合成内容。

use std::path::Path;

pub const AUTHOR: &str = "Synthetic \"Git\" Author";
pub const EMAIL: &str = "synthetic-author@example.invalid";

pub fn account() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".config/git")).unwrap();
    std::fs::write(
        home.path().join(".config/git/config"),
        "[user]\nname = XDG fallback\nemail = xdg@example.invalid\n",
    )
    .unwrap();
    std::fs::write(
        home.path().join("identity.conf"),
        "[user]\nname = Synthetic \\\"Git\\\" Author\nemail = synthetic-author@example.invalid\n",
    )
    .unwrap();
    std::fs::write(
        home.path().join(".gitconfig"),
        "[include]\npath = identity.conf\n[credential]\nhelper = !echo SYNTHETIC_CREDENTIAL\n\
         [core]\nhooksPath = /synthetic/user/hooks\nfsmonitor = /synthetic/user/monitor\n\
         [alias]\nfrom-user = status\n[http]\nproxy = http://synthetic.invalid\n",
    )
    .unwrap();
    std::fs::write(home.path().join(".git-credentials"), "SYNTHETIC_CREDENTIAL").unwrap();
    home
}

/// 清空父进程的 Git 路由变量由监督器 env_clear 保证；探针里的 git 均在真实 Seatbelt 边界内执行。
pub fn probe(home: &Path, commit: bool) -> String {
    let commit = if commit {
        "printf content > tracked.txt\n\
         \"$git\" add -- tracked.txt\n\
         \"$git\" commit -qm 'Synthetic commit'\n\
         \"$git\" log -1 --format='%an <%ae>' > observed-author.txt\n"
    } else {
        ""
    };
    format!(
        r#"set -e
git=/Library/Developer/CommandLineTools/usr/bin/git
printf 'NOSYSTEM=%s\nGLOBAL=%s\n' "${{GIT_CONFIG_NOSYSTEM:-MISSING}}" "${{GIT_CONFIG_GLOBAL:-MISSING}}"
"$git" config --global --list > observed-global.txt
printf '[test]\nsystem = must-not-load\n' > synthetic-system-config
if GIT_CONFIG_SYSTEM="$PWD/synthetic-system-config" "$git" config --get test.system; then exit 92; fi
"$git" init -q --initial-branch=main
"$git" config local.marker repository-config-survives
"$git" config --get local.marker
for path in '{home}/.gitconfig' '{home}/.git-credentials'; do
  if cat "$path"; then exit 91; else printf 'PRIVATE_REFUSED\n'; fi
done
{commit}printf 'DURIO_PROBE_DONE\n'
"#,
        home = home.display(),
    )
}

pub fn assert_visible(workspace: &Path, name: Option<&str>, email: Option<&str>) {
    let observed = std::fs::read_to_string(workspace.join("observed-global.txt")).unwrap();
    let mut actual: Vec<_> = observed.lines().map(str::to_owned).collect();
    let mut expected = vec![
        "credential.helper=".to_owned(),
        "user.useconfigonly=true".to_owned(),
        format!("safe.directory={}", workspace.display()),
    ];
    if let Some(name) = name {
        expected.push(format!("user.name={name}"));
    }
    if let Some(email) = email {
        expected.push(format!("user.email={email}"));
    }
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "only the generated minimum is visible");
}
