//! Code stats for a folder, from `scc`: copied from helide-rs (helix-term/src/ui/code_stats.rs,
//! v0.2.16), which draws the same numbers at the bottom of its file tree. Keep the two in step:
//! the excluded folders, the scc flags and the fields. The phone formats them (web/src/lib/stats.js).
use crate::{
    util::{ApiErr, ApiResult},
    S,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

/// Folders that hold dependencies or build output, left out like sccc does.
const EXCLUDE: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "bower_components",
    ".pnpm-store",
    ".yarn",
    ".npm",
    "target",
    "dist",
    "build",
    "out",
    "bin",
    "obj",
    "release",
    "debug",
    ".next",
    ".nuxt",
    ".output",
    ".svelte-kit",
    ".astro",
    ".vercel",
    ".netlify",
    ".cache",
    ".turbo",
    ".parcel-cache",
    ".webpack",
    ".rollup.cache",
    "coverage",
    ".coverage",
    "htmlcov",
    "storybook-static",
    ".docusaurus",
    ".venv",
    "venv",
    "env",
    "__pycache__",
    ".tox",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".ipynb_checkpoints",
    ".gradle",
    ".idea",
    ".vscode",
    ".vs",
    ".eclipse",
    "logs",
    "tmp",
    "temp",
    ".tmp",
];

pub fn routes() -> Router<S> {
    Router::new().route("/api/stats", get(stats))
}

#[derive(Deserialize)]
struct StatsQ {
    /// Wire path of a folder (a project or a folder in one).
    path: String,
}

async fn stats(State(s): State<S>, Query(q): Query<StatsQ>) -> ApiResult<Json<Value>> {
    let dir = crate::util::folder(&s.ctx, &q.path, false)?;
    let out = read(&dir).await.map_err(|e| ApiErr(StatusCode::UNPROCESSABLE_ENTITY, e))?;
    Ok(Json(out))
}

/// Runs scc on `dir`. An error is a sentence to show in place of the stats.
async fn read(dir: &Path) -> Result<Value, String> {
    let output = tokio::process::Command::new("scc")
        .args(["--no-gen", "--no-min", "--locomo", "--format", "json2"])
        .arg("--exclude-dir")
        .arg(EXCLUDE.join(","))
        .arg(dir)
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(std::time::Duration::from_secs(20), output)
        .await
        .map_err(|_| "scc took too long.".to_string())?
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => "scc is not installed.".to_string(),
            _ => format!("scc: {err}"),
        })?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    parse(&output.stdout).ok_or_else(|| "scc gave output I could not read.".to_string())
}

fn parse(raw: &[u8]) -> Option<Value> {
    let value: Value = serde_json::from_slice(raw).ok()?;
    let number = |v: &Value, key: &str| v.get(key).and_then(|n| n.as_f64());
    let mut langs = Vec::new();
    let (mut files, mut code, mut bytes) = (0u64, 0u64, 0u64);
    for lang in value.get("languageSummary")?.as_array()? {
        let lang_code = number(lang, "Code").unwrap_or(0.0) as u64;
        files += number(lang, "Count").unwrap_or(0.0) as u64;
        bytes += number(lang, "Bytes").unwrap_or(0.0) as u64;
        code += lang_code;
        langs.push((lang.get("Name")?.as_str()?.to_string(), lang_code));
    }
    langs.sort_by(|a, b| b.1.cmp(&a.1));
    Some(json!({
        "langs": langs.iter().map(|(n, c)| json!({ "name": n, "code": c })).collect::<Vec<_>>(),
        "files": files, "code": code, "bytes": bytes,
        "cost": number(&value, "estimatedCost").unwrap_or(0.0),
        "months": number(&value, "estimatedScheduleMonths").unwrap_or(0.0),
        "people": number(&value, "estimatedPeople").unwrap_or(0.0),
        "llmCost": number(&value, "estimatedLLMCost").unwrap_or(0.0),
        "llmSeconds": number(&value, "estimatedLLMGenerationSeconds").unwrap_or(0.0),
        "llmReviewHours": number(&value, "estimatedLLMReviewHours").unwrap_or(0.0),
    }))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_scc_json2() {
        let json = br#"{"languageSummary":[
            {"Name":"Markdown","Count":4,"Code":380,"Bytes":27650},
            {"Name":"Rust","Count":14,"Code":4198,"Bytes":174716}],
            "estimatedCost":135389.1,"estimatedScheduleMonths":6.43,"estimatedPeople":1.87,
            "estimatedLLMCost":3.04,"estimatedLLMGenerationSeconds":1987.4,
            "estimatedLLMReviewHours":0.77}"#;
        let s = parse(json).unwrap();
        assert_eq!(s["code"], 4578);
        assert_eq!(s["files"], 18);
        assert_eq!(s["langs"][0]["name"], "Rust");
        assert_eq!(s["llmSeconds"], 1987.4);
    }
}
