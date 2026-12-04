//! Language loading (helix-loader languages.toml + runtime grammars/queries) and the mapping
//! from Helix highlight scopes to the small class set the phone renders.
use helix_core::syntax::Loader;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Helix scope prefix -> wire class. The highlighter picks the longest matching prefix, so
/// `function.macro` wins over `function`, `constant.numeric` over `constant`, and so on.
pub const SCOPES: &[(&str, &str)] = &[
    ("keyword", "keyword"),
    ("string", "string"),
    ("function.macro", "macro"),
    ("function.builtin", "builtin"),
    ("function", "function"),
    ("type.builtin", "type"),
    ("type", "type"),
    ("constructor", "type"),
    ("constant.numeric", "number"),
    ("constant.character.escape", "escape"),
    ("constant.builtin", "builtin"),
    ("constant", "constant"),
    ("variable.builtin", "builtin"),
    ("variable.other.member", "property"),
    ("variable.parameter", "variable"),
    ("variable", "variable"),
    ("comment", "comment"),
    ("punctuation", "punctuation"),
    ("operator", "operator"),
    ("attribute", "attribute"),
    ("tag", "tag"),
    ("namespace", "namespace"),
    ("label", "label"),
    ("special", "special"),
    ("markup.heading", "keyword"),
    ("markup.link", "string"),
    ("markup.raw", "string"),
    ("markup.bold", "special"),
    ("markup.italic", "special"),
    ("markup.list", "punctuation"),
    ("markup.quote", "comment"),
    ("diff.plus", "string"),
    ("diff.minus", "error"),
    ("error", "error"),
];

pub fn class_of(highlight_idx: usize) -> Option<&'static str> {
    SCOPES.get(highlight_idx).map(|(_, c)| *c)
}

static LOADER: OnceLock<Arc<Loader>> = OnceLock::new();

/// Point helix-loader at `runtime` (must happen before anything touches runtime dirs) and build
/// the language loader once per process.
pub fn init(runtime: &Path) -> Arc<Loader> {
    LOADER
        .get_or_init(|| {
            if std::env::var_os("HELIX_RUNTIME").is_none() {
                // Called once at startup, before the loader reads the environment.
                std::env::set_var("HELIX_RUNTIME", runtime);
            }
            let loader = helix_core::config::default_lang_loader();
            loader.set_scopes(SCOPES.iter().map(|(s, _)| s.to_string()).collect());
            Arc::new(loader)
        })
        .clone()
}
