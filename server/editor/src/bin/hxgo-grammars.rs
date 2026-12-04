//! Fetch and build the tree-sitter grammars hxgo needs into `<runtime>/grammars/*.dll`.
//!
//! Grammar sources and revisions come from helix-loader's built-in languages.toml (the same
//! pinned helide-rs commit the editor links), so queries and parsers always match.
//!
//! usage: hxgo-grammars <runtime-dir> [grammar ...]
//! With no grammar names, builds the default hxgo set. Sources are cloned (depth 1) into
//! `<runtime>/grammars/sources/<name>` and reused on later runs.
//!
//! Also syncs `<runtime>/queries` (highlights, injections, indents, textobjects) from the same
//! helide-rs commit, so the .scm files always match the helix-core the server links.
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// Must match the helide-rs rev in server/Cargo.toml.
const HELIDE_REMOTE: &str = "https://github.com/ujjwalvivek/helide-rs";
const HELIDE_REV: &str = "607c23ddafe71be27bbeaaa6b1f5b5d471a1d978";

const DEFAULT_GRAMMARS: &[&str] = &[
    "rust", "toml", "javascript", "typescript", "tsx", "json", "python", "go", "html", "css",
    "markdown", "markdown_inline", "bash", "powershell", "yaml", "c", "svelte", "sql",
    // injection helpers (comments, regex literals, jsdoc) so the main languages look right
    "comment", "regex", "jsdoc", "rust-format-args",
];

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
const TARGET: &str = "x86_64-pc-windows-msvc";
#[cfg(all(windows, target_arch = "aarch64", target_env = "msvc"))]
const TARGET: &str = "aarch64-pc-windows-msvc";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const TARGET: &str = "x86_64-unknown-linux-gnu";
#[cfg(target_os = "macos")]
const TARGET: &str = if cfg!(target_arch = "aarch64") { "aarch64-apple-darwin" } else { "x86_64-apple-darwin" };

#[cfg(windows)]
const DYLIB_EXT: &str = "dll";
#[cfg(target_os = "macos")]
const DYLIB_EXT: &str = "dylib";
#[cfg(all(unix, not(target_os = "macos")))]
const DYLIB_EXT: &str = "so";

struct GrammarSpec {
    name: String,
    remote: String,
    rev: String,
    subpath: Option<String>,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let runtime = PathBuf::from(args.next().ok_or_else(|| anyhow!("usage: hxgo-grammars <runtime-dir> [grammar ...]"))?);
    let wanted: Vec<String> = {
        let rest: Vec<String> = args.collect();
        if rest.is_empty() { DEFAULT_GRAMMARS.iter().map(|s| s.to_string()).collect() } else { rest }
    };
    let specs = grammar_specs(&wanted)?;
    sync_queries(&runtime).context("syncing runtime/queries from helide-rs")?;
    let out_dir = runtime.join("grammars");
    std::fs::create_dir_all(out_dir.join("sources"))?;

    // Build in parallel: each grammar is an independent git fetch + C compile.
    let results: Vec<(String, Result<&'static str>)> = std::thread::scope(|s| {
        let handles: Vec<_> = specs
            .iter()
            .map(|spec| {
                let out_dir = &out_dir;
                s.spawn(move || (spec.name.clone(), fetch(spec, out_dir).and_then(|_| build(spec, out_dir))))
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("grammar thread panicked")).collect()
    });

    let mut failed = 0;
    for (name, res) in &results {
        match res {
            Ok(status) => println!("  {name:<16} {status}"),
            Err(e) => {
                failed += 1;
                println!("  {name:<16} FAILED: {e:#}");
            }
        }
    }
    if failed > 0 {
        bail!("{failed} grammar(s) failed");
    }
    println!("{} grammars ready in {}", results.len(), out_dir.display());
    Ok(())
}

fn grammar_specs(wanted: &[String]) -> Result<Vec<GrammarSpec>> {
    let config = helix_loader::config::default_lang_config();
    let grammars = config.get("grammar").and_then(|g| g.as_array()).ok_or_else(|| anyhow!("languages.toml has no [[grammar]]"))?;
    let mut specs = Vec::new();
    for name in wanted {
        let entry = grammars
            .iter()
            .find(|g| g.get("name").and_then(|n| n.as_str()) == Some(name))
            .ok_or_else(|| anyhow!("grammar {name} is not in languages.toml"))?;
        let source = entry.get("source").ok_or_else(|| anyhow!("grammar {name} has no source"))?;
        let get = |k: &str| source.get(k).and_then(|v| v.as_str()).map(str::to_string);
        specs.push(GrammarSpec {
            name: name.clone(),
            remote: get("git").ok_or_else(|| anyhow!("grammar {name} is not a git grammar"))?,
            rev: get("rev").ok_or_else(|| anyhow!("grammar {name} has no rev"))?,
            subpath: get("subpath"),
        });
    }
    Ok(specs)
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").args(args).current_dir(dir).env("GIT_TERMINAL_PROMPT", "0").output()
        .context("running git")?;
    if !out.status.success() {
        bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn fetch(spec: &GrammarSpec, out_dir: &Path) -> Result<()> {
    let dir = out_dir.join("sources").join(&spec.name);
    if git(&dir, &["rev-parse", "HEAD"]).ok().as_deref() == Some(spec.rev.as_str()) && dir.join(".git").exists() {
        return Ok(());
    }
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    git(&dir, &["init", "-q"])?;
    git(&dir, &["remote", "add", "origin", &spec.remote])?;
    git(&dir, &["fetch", "-q", "--depth", "1", "origin", &spec.rev])?;
    git(&dir, &["checkout", "-q", "FETCH_HEAD"])?;
    Ok(())
}

/// Sparse-fetch runtime/queries from helide-rs at HELIDE_REV and copy it to <runtime>/queries.
fn sync_queries(runtime: &Path) -> Result<()> {
    let dest = runtime.join("queries");
    let stamp = dest.join(".helide-rev");
    if std::fs::read_to_string(&stamp).ok().as_deref() == Some(HELIDE_REV) {
        println!("  queries          up to date");
        return Ok(());
    }
    let src = runtime.join("grammars").join("sources").join("_helide");
    if git(&src, &["rev-parse", "HEAD"]).ok().as_deref() != Some(HELIDE_REV) {
        if src.exists() {
            std::fs::remove_dir_all(&src)?;
        }
        std::fs::create_dir_all(&src)?;
        git(&src, &["init", "-q"])?;
        git(&src, &["remote", "add", "origin", HELIDE_REMOTE])?;
        git(&src, &["sparse-checkout", "set", "--no-cone", "/runtime/queries/"])?;
        git(&src, &["fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", HELIDE_REV])?;
        git(&src, &["checkout", "-q", "FETCH_HEAD"])?;
    }
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    copy_dir(&src.join("runtime").join("queries"), &dest)?;
    std::fs::write(&stamp, HELIDE_REV)?;
    println!("  queries          synced");
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn build(spec: &GrammarSpec, out_dir: &Path) -> Result<&'static str> {
    let mut src = out_dir.join("sources").join(&spec.name);
    if let Some(sub) = &spec.subpath {
        src = src.join(sub);
    }
    let src = src.join("src");
    let parser = src.join("parser.c");
    let scanner = ["scanner.c", "scanner.cc"].iter().map(|f| src.join(f)).find(|p| p.exists());
    let lib = out_dir.join(format!("{}.{DYLIB_EXT}", spec.name));

    let newest_src = [Some(parser.clone()), scanner.clone()].into_iter().flatten().filter_map(|p| mtime(&p)).max();
    if let (Some(lib_t), Some(src_t)) = (mtime(&lib), newest_src) {
        if lib_t >= src_t {
            return Ok("up to date");
        }
    }

    let compiler = cc::Build::new()
        .cpp(true)
        .opt_level(3)
        .debug(false)
        .cargo_metadata(false)
        .host(TARGET)
        .target(TARGET)
        .try_get_compiler()
        .context("finding a C compiler (MSVC Build Tools)")?;
    let mut cmd = compiler.to_command();
    cmd.current_dir(&src);
    let obj_dir = out_dir.join("sources").join(format!("{}-obj", spec.name));
    std::fs::create_dir_all(&obj_dir)?;

    if compiler.is_like_msvc() {
        cmd.args(["/nologo", "/LD", "/utf-8", "/std:c11", "/I"]).arg(&src);
        cmd.arg(format!("/Fo{}\\", obj_dir.display()));
        if let Some(scanner) = &scanner {
            if scanner.extension().is_some_and(|e| e == "cc") {
                let obj = obj_dir.join("scanner.obj");
                let mut cpp = compiler.to_command();
                cpp.current_dir(&src)
                    .args(["/nologo", "/utf-8", "/std:c++14", "/c", "/I"])
                    .arg(&src)
                    .arg(format!("/Fo{}", obj.display()))
                    .arg(scanner);
                run(cpp)?;
                cmd.arg(obj);
            } else {
                cmd.arg(scanner);
            }
        }
        cmd.arg(&parser).arg("/link").arg(format!("/out:{}", lib.display()));
    } else {
        #[cfg(not(windows))]
        cmd.arg("-fPIC");
        cmd.args(["-shared", "-fno-exceptions", "-I"]).arg(&src).arg("-o").arg(&lib);
        if let Some(scanner) = &scanner {
            if scanner.extension().is_some_and(|e| e == "cc") {
                cmd.arg("-xc++").arg("-std=c++14").arg(scanner);
            } else {
                cmd.arg("-xc").arg("-std=c11").arg(scanner);
            }
        }
        cmd.arg("-xc").arg("-std=c11").arg(&parser);
    }
    run(cmd)?;
    // MSVC leaves .exp/.lib next to the dll; they are useless at runtime.
    for ext in ["exp", "lib"] {
        let _ = std::fs::remove_file(lib.with_extension(ext));
    }
    Ok("built")
}

fn run(mut cmd: Command) -> Result<()> {
    let out = cmd.output().context("running the C compiler")?;
    if !out.status.success() {
        bail!(
            "compile failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout).trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}
