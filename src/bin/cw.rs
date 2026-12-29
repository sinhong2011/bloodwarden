//! Console front-end. Only explicit, approved reads return vault fields.
#[path = "../generate.rs"]
mod generate;
#[path = "cw/install.rs"]
mod install;
use std::{
    env,
    process::{Command, ExitCode},
};
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".into());
    let mut app = Command::new(
        env::current_exe()
            .unwrap()
            .with_file_name("bloodwarden.exe"),
    );
    match cmd.to_str().unwrap_or_default() {
        "help" | "--help" | "-h" => println!(
            "cw {}\n  open [file.kdbx]       Start Bloodwarden or open a local file\n  status                 Print JSON app status, without vault names\n  show | hide | palette  Show, send to tray, or open the command palette\n  sync | lock            Request a sync or lock all vaults\n  run --profile NAME     Request a saved tool launch in Bloodwarden\n  install | uninstall    Add/remove this directory in user PATH\n  list [QUERY]           List unlocked items after Windows Hello\n  get QUERY [--field F]  Print a field (default password) after Windows Hello\n  code QUERY             Print a current verification code after Windows Hello\n  generate [--length N]  Generate a password locally (8-128)\n  generate --passphrase | --pin | --username\n  version                Print version",
            env!("CARGO_PKG_VERSION")
        ),
        "version" | "--version" | "-V" => println!("{}", env!("CARGO_PKG_VERSION")),
        "generate" => {
            let value = match args.next() {
                None => generate::Generator::fresh(),
                Some(flag)
                    if matches!(flag.to_str(), Some("--passphrase" | "--pin" | "--username")) =>
                {
                    if args.next().is_some() {
                        return ExitCode::from(2);
                    }
                    let mode = match flag.to_str() {
                        Some("--passphrase") => generate::Mode::Passphrase,
                        Some("--pin") => generate::Mode::Pin,
                        _ => generate::Mode::Username,
                    };
                    let mut g = generate::Generator {
                        mode,
                        number: mode == generate::Mode::Username,
                        ..Default::default()
                    };
                    g.roll();
                    zeroize::Zeroizing::new(g.value)
                }
                Some(flag) if flag == "--length" => {
                    let Some(n) = args
                        .next()
                        .and_then(|a| a.to_str()?.parse::<usize>().ok())
                        .filter(|n| (8..=128).contains(n))
                    else {
                        eprintln!("Expected length 8 to 128");
                        return ExitCode::from(2);
                    };
                    if args.next().is_some() {
                        return ExitCode::from(2);
                    }
                    let mut g = generate::Generator {
                        size: n,
                        ..Default::default()
                    };
                    g.roll();
                    zeroize::Zeroizing::new(g.value)
                }
                _ => {
                    eprintln!("Use cw generate [--length N]");
                    return ExitCode::from(2);
                }
            };
            println!("{}", value.as_str());
        }
        "install" | "uninstall" if args.next().is_none() => {
            if let Err(e) = install::run(cmd == "install") {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
            println!("User PATH ready. Reopen the terminal.");
        }
        "list" | "get" | "code" => {
            use std::io::{IsTerminal, Write};
            let Some(argv) = std::iter::once(cmd.clone())
                .chain(args)
                .map(|s| s.into_string().ok())
                .collect::<Option<Vec<_>>>()
            else {
                return ExitCode::from(2);
            };
            if (cmd != "list" && argv.len() < 2) || argv.last().is_some_and(|a| a == "--field") {
                eprintln!("Missing query or field. Use cw help.");
                return ExitCode::from(2);
            }
            let Ok(result) = app
                .arg("--read")
                .arg(serde_json::to_string(&argv).unwrap())
                .output()
            else {
                eprintln!("Bloodwarden.exe not found");
                return ExitCode::FAILURE;
            };
            let data = zeroize::Zeroizing::new(result.stdout);
            if !result.status.success() {
                eprintln!("{}", String::from_utf8_lossy(&result.stderr).trim());
                return ExitCode::FAILURE;
            }
            let mut out = std::io::stdout().lock();
            let tty = out.is_terminal();
            if tty
                && !std::str::from_utf8(&data).is_ok_and(|s| {
                    s.chars()
                        .all(|c| !c.is_control() || matches!(c, '\n' | '\t'))
                })
            {
                eprintln!("Value contains terminal control characters");
                return ExitCode::FAILURE;
            }
            if out.write_all(&data).is_err()
                || (tty && !data.ends_with(b"\n") && writeln!(out).is_err())
            {
                return ExitCode::FAILURE;
            }
        }
        "run" => {
            let (Some(flag), Some(name), None) = (args.next(), args.next(), args.next()) else {
                return ExitCode::from(2);
            };
            let Some(name) = name.to_str().filter(|s| {
                flag == "--profile"
                    && (1..=48).contains(&s.len())
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            }) else {
                return ExitCode::from(2);
            };
            let Ok(r) = app.args(["--cli", &format!("run {name}")]).output() else {
                return ExitCode::FAILURE;
            };
            if !r.status.success() {
                eprintln!("{}", String::from_utf8_lossy(&r.stderr).trim());
                return ExitCode::FAILURE;
            }
            print!("{}", String::from_utf8_lossy(&r.stdout));
        }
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
                    eprintln!("Bloodwarden.exe not found");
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
                eprintln!("Could not launch Bloodwarden");
                return ExitCode::FAILURE;
            }
        }
        "show" | "hide" | "palette" | "sync" | "lock" | "status" if args.next().is_none() => {
            let Ok(r) = app.args(["--cli".as_ref(), cmd.as_os_str()]).output() else {
                eprintln!("Bloodwarden.exe not found");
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
