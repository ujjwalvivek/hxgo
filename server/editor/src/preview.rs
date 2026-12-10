//! Markdown preview, like helide's preview pane: the current buffer (unsaved edits included)
//! rendered to HTML for the phone. Raw HTML in the file is shown as text, never run. Relative
//! links and images are rewritten to `hxgo-file:` / `hxgo-img:` plus a wire path, which the client
//! turns into "open in the editor" and an image fetched through `/api/raw`.
use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};
use std::path::Path;

/// `base` is the wire path of the folder the file is in ("notes-cli/docs").
pub fn render(text: &str, base: &str) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES;
    let events = Parser::new_ext(text, opts).map(|ev| match ev {
        Event::Html(s) | Event::InlineHtml(s) => Event::Text(s),
        Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
            Event::Start(Tag::Link { link_type, dest_url: local(&dest_url, base, "hxgo-file:"), title, id })
        }
        Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
            Event::Start(Tag::Image { link_type, dest_url: local(&dest_url, base, "hxgo-img:"), title, id })
        }
        e => e,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

/// A relative URL becomes `<scheme><wire path>`; anything with a scheme, an anchor or an absolute
/// path stays as it is.
fn local<'a>(url: &CowStr<'a>, base: &str, scheme: &str) -> CowStr<'a> {
    let u = url.as_ref();
    if u.is_empty() || u.starts_with('#') || u.starts_with('/') || u.contains("://") || u.starts_with("mailto:") || u.contains(':') {
        return url.clone();
    }
    let (path, frag) = match u.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (u, None),
    };
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for seg in Path::new(path).iter().filter_map(|s| s.to_str()) {
        match seg {
            "." => {}
            ".." => {
                // never climb out of the project (the first part)
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            s => parts.push(s),
        }
    }
    let mut out = format!("{scheme}{}", parts.join("/"));
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out.into()
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn renders_markdown_and_never_raw_html() {
        let h = render("# Hi\n\n<script>alert(1)</script>\n\n| a | b |\n|---|---|\n| 1 | 2 |\n", "p");
        assert!(h.contains("<h1>Hi</h1>"));
        assert!(h.contains("&lt;script&gt;"));
        assert!(!h.contains("<script>"));
        assert!(h.contains("<table>"));
    }

    #[test]
    fn relative_links_and_images_point_into_hxgo() {
        let h = render("[x](../src/main.rs#L3) [w](https://example.com) ![logo](img/logo.png) [top](#a)", "p/docs");
        assert!(h.contains(r#"href="hxgo-file:p/src/main.rs#L3""#), "{h}");
        assert!(h.contains(r#"href="https://example.com""#));
        assert!(h.contains(r#"src="hxgo-img:p/docs/img/logo.png""#), "{h}");
        assert!(h.contains(r##"href="#a""##));
        // .. never leaves the project
        assert!(render("[x](../../../etc/passwd)", "p/docs").contains("hxgo-file:p/etc/passwd"));
    }
}
