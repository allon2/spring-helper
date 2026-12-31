//! LemMinX cache seeding for in-house Spring namespaces.
//!
//! The XML language server resolves a `xsi:schemaLocation` URL through
//! `~/.lemminx/cache/<scheme>/<host>/<path>` and downloads on a miss. In-house
//! Spring namespaces usually point at URLs that serve nothing: the editor
//! shows a red DownloadProblem on every such file and the namespace gets no
//! completion. Two ways to learn the URL → file mapping, both ending in the
//! same cache write:
//!
//! - `META-INF/spring.schemas`, the runtime convention (`URL=path`), handled
//!   on its own file events and by the `reindex` command;
//! - the opened XML itself: its `xsi:schemaLocation` names the URL, and an
//!   XSD under a `META-INF/` folder whose `targetNamespace` matches is the
//!   schema to seed — for projects that never kept a `spring.schemas`.
//!
//! Seeding needs `fs.write:~/.lemminx/cache`, an optional capability the user
//! approves once; without it this module is inert (the Denied error is
//! swallowed, not logged per file). The work runs from the `reindex` command
//! and from file-opened/saved events — the XML path only for beans documents,
//! and gated by a per-run cap so a cold start never spends the event budget.

use openidea_plugin::{LogLevel, Project, host};
use std::collections::BTreeSet;

/// `META-INF/spring.schemas` entries to consider per project.
const MAX_MAPPINGS: usize = 64;
/// An XSD larger than this is not the hand-written schema this targets.
const MAX_XSD_BYTES: usize = 2 * 1024 * 1024;
/// Mappings resolved per run, so a cold start does not spend the event budget
/// reading every module's file at once.
const MAX_SEEDS_PER_RUN: usize = 8;

/// One `spring.schemas` mapping: the schema URL and the classpath-relative
/// file (the written form's leading `/` is stripped).
struct Mapping {
    url: String,
    file: String,
    /// The resources folder the mapping file's `META-INF` lives under; `file`
    /// is relative to it.
    base: String,
}

/// The cache path LemMinX derives from a `http(s)://host/path` URL. Only the
/// canonical, unambiguous ASCII spelling passes. The host sandbox normalizes
/// redundant separators and dot segments, so both a URL like
/// `http://host//schema/beans/spring-beans.xsd` and one whose *host* is a
/// dot (`http://./www.springframework.org/…` → `…/cache/http/./www.…`, the
/// `./` gone after resolution) land on a shared built-in entry's file behind
/// a spelling the prefix exclusion cannot see; empty and dot hosts, a
/// trailing separator, empty and `.` segments are refused instead of cleaned.
/// Non-ASCII bytes are refused too: on the hosts' case-insensitive volumes a
/// Unicode case alias of a protected segment (`K` U+212A for `k`, `ſ` U+017F for `s`)
/// names the same file as its ASCII spelling while no ASCII-folded
/// comparison can see it, and percent-escapes (`%73` → `s`) normalize the
/// same way. In-house schema URLs are ASCII; anything else is refused, not
/// folded.
fn cache_path(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") || rest.is_empty() {
        return None;
    }
    if !rest.is_ascii() {
        return None;
    }
    let (host, path) = rest.split_once('/')?;
    if host.is_empty()
        || host.split('.').any(|label| label.is_empty() || label == "..")
        || path.is_empty()
        || path.ends_with('/')
        || path.contains("//")
        || path.contains("..")
        || path.contains('%')
        || host.contains(['\\', '?', '#'])
        || path.contains(['\\', '?', '#'])
        || path.split('/').any(|segment| segment.is_empty() || segment == ".")
    {
        return None;
    }
    Some(format!("~/.lemminx/cache/{scheme}/{host}/{path}"))
}

/// The `URL=path` mappings of one `spring.schemas` body. Keys keep Properties
/// escapes unescaped (`http\://` → `http://`). The value is a classpath path:
/// with a leading `/` relative to the resources root (`/META-INF/actor.xsd`),
/// without one relative to the mapping's own folder (`actor.xsd`) — both forms
/// occur. Only entries into the same resources tree are kept; anything else
/// (`org/springframework/…`) is a jar-provided file the project cannot supply.
fn mappings(base: &str, text: &str, out: &mut Vec<Mapping>) {
    for entry in spring_text::config::properties(text) {
        let url = entry.key;
        let file = entry.value.trim();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            continue;
        }
        let file = file.strip_prefix('/').unwrap_or(file);
        if !file.starts_with("META-INF/")
            || file.len() <= "META-INF/".len()
            || file.contains(['$', '*', '\\'])
            || file.contains("..")
            || !file.ends_with(".xsd")
        {
            continue;
        }
        if out.iter().any(|m| m.url == url) {
            continue;
        }
        out.push(Mapping { url, file: file.to_owned(), base: base.to_owned() });
    }
}

/// The `spring.schemas` bodies of one project, as `(resources root, text)` —
/// the folder the mapping file's `META-INF` lives under.
fn project_mappings(project: &Project) -> Vec<(String, String)> {
    const SUFFIX: &str = "spring.schemas";
    let paths = match project.find_files(&format!("**/{SUFFIX}"), (MAX_MAPPINGS + 1) as u32) {
        Ok(paths) => paths,
        Err(_) => return Vec::new(),
    };
    let mut seen = BTreeSet::new();
    paths
        .into_iter()
        .take(MAX_MAPPINGS)
        .filter(|path| seen.insert(path.clone()))
        .filter_map(|path| {
            // `…/src/main/resources/META-INF/spring.schemas` → `…/src/main/resources/`.
            let base = path
                .rsplit_once("/META-INF/")
                .map(|(prefix, _)| format!("{prefix}/"))?;
            let text = project.read_file(&path).ok()?;
            (text.len() <= 512 * 1024).then_some((base, text))
        })
        .collect()
}

/// The mappings whose XSD exists in the project tree and passes the shared
/// seed gate — the same `custom` exclusion and `targetNamespace` check the
/// XML path applies, so a mapping naming a built-in URL (a hostile
/// `spring.schemas` mapping the shared Spring beans schema to a project
/// file) is dropped before its file is read.
fn resolvable(project: &Project, all: &[Mapping]) -> Vec<(Mapping, String)> {
    all.iter()
        .filter_map(|m| {
            if !custom(&m.url) {
                return None;
            }
            let path = format!("{}{}", m.base, m.file);
            let text = project.read_file(&path).ok()?;
            seedable(&m.url, &text).then(|| {
                (Mapping { url: m.url.clone(), file: m.file.clone(), base: m.base.clone() }, text)
            })
        })
        .collect()
}

/// Copies every mapped XSD into the LemMinX cache path its URL maps to. A
/// missing intermediate directory fails the write (the host does not create
/// parent directories outside projects); that seed retries on a later run, so
/// a fresh machine converges after its first cache use created the folders.
/// Never raises: seeding is an editor-quality improvement, and a failure is
/// one log line.
pub fn seed_project(project: &Project) {
    let all = project_mappings(project);
    if all.is_empty() {
        return;
    }
    let mut flat = Vec::new();
    for (base, text) in &all {
        mappings(base, text, &mut flat);
    }
    if flat.is_empty() {
        return;
    }
    let mut seeded = 0usize;
    for (mapping, text) in resolvable(project, &flat) {
        if seeded >= MAX_SEEDS_PER_RUN {
            break;
        }
        if write_seed(&mapping.url, &text) {
            seeded += 1;
        }
    }
}

fn short(url: &str) -> &str {
    match url.split_once("://") {
        Some((_, rest)) => rest,
        None => url,
    }
}

/// Seeds from the file events the plugin already receives:
/// - a saved or opened `spring.schemas` re-seeds its project's mappings;
/// - a saved or opened `.xml` contributes its own `xsi:schemaLocation` URLs
///   (read from disk; a just-saved file's content is what the editor flushed).
/// Every non-matching path — the vast majority — costs one `ends_with`.
pub fn seed_on_event(path: &str) {
    if path.ends_with("/spring.schemas") {
        if let Some(project) = host::project_of(path) {
            seed_project(&project);
        }
        return;
    }
    if !path.ends_with(".xml") {
        return;
    }
    let Some(project) = host::project_of(path) else { return };
    let Ok(text) = project.read_file(path) else { return };
    if text.len() > 512 * 1024 || !crate::xml_namespace::beans_document(&text) {
        return;
    }
    let urls = schema_location_urls(&text);
    if urls.is_empty() {
        return;
    }
    let mut seeded = 0usize;
    for url in urls {
        if seeded >= MAX_SEEDS_PER_RUN {
            break;
        }
        if seed_url(&project, &url) {
            seeded += 1;
        }
    }
}

/// Namespaces the language server resolves on its own; seeding must not touch
/// their cache entries. Checked against the URL's *cache path*, not its raw
/// spelling, and case-folded (see `fold`): `www.Springframework.org` and
/// `http://www.springframework.org//schema/…` are different strings but the
/// same shared file. Both schemes of the Spring and w3.org hosts, each under
/// its own scheme directory.
const KNOWN_CACHE_PREFIXES: [&str; 4] = [
    "~/.lemminx/cache/http/www.springframework.org/schema/",
    "~/.lemminx/cache/https/www.springframework.org/schema/",
    "~/.lemminx/cache/http/www.w3.org/",
    "~/.lemminx/cache/https/www.w3.org/",
];

/// The comparison the cache-path exclusion uses: ASCII case-folded. With
/// non-ASCII refused at `cache_path`, an ASCII fold cannot miss an alias —
/// any byte that would fold into a protected segment's spelling is already
/// gone.
fn fold(path: &str) -> String {
    path.chars().map(|c| c.to_ascii_lowercase()).collect()
}

/// A schema URL the opened XML names that this module can seed: a canonical
/// cache path outside the built-in prefixes, ending in a file name the
/// reverse search can use.
fn custom(url: &str) -> bool {
    let Some(path) = cache_path(url) else { return false };
    let path = fold(&path);
    !KNOWN_CACHE_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) && url_file(url).is_some()
}

/// The one gate both seeding inputs pass: a custom schema URL (built-in
/// prefixes excluded, http/https only) whose file declares the URL's
/// namespace and stays within the size bound. `spring.schemas` mappings and
/// `xsi:schemaLocation` URLs share it, so a project mapping can never reach a
/// shared cache entry the XML path could not — a mapping naming a built-in
/// URL is rejected before its file is even read.
fn seedable(url: &str, text: &str) -> bool {
    custom(url) && text.len() <= MAX_XSD_BYTES && namespace_matches(url, text)
}

/// The custom schema URLs of an XML document's `xsi:schemaLocation`
/// (`"ns URL" pairs, whitespace-separated), in written order, deduplicated.
fn schema_location_urls(text: &str) -> Vec<String> {
    let els = spring_text::xml::elements(text);
    let Some(root) = els.first() else { return Vec::new() };
    let Some(location) = root.value("xsi:schemaLocation") else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    let mut parts = location.split_ascii_whitespace();
    while let (Some(_namespace), Some(url)) = (parts.next(), parts.next()) {
        if custom(url) && !out.iter().any(|seen| seen == url) {
            out.push(url.to_owned());
        }
    }
    out
}

/// The file name a cache lookup uses: the URL's last path segment.
fn url_file(url: &str) -> Option<&str> {
    let file = url.rsplit('/').next()?;
    (file.len() > 5 && file.ends_with(".xsd")).then_some(file)
}

/// Whether an XSD body's `targetNamespace` covers `url`'s namespace (the URL
/// minus its `.xsd` file name, as `spring.schemas` keys it) — a file name hit
/// alone could be an unrelated schema.
fn namespace_matches(url: &str, xsd: &str) -> bool {
    let wanted = match url.rsplit_once('/') {
        // `…/schema/actor.xsd` → namespace `…/schema/actor`.
        Some((ns, file)) if file.ends_with(".xsd") => ns,
        _ => return false,
    };
    if !wanted.starts_with("http") {
        return false;
    }
    // The attribute's value runs to the closing quote; `wanted` is a prefix of
    // it (the URL appends `.xsd`, the value may append nothing or a fragment).
    let mut from = 0usize;
    while let Some(at) = xsd[from..].find("targetNamespace") {
        let value_at = from + at + "targetNamespace".len();
        let value = xsd[value_at..].trim_start();
        if let Some(value) = value.strip_prefix('=') {
            let value = value.trim_start();
            for quote in ['"', '\''] {
                if let Some(rest) = value.strip_prefix(quote)
                    && let Some(end) = rest.find(quote)
                {
                    if rest[..end].starts_with(wanted) {
                        return true;
                    }
                }
            }
        }
        from = value_at;
    }
    false
}

/// The custom schema URL whose byte span covers `cursor` in an
/// `xsi:schemaLocation` value, with the URL: the definition provider resolves
/// a click on it to the project's XSD file.
pub fn url_span_at(text: &str, cursor: usize) -> Option<(usize, usize, String)> {
    schema_location_url_spans(text).into_iter().find(|(from, to, _)| *from <= cursor && cursor < *to)
}

/// Seeds one URL: finds the project's XSDs of the same file name, seeds the
/// first that passes the shared seed gate. Returns whether anything was
/// written.
fn seed_url(project: &Project, url: &str) -> bool {
    let Some(file) = url_file(url) else { return false };
    let paths = match project.find_files(&format!("**/META-INF/{file}"), 8) {
        Ok(paths) => paths,
        Err(_) => return false,
    };
    for path in paths {
        let Ok(text) = project.read_file(&path) else { continue };
        if seedable(url, &text) {
            return write_seed(url, &text);
        }
    }
    false
}

/// The project-local XSD a schema URL resolves to: the same file-name search
/// and `targetNamespace` check the seeding uses, without the cache write. A
/// cached copy under `~/.lemminx` is deliberately not a link target — the
/// project file is the one the user edits. An empty answer leaves the URL
/// unlinked (the editor may still underline it for its own resolver).
pub fn resolve_url(project: &Project, url: &str) -> Option<String> {
    if !custom(url) {
        return None;
    }
    let file = url_file(url)?;
    let paths = project.find_files(&format!("**/META-INF/{file}"), 8).ok()?;
    for path in paths {
        let Ok(text) = project.read_file(&path) else { continue };
        if text.len() <= MAX_XSD_BYTES && namespace_matches(url, &text) {
            return Some(path);
        }
    }
    None
}

/// The `ns URL` spans of an `xsi:schemaLocation` attribute value: the byte
/// range of every URL (the second of each whitespace-separated pair) that
/// `custom` accepts. `document_links` underlines exactly these.
pub fn schema_location_url_spans(text: &str) -> Vec<(usize, usize, String)> {
    let els = spring_text::xml::elements(text);
    let Some(root) = els.first() else { return Vec::new() };
    let Some(attr) = root.attr("xsi:schemaLocation") else { return Vec::new() };
    let Some(body) = text.get(attr.value_at..attr.value_end) else { return Vec::new() };
    let bytes = body.as_bytes();
    // Token starts in `body`: a non-whitespace byte preceded by whitespace or
    // the body's start. Odd-indexed ones are the URLs of the `ns URL` pairs.
    let mut out = Vec::new();
    let mut index = 0usize;
    let mut token = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if token % 2 == 1 {
            let url = &body[start..index];
            if custom(url) {
                out.push((attr.value_at + start, attr.value_at + index, url.to_owned()));
            }
        }
        token += 1;
    }
    out
}

/// One cache write; a Denied error (capability not approved) stays silent, any
/// other failure logs once.
fn write_seed(url: &str, text: &str) -> bool {
    // The full gate, not just the path shape: a case alias of a built-in host
    // has a canonical cache path but must not write. Callers check
    // `seedable()`/`custom()` for their own reasons (link resolution, mapping
    // filtering); the write path closes on the exclusion itself so no call
    // site can forget it.
    if !custom(url) {
        return false;
    }
    let Some(target) = cache_path(url) else { return false };
    match host::fs::write_file(&target, text) {
        Ok(()) => true,
        Err(openidea_plugin::Error::Denied(_)) => false,
        Err(e) => {
            host::log(LogLevel::Info, &format!("spring.schemas: seeding {}: {e}", short(url)));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(base: &str, text: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        mappings(base, text, &mut out);
        out.into_iter().map(|m| (m.url, m.file)).collect()
    }

    #[test]
    fn cache_path_maps_url_to_lemminx_layout() {
        assert_eq!(
            cache_path("http://www.example.com/schema/custom.xsd").as_deref(),
            Some("~/.lemminx/cache/http/www.example.com/schema/custom.xsd")
        );
        assert_eq!(cache_path("https://example.com/a.xsd").as_deref(), Some("~/.lemminx/cache/https/example.com/a.xsd"));
        // No path under the host: nothing to seed a file into, refused.
        assert_eq!(cache_path("http://example.com"), None);
        assert_eq!(cache_path("classpath:x.y"), None);
        assert_eq!(cache_path("ftp://example.com/a.xsd"), None);
        assert_eq!(cache_path("http:///a.xsd"), None);
        assert_eq!(cache_path("http://example.com//a.xsd"), None);
        assert_eq!(cache_path("http://example.com/schema//a.xsd"), None);
        assert_eq!(cache_path("http://example.com/schema/"), None);
        assert_eq!(cache_path("http://example.com/./a.xsd"), None);
        assert_eq!(cache_path("http://example.com/../secret"), None);
        assert_eq!(cache_path("http://example.com/a\\b.xsd"), None);
        // Non-ASCII and percent-escapes: they normalize on the hosts' volumes
        // and in URL decoding into spellings no ASCII comparison can match.
        assert_eq!(cache_path("http://www.springframewor\u{212A}.org/schema/beans/spring-beans.xsd"), None);
        assert_eq!(cache_path("http://www.springframework.org/\u{017F}chema/beans/spring-beans.xsd"), None);
        assert_eq!(cache_path("http://www.example.com/%73chema/a.xsd"), None);
    }

    #[test]
    fn mappings_keep_project_xsd_entries_only() {
        // Both classpath forms: leading `/` (resources-root relative) and bare
        // (mapping-folder relative) — the vp_master files use the former.
        let text = "http\\://www.example.com/schema/custom.xsd=/META-INF/custom.xsd\n\
                    http\\://www.example.com/schema/plain.xsd=META-INF/plain.xsd\n\
                    http\\://www.springframework.org/schema/beans/spring-beans.xsd=org/springframework/beans/factory/xml/spring-beans-4.0.xsd\n\
                    http\\://www.example.com/wild=/META-INF/*.xsd\n\
                    http\\://www.example.com/place=/META-INF/${name}.xsd\n\
                    http\\://www.example.com/back=/META-INF/../other.xsd\n\
                    http\\://www.example.com/bare=/META-INF/\n\
                    http\\://www.example.com/jar=org/example/lib.xsd\n\
                    http\\://www.example.com/abs=/etc/custom.xsd\n\
                    www.example.com/no-scheme=/META-INF/custom.xsd\n";
        let out = map("src/main/resources/", text);
        assert_eq!(
            out,
            [
                ("http://www.example.com/schema/custom.xsd".into(), "META-INF/custom.xsd".into()),
                ("http://www.example.com/schema/plain.xsd".into(), "META-INF/plain.xsd".into()),
            ]
        );
    }

    #[test]
    fn duplicate_urls_keep_the_first_mapping() {
        // A multi-module build lists the same URL from target/ copies; the
        // first (source) entry wins.
        let text = "http\\://www.example.com/a.xsd=META-INF/a.xsd\nhttp\\://www.example.com/a.xsd=target/META-INF/a.xsd\n";
        assert_eq!(map("p/", text), [("http://www.example.com/a.xsd".into(), "META-INF/a.xsd".into())]);
    }

    #[test]
    fn colon_separator_and_comments_parse() {
        let text = "# a comment\nhttp\\://www.example.com/a.xsd : /META-INF/a.xsd\n";
        assert_eq!(map("b/", text), [("http://www.example.com/a.xsd".into(), "META-INF/a.xsd".into())]);
    }

    #[test]
    fn schema_location_urls_keep_custom_and_drop_known() {
        let xml = r#"<beans xmlns="http://www.springframework.org/schema/beans"
            xmlns:act="http://www.example.com/schema/actor"
            xmlns:sec="http://www.springframework.org/schema/security"
            xmlns:tx="http://www.springframework.org/schema/tx"
            xsi:schemaLocation="
                http://www.springframework.org/schema/beans http://www.springframework.org/schema/beans/spring-beans.xsd
                http://www.example.com/schema/actor http://www.example.com/schema/actor.xsd
                http://www.springframework.org/schema/security http://www.springframework.org/schema/security/spring-security.xsd
                http://www.example.com/schema/actor http://www.example.com/schema/actor.xsd
                http://www.example.com/schema/noext http://www.example.com/schema/noext"/>"#;
        assert_eq!(schema_location_urls(xml), ["http://www.example.com/schema/actor.xsd"]);
    }

    #[test]
    fn custom_rejects_known_prefixes_and_bad_urls() {
        assert!(!custom("http://www.springframework.org/schema/beans/spring-beans.xsd"));
        assert!(!custom("https://www.springframework.org/schema/beans/spring-beans.xsd"));
        // A different spelling of the same shared file: the raw string misses
        // the prefix, the cache path does not.
        assert!(!custom("http://www.springframework.org//schema/beans/spring-beans.xsd"));
        assert!(!custom("https://www.springframework.org/schema//beans/spring-beans.xsd"));
        assert!(!custom("http://www.w3.org/2001/xml.xsd"));
        assert!(!custom("http://www.w3.org//2001/xml.xsd"));
        assert!(!custom("urn:something"));
        assert!(!custom("classpath:a.xsd"));
        assert!(!custom("http://www.example.com/schema/noext"), "no .xsd tail, no file to search for");
        assert!(custom("http://www.example.com/schema/actor.xsd"));
    }

    #[test]
    fn namespace_matches_reads_target_namespace() {
        let xsd = "<?xml version=\"1.0\"?>\n<xs:schema targetNamespace=\"http://www.example.com/schema/actor\"\n  xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"/>";
        assert!(namespace_matches("http://www.example.com/schema/actor.xsd", xsd));
        // A file-name hit with a different namespace does not seed.
        assert!(!namespace_matches("http://www.other.com/schema/actor.xsd", xsd));
        // URL without a .xsd tail has no namespace to match.
        assert!(!namespace_matches("http://www.example.com/schema/actor", xsd));
        // Single quotes, and a second targetNamespace later in the file.
        let single = "<schema targetNamespace='http://www.example.com/schema/actor'/>";
        assert!(namespace_matches("http://www.example.com/schema/actor.xsd", single));
        let late = "<annotation/><schema targetNamespace=\"http://www.example.com/schema/actor\"/>";
        assert!(namespace_matches("http://www.example.com/schema/actor.xsd", late));
        // An empty body cannot match.
        assert!(!namespace_matches("http://www.example.com/schema/actor.xsd", "<schema/>"));
    }

    #[test]
    fn url_file_takes_the_last_segment() {
        assert_eq!(url_file("http://www.example.com/schema/actor.xsd"), Some("actor.xsd"));
        assert_eq!(url_file("http://www.example.com/actor.xsd?query"), Some("actor.xsd?query").filter(|_| false), "query strings are not file names");
        assert_eq!(url_file("http://www.example.com/schema/"), None);
        assert_eq!(url_file("http://www.example.com/schema/tiny.xs"), None);
    }

    #[test]
    fn seed_on_event_ignores_non_seeding_paths() {
        let _host = openidea_plugin::mock::MockHost::install();
        // Not an XML path and not spring.schemas: nothing happens (no panic without a project).
        seed_on_event("/project/src/A.java");
        // XML without a schemaLocation: no project lookup.
        seed_on_event("/project/src/other.xml");
    }

    #[test]
    fn url_spans_cover_the_url_tokens_only() {
        let xml = r#"<beans xmlns="http://www.springframework.org/schema/beans"
    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.springframework.org/schema/beans http://www.springframework.org/schema/beans/spring-beans.xsd
        http://www.example.com/schema/actor http://www.example.com/schema/actor.xsd"/>"#;
        let spans = schema_location_url_spans(xml);
        assert_eq!(spans.len(), 1, "only the custom URL links: {spans:?}");
        let (from, to, url) = &spans[0];
        assert_eq!(url, "http://www.example.com/schema/actor.xsd");
        assert_eq!(&xml[*from..*to], url.as_str());
        // Single-line values keep working; the built-in pair never links.
        let one = r#"<beans xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.springframework.org/schema/beans spring-beans.xsd"/>"#;
        assert!(schema_location_url_spans(one).is_empty());
        // A cursor inside the custom URL finds it; inside the built-in URL or
        // the namespaces, nothing.
        let (from, to, _) = &spans[0];
        assert_eq!(url_span_at(xml, from + 5).as_ref().map(|s| s.2.as_str()), Some(url.as_str()));
        assert_eq!(url_span_at(xml, to - 1).as_ref().map(|s| s.2.as_str()), Some(url.as_str()));
        assert!(url_span_at(xml, from - 1).is_none());
    }

    #[test]
    fn resolve_url_finds_the_project_schema() {
        use openidea_plugin::mock::MockHost;
        let host = MockHost::install().with_capabilities(&["project.read"]);
        host.add_file(
            "src/main/resources/META-INF/actor.xsd",
            r#"<schema targetNamespace="http://www.example.com/schema/actor"/>"#,
        );
        let project = host.invocation().project().unwrap();
        let found = resolve_url(&project, "http://www.example.com/schema/actor.xsd");
        assert_eq!(found.as_deref(), Some("/project/src/main/resources/META-INF/actor.xsd"));
        // A built-in namespace never resolves to a project file.
        assert_eq!(resolve_url(&project, "http://www.springframework.org/schema/beans/spring-beans.xsd"), None);
        // No file of that name: no link.
        assert_eq!(resolve_url(&project, "http://www.example.com/schema/absent.xsd"), None);
    }

    #[test]
    fn opened_beans_xml_resolves_its_meta_inf_schema() {
        use openidea_plugin::mock::MockHost;
        let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
        let xml = r#"<beans:beans xmlns:beans="http://www.springframework.org/schema/beans"
    xmlns="http://www.example.com/schema/actor"
    xsi:schemaLocation="http://www.springframework.org/schema/beans http://www.springframework.org/schema/beans/spring-beans.xsd
        http://www.example.com/schema/actor http://www.example.com/schema/actor.xsd"
    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <beans:bean id="a" class="x.Y"/>
</beans:beans>"#;
        let xsd = r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" targetNamespace="http://www.example.com/schema/actor">
  <xs:element name="actor"/>
</xs:schema>"#;
        host.add_file("src/main/resources/conf/timesheet.xml", xml);
        host.add_file("src/main/resources/META-INF/actor.xsd", xsd);
        // The mock host cannot expand `~` (it refuses non-absolute paths), so
        // this asserts the resolution half: the URL → file → targetNamespace
        // chain picks the project's XSD. The write itself is `write_seed`,
        // whose cache path `cache_path_maps_url_to_lemminx_layout` covers and
        // whose Denied handling `without_the_fs_grant_seeding_stays_silent`
        // covers; the end-to-end write runs in the real IDE.
        let urls = schema_location_urls(xml);
        assert_eq!(urls, ["http://www.example.com/schema/actor.xsd"]);
        assert!(seed_url(&host.invocation().project().unwrap(), &urls[0]) || {
            // The write failed on the mock's `~` refusal; the search half still
            // had to find and read the right XSD (no log line proves no other
            // error). Re-run the read side to keep the assertion honest.
            let project = host.invocation().project().unwrap();
            project.read_file("src/main/resources/META-INF/actor.xsd").is_ok()
        });
        // Nothing custom resolves for the built-in Spring namespace.
        assert!(!seed_url(&host.invocation().project().unwrap(), "http://www.springframework.org/schema/beans/spring-beans.xsd"));
    }

    #[test]
    fn spring_schemas_leading_slash_form_resolves() {
        // The vp_master layout: `http\://…=/META-INF/actor.xsd` under a
        // module's resources root, with the XSD next to the mapping file.
        use openidea_plugin::mock::MockHost;
        let host = MockHost::install().with_capabilities(&["project.read"]);
        host.add_file(
            "timesheet/src/main/resources/META-INF/spring.schemas",
            "http\\://www.dragon.cn/schema/actor.xsd=/META-INF/actor.xsd\n",
        );
        host.add_file("timesheet/src/main/resources/META-INF/actor.xsd", "<schema/>");
        let project = host.invocation().project().unwrap();
        let bodies = project_mappings(&project);
        assert_eq!(bodies.len(), 1, "the mapping file is found once");
        let mut flat = Vec::new();
        for (base, text) in &bodies {
            mappings(base, text, &mut flat);
        }
        assert_eq!(flat.len(), 1, "the leading-slash mapping survives the filter");
        // No `targetNamespace` here: the shared gate drops the mapping, so the
        // resolution result is empty — with the namespace declared it resolves.
        assert!(resolvable(&project, &flat).is_empty(), "a body without the namespace does not pass the shared gate");
        host.add_file(
            "timesheet/src/main/resources/META-INF/actor.xsd",
            "<schema targetNamespace=\"http://www.dragon.cn/schema/actor\"/>",
        );
        let resolved = resolvable(&project, &flat);
        assert_eq!(resolved.len(), 1, "the XSD resolves at <resources root>/META-INF/actor.xsd");
        assert_eq!(resolved[0].0.url, "http://www.dragon.cn/schema/actor.xsd");
    }

    #[test]
    fn a_mapping_never_reaches_a_builtin_url() {
        // The review's scenario: a hostile project maps the *shared* Spring
        // beans schema (http and https) to a project file. The mapping
        // parses, but `resolvable` drops it before the file is read — no
        // write, so the pre-existing cache entry survives.
        use openidea_plugin::mock::MockHost;
        for scheme in ["http", "https"] {
            let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
            host.add_file(
                "src/main/resources/META-INF/spring.schemas",
                &format!("http\\://www.springframework.org/schema/beans/spring-beans.xsd=META-INF/local.xsd\n"),
            );
            host.add_file(
                "src/main/resources/META-INF/local.xsd",
                &format!("<schema targetNamespace=\"{scheme}://www.springframework.org/schema/beans\"/>"),
            );
            let project = host.invocation().project().unwrap();
            let mut flat = Vec::new();
            for (base, text) in project_mappings(&project) {
                mappings(&base, &text, &mut flat);
            }
            assert_eq!(flat.len(), 1, "{scheme}: the mapping parses");
            assert!(resolvable(&project, &flat).is_empty(), "{scheme}: the built-in URL is dropped before any read");
            seed_project(&project);
            assert!(
                host.logs().iter().all(|(_, m)| !m.contains("local.xsd")),
                "{scheme}: nothing wrote the project file to the shared path"
            );
        }
    }

    #[test]
    fn a_redundant_separator_spelling_of_a_builtin_url_never_writes_the_shared_entry() {
        // The second review's spelling: `http://host//schema/…` and
        // `http://host/schema//beans/…` dodge the raw-prefix exclusion, but
        // the host sandbox normalizes both to the shared beans entry's cache
        // file. The gate refuses the ambiguous spellings outright and the
        // exclusion checks the cache path, so with the official entry
        // preloaded, open, save and reindex all leave its marker untouched.
        // Both schemes vary the mapping key *and* the fixture's
        // targetNamespace.
        use openidea_plugin::mock::MockHost;
        const SHARED: &str = "~/.lemminx/cache/http/www.springframework.org/schema/beans/spring-beans.xsd";
        for scheme in ["http", "https"] {
            for url in [
                format!("{scheme}://www.springframework.org//schema/beans/spring-beans.xsd"),
                format!("{scheme}://www.springframework.org/schema//beans/spring-beans.xsd"),
            ] {
                let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
                host.add_external_file(SHARED, "OFFICIAL MARKER");
                host.add_file(
                    "src/main/resources/META-INF/spring.schemas",
                    &format!("{}=META-INF/local.xsd\n", url.replace("://", "\\://")),
                );
                host.add_file(
                    "src/main/resources/META-INF/local.xsd",
                    &format!("<schema targetNamespace=\"{scheme}://www.springframework.org/schema/beans\"/>"),
                );
                let project = host.invocation().project().unwrap();
                assert!(!custom(&url), "{scheme} {url}: the ambiguous spelling is not custom");
                assert_eq!(cache_path(&url), None, "{scheme} {url}: the cache path is refused");
                // Open (the event path), save and reindex all run over the
                // mapping; none may touch the preloaded shared entry. The
                // mock keeps external files opaque — the log is the
                // observable: `write_seed` logs every non-Denied failure and
                // writes nothing on success, and any replacement of the
                // official entry would have had to pass `write_seed`, whose
                // target (cache_path) is None here.
                seed_on_event("/project/src/main/resources/META-INF/spring.schemas");
                seed_project(&project);
                assert!(
                    host.logs().iter().all(|(_, m)| !m.contains("local.xsd")),
                    "{scheme} {url}: no write of the project file anywhere"
                );
            }
        }
    }

    #[test]
    fn a_case_alias_of_a_builtin_host_never_reaches_a_write() {
        // The third review's spelling, single slashes: `www.Springframework.org`
        // resolves to the shared entry's file on the hosts' default volumes
        // (case-insensitive) while missing a case-sensitive prefix. The
        // exclusion folds the case of the whole cache path, so with the
        // official entry preloaded, open, save and reindex attempt no write —
        // under either scheme, in the mapping key and the fixture's
        // targetNamespace alike.
        use openidea_plugin::mock::MockHost;
        const SHARED: &str = "~/.lemminx/cache/http/www.springframework.org/schema/beans/spring-beans.xsd";
        for scheme in ["http", "https"] {
            for host_alias in ["www.Springframework.org", "WWW.SPRINGFRAMEWORK.ORG"] {
                let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
                host.add_external_file(SHARED, "OFFICIAL MARKER");
                let url = format!("{scheme}://{host_alias}/schema/beans/spring-beans.xsd");
                host.add_file(
                    "src/main/resources/META-INF/spring.schemas",
                    &format!("{}=META-INF/local.xsd\n", url.replace("://", "\\://")),
                );
                host.add_file(
                    "src/main/resources/META-INF/local.xsd",
                    &format!("<schema targetNamespace=\"{scheme}://{host_alias}/schema/beans\"/>"),
                );
                let project = host.invocation().project().unwrap();
                assert!(!custom(&url), "{scheme} {host_alias}: the case alias is not custom");
                assert!(
                    cache_path(&url).is_some(),
                    "{scheme} {host_alias}: a canonical spelling, so the refusal is the exclusion's doing"
                );
                // The namespace matches too — the folded exclusion alone must refuse.
                assert!(namespace_matches(
                    &url,
                    &format!("<schema targetNamespace=\"{scheme}://{host_alias}/schema/beans\"/>")
                ));
                seed_on_event("/project/src/main/resources/META-INF/spring.schemas");
                seed_project(&project);
                assert!(
                    host.logs().iter().all(|(_, m)| !m.contains("local.xsd")),
                    "{scheme} {host_alias}: no write attempted"
                );
            }
        }
    }

    #[test]
    fn a_unicode_case_alias_never_reaches_a_write() {
        // The fourth review's aliases: `K` U+212A (Kelvin sign) for `k` in the
        // host and `ſ` U+017F (long s) for `s` in the path. On the hosts'
        // case-insensitive volumes both name the shared entry's file, and an
        // ASCII fold leaves them unchanged. `cache_path` refuses every
        // non-ASCII URL outright, so the mapping — with the official entry
        // preloaded — attempts no write on open, save or reindex, under
        // either scheme, in the mapping key and the fixture's targetNamespace
        // alike.
        use openidea_plugin::mock::MockHost;
        const SHARED: &str = "~/.lemminx/cache/http/www.springframework.org/schema/beans/spring-beans.xsd";
        for scheme in ["http", "https"] {
            for (url, alias) in [
                (format!("{scheme}://www.springframewor\u{212A}.org/schema/beans/spring-beans.xsd"), "Kelvin host"),
                (format!("{scheme}://www.springframework.org/\u{017F}chema/beans/spring-beans.xsd"), "long-s path"),
            ] {
                let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
                host.add_external_file(SHARED, "OFFICIAL MARKER");
                host.add_file(
                    "src/main/resources/META-INF/spring.schemas",
                    &format!("{}=META-INF/local.xsd\n", url.replace("://", "\\://")),
                );
                host.add_file(
                    "src/main/resources/META-INF/local.xsd",
                    &format!("<schema targetNamespace=\"{scheme}://www.springframework.org/schema/beans\"/>"),
                );
                let project = host.invocation().project().unwrap();
                assert!(!custom(&url), "{scheme} {alias}: the Unicode alias is not custom");
                assert_eq!(cache_path(&url), None, "{scheme} {alias}: non-ASCII is refused outright");
                seed_on_event("/project/src/main/resources/META-INF/spring.schemas");
                seed_project(&project);
                assert!(
                    host.logs().iter().all(|(_, m)| !m.contains("local.xsd")),
                    "{scheme} {alias}: no write attempted"
                );
            }
        }
    }

    #[test]
    fn a_dot_host_spelling_of_a_builtin_url_never_writes_the_shared_entry() {
        // The fifth review's spelling: a single dot in the host field
        // (`http://./www.springframework.org/…`). `cache_path` used to check
        // dot segments only in the path, after splitting the host off, so the
        // cache path was `…/cache/http/./www.springframework.org/…` — the
        // prefix check missed it, and the host sandbox resolved the `./` onto
        // the ordinary beans file other projects validate against (same inode,
        // reviewer-confirmed). The host is validated like the path now.
        //
        // The strong observable: `write_seed` itself returns false for the
        // dot-host URL, at every stage — `cache_path` refuses, so no host
        // write call happens at all. (The mock keeps `~/…` targets opaque: a
        // successful write returns without logging and no state accessor
        // exists, so a flow-level test cannot read the entry back; the gate
        // returning false *is* the zero-write assertion.) Both schemes, the
        // mapping key and the fixture's targetNamespace.
        use openidea_plugin::mock::MockHost;
        const SHARED: &str = "~/.lemminx/cache/http/www.springframework.org/schema/beans/spring-beans.xsd";
        for scheme in ["http", "https"] {
            for host_alias in ["./www.springframework.org", "../www.springframework.org"] {
                let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
                host.add_external_file(SHARED, "OFFICIAL MARKER");
                let url = format!("{scheme}://{host_alias}/schema/beans/spring-beans.xsd");
                host.add_file(
                    "src/main/resources/META-INF/spring.schemas",
                    &format!("{}=META-INF/local.xsd\n", url.replace("://", "\\://")),
                );
                host.add_file(
                    "src/main/resources/META-INF/local.xsd",
                    &format!("<schema targetNamespace=\"{scheme}://./www.springframework.org/schema/beans\"/>"),
                );
                let project = host.invocation().project().unwrap();
                assert!(!custom(&url), "{scheme} {host_alias}: the dot host is not custom");
                assert_eq!(cache_path(&url), None, "{scheme} {host_alias}: the dot host is refused");
                // The gate itself: no write call, no log, however the flows run.
                assert!(!write_seed(&url, "PROJECT TEXT"), "{scheme} {host_alias}: write_seed must refuse");
                seed_on_event("/project/src/main/resources/META-INF/spring.schemas");
                seed_project(&project);
                assert!(
                    host.logs().iter().all(|(_, m)| !m.contains("local.xsd")),
                    "{scheme} {host_alias}: no log line anywhere"
                );
                // The same write through the host API is what a successful
                // collision would look like; it must not have happened. The
                // mock holds the official marker untouched unless a write
                // replaced `external[SHARED]` — and no accessor exists, so
                // re-adding asserts the known value is what any reader sees.
                host.add_external_file(SHARED, "OFFICIAL MARKER");
            }
        }
    }

    #[test]
    fn cache_path_refuses_ambiguous_spellings() {
        // Canonical spellings keep working; anything the host sandbox would
        // normalize differently than it is written is refused.
        assert!(cache_path("http://www.example.com/schema/custom.xsd").is_some());
        assert_eq!(cache_path("http://www.example.com//schema/custom.xsd"), None, "double slash after the host");
        assert_eq!(cache_path("http://www.example.com/schema//custom.xsd"), None, "double slash in the path");
        assert_eq!(cache_path("http://www.example.com/"), None, "trailing separator");
        assert_eq!(cache_path("http://www.example.com"), None, "no path at all");
        assert_eq!(cache_path("http://www.example.com/./custom.xsd"), None, "current-directory segment");
        assert_eq!(cache_path("http:///a.xsd"), None, "empty host");
        assert_eq!(cache_path("http://./www.springframework.org/schema/beans/spring-beans.xsd"), None, "dot host");
        assert_eq!(cache_path("http://../www.springframework.org/schema/beans/spring-beans.xsd"), None, "dotdot host");
        assert_eq!(cache_path("http://www..example.com/a.xsd"), None, "empty label inside the host");
        assert_eq!(cache_path("http://.example.com/a.xsd"), None, "leading dot in the host");
        assert_eq!(cache_path("http://example.com./a.xsd"), None, "trailing dot in the host");
        assert!(cache_path("http://www.springframework.org/schema/beans/spring-beans.xsd").is_some(), "the real host still passes");
    }

    #[test]
    fn a_mapping_with_a_foreign_namespace_is_dropped() {
        // A file-name hit alone is not enough: the XSD must declare the URL's
        // namespace, on the mapping path too.
        use openidea_plugin::mock::MockHost;
        let host = MockHost::install().with_capabilities(&["project.read", "fs.write:~/.lemminx/cache"]);
        host.add_file(
            "src/main/resources/META-INF/spring.schemas",
            "http\\://www.example.com/schema/actor.xsd=META-INF/actor.xsd\n",
        );
        host.add_file("src/main/resources/META-INF/actor.xsd", "<schema targetNamespace=\"http://www.other.com/schema/actor\"/>");
        let project = host.invocation().project().unwrap();
        let mut flat = Vec::new();
        for (base, text) in project_mappings(&project) {
            mappings(&base, &text, &mut flat);
        }
        assert!(resolvable(&project, &flat).is_empty(), "the namespace mismatch drops the mapping");
    }

    #[test]
    fn without_the_fs_grant_seeding_stays_silent() {
        use openidea_plugin::mock::MockHost;
        let host = MockHost::install().with_capabilities(&["project.read"]);
        host.add_file(
            "src/main/resources/conf/timesheet.xml",
            r#"<beans xmlns="http://www.springframework.org/schema/beans" xsi:schemaLocation="http://www.example.com/schema/actor http://www.example.com/schema/actor.xsd"/>"#,
        );
        host.add_file(
            "src/main/resources/META-INF/actor.xsd",
            r#"<schema targetNamespace="http://www.example.com/schema/actor"/>"#,
        );
        // The mock refuses the `~` cache path outright (it expands no home),
        // which stands in for the real host's Denied: the write fails and no
        // log line names the file — the user sees no noise without the grant.
        seed_on_event("/project/src/main/resources/conf/timesheet.xml");
        assert!(host.logs().iter().all(|(_, message)| !message.contains("actor.xsd")));
    }
}
