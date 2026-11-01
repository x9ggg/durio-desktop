//! `gen-ts <file>` 写入生成的 TS；`gen-ts --check <file>` 在文件与 Rust 定义不一致时失败。

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (check, path) = match args.as_slice() {
        [flag, path] if flag == "--check" => (true, path),
        [path] => (false, path),
        _ => {
            eprintln!("usage: gen-ts [--check] <file>");
            return ExitCode::from(2);
        }
    };
    let expected = durio_protocol::typescript();
    if check {
        if std::fs::read_to_string(path).ok().as_deref() == Some(expected.as_str()) {
            return ExitCode::SUCCESS;
        }
        eprintln!("{path} 与 crates/protocol 不一致，请运行 `pnpm protocol:gen`");
        return ExitCode::FAILURE;
    }
    if let Err(e) = std::fs::write(path, expected) {
        eprintln!("写入 {path} 失败：{e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
