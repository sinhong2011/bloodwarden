//! Console front-end. No vault contents, keys or password arguments cross this boundary.
use std::{
    env,
    process::{Command, ExitCode},
};
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".into());
    let mut app = Command::new(env::current_exe().unwrap().with_file_name("Cwarden.exe"));
    match cmd.to_str().unwrap_or_default() {
        "help" | "--help" | "-h" => println!(
            "cw {}\n  open [file.kdbx]       Start Cwarden or open a local file\n  status                 Print JSON app status, without vault names\n  show | hide | palette  Show, send to tray, or open the command palette\n  sync | lock            Request a sync or lock all vaults\n  version                Print version",
            env!("CARGO_PKG_VERSION")
        ),
        "version" | "--version" | "-V" => println!("{}", env!("CARGO_PKG_VERSION")),
        "open" => {
            if let Some(p) = args.next() {
                let Ok(path) = std::fs::canonicalize(p) else {
                    eprintln!("File not found");
                    return ExitCode::FAILURE;
                };
                if !path.is_file()
                    || !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("kdbx"))
                    || args.next().is_some()
                {
                    eprintln!("Expected one .kdbx file");
                    return ExitCode::FAILURE;
                }
                let request = format!("open {}", path.display());
                if request.len() > 4096 {
                    eprintln!("Path too long");
                    return ExitCode::FAILURE;
                }
                let Ok(reply) = Command::new(app.get_program())
                    .args(["--cli", &request])
                    .output()
                else {
                    eprintln!("Cwarden.exe not found");
                    return ExitCode::FAILURE;
                };
                if reply.status.success() {
                    return ExitCode::SUCCESS;
                }
                // Only launch a new instance if the control pipe does not exist.
                if reply.status.code() != Some(3) {
                    eprintln!("{}", String::from_utf8_lossy(&reply.stderr).trim());
                    return ExitCode::FAILURE;
                }
                app.arg(path);
            }
            if app
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_err()
            {
                eprintln!("Could not launch Cwarden");
                return ExitCode::FAILURE;
            }
        }
        "show" | "hide" | "palette" | "sync" | "lock" | "status" if args.next().is_none() => {
            let Ok(r) = app.args(["--cli".as_ref(), cmd.as_os_str()]).output() else {
                eprintln!("Cwarden.exe not found");
                return ExitCode::FAILURE;
            };
            if !r.status.success() {
                eprintln!("{}", String::from_utf8_lossy(&r.stderr).trim());
                return ExitCode::FAILURE;
            }
            print!("{}", String::from_utf8_lossy(&r.stdout));
        }
        _ => {
            eprintln!("Unknown command or extra arguments. Use cw help.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
