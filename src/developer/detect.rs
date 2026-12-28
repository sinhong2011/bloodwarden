//! Discovery is advisory. Never execute a candidate or a shell shim while scanning.
use super::*;
use std::path::Path;
const RECIPES: &[(&str, &str, &str)] = &[
    ("claude", "Claude Code", "ANTHROPIC_API_KEY"),
    ("codex", "Codex CLI", "OPENAI_API_KEY"),
    ("gemini", "Gemini CLI", "GEMINI_API_KEY"),
    ("cursor-agent", "Cursor CLI", "CURSOR_API_KEY"),
    ("aider", "Aider", "API_KEY"),
    ("opencode", "OpenCode", "API_KEY"),
    ("npm", "npm", "API_KEY"),
    ("pnpm", "pnpm", "API_KEY"),
    ("bun", "Bun", "API_KEY"),
    ("node", "Node.js", "API_KEY"),
    ("python", "Python", "API_KEY"),
    ("uv", "uv", "API_KEY"),
];
pub(super) struct Tool {
    pub title: &'static str,
    pub profile: Profile,
}
pub(super) fn discover() -> Vec<Tool> {
    let mut roots = vec![];
    if let Some(home) = std::env::var_os("USERPROFILE") {
        for folder in [".local/bin", ".bun/bin", "scoop/shims", ".cargo/bin"] {
            roots.push(Path::new(&home).join(folder));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        roots.extend(std::env::split_paths(&path));
    }
    if let Some(roam) = std::env::var_os("APPDATA") {
        roots.push(Path::new(&roam).join("npm"));
    }
    if let Some(programs) = std::env::var_os("ProgramFiles") {
        roots.push(Path::new(&programs).join("nodejs"));
    }
    scan(roots)
}
fn scan(mut roots: Vec<PathBuf>) -> Vec<Tool> {
    let mut seen = std::collections::HashSet::new();
    roots.retain(|p| {
        profile::local_path(&p.to_string_lossy())
            && seen.insert(p.to_string_lossy().to_ascii_lowercase())
            && p.is_dir()
    });
    let find = |file: &str| {
        roots
            .iter()
            .map(|p| p.join(file))
            .find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
    };
    let mut tools = vec![];
    for &(name, title, var) in RECIPES {
        let mut arguments = vec![];
        let path = find(&format!("{name}.exe")).or_else(|| {
            if name == "python" {
                return find("python3.exe");
            }
            let script = match name {
                "npm" => "node_modules/npm/bin/npm-cli.js",
                "pnpm" => "node_modules/pnpm/bin/pnpm.cjs",
                "codex" => "node_modules/@openai/codex/bin/codex.js",
                "gemini" => "node_modules/@google/gemini-cli/dist/index.js",
                "claude" => "node_modules/@anthropic-ai/claude-code/cli.js",
                _ => return None,
            };
            let script = find(script)?;
            arguments.push(script.to_str()?.to_owned());
            find("node.exe")
        });
        let Some(exe) = path.and_then(|p| p.into_os_string().into_string().ok()) else {
            continue;
        };
        if matches!(name, "npm" | "pnpm" | "bun") {
            arguments.extend(["run".into(), "dev".into()]);
        }
        if name == "uv" {
            arguments.push("run".into());
        }
        tools.push(Tool {
            title,
            profile: Profile {
                name: name.into(),
                exe,
                arguments,
                console: true,
                bindings: vec![Binding {
                    variable: var.into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        });
    }
    tools
}
#[test]
fn discovery_only_suggests() {
    let d = tempfile::tempdir().unwrap();
    for file in [
        "codex.exe",
        "node.exe",
        "python.cmd",
        "node_modules/npm/bin/npm-cli.js",
    ] {
        let p = d.path().join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"fixture").unwrap();
    }
    let tools = scan(vec![d.path().to_owned()]);
    assert_eq!(tools.len(), 3);
    assert!(tools.iter().all(|t| !t.profile.enabled));
    assert_eq!(tools[0].profile.bindings[0].variable, "OPENAI_API_KEY");
    assert_eq!(&tools[1].profile.arguments[1..], ["run", "dev"]);
}
