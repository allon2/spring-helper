//! On-demand class location behind a package→directory cache, so a definition
//! call resolves a class the project cache has not read yet. Inspired by
//! mybatis-helper's namespace index: only paths are persisted, every use
//! re-proves them by reading the file, so moved or deleted classes heal.
//!
//! Three lookup layers: the package cache, then the current project (host
//! index: `find_files`, then `search_text`), then the other open projects,
//! nearest first. Misses are cached briefly — but only proven ones — so a
//! search that failed or was cancelled retries on the next call.
use crate::cache::Cache;
use openidea_plugin::{Error, Project, Range, TextMatch, TextQuery, host};
use spring_text::{range, xml};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// One storage file per project: the key of root `R` is
/// `beans.packages.v1:<root>` (the host writes each key to its own file),
/// so projects persist, load and evict independently.
pub(crate) fn packages_key(root: &str) -> String {
    format!("beans.packages.v1:{root}")
}
const CLEAN_KEY: &str = "beans.packages-clean";
/// The clean-exit marker's key, for tests.
#[cfg(test)]
pub(crate) const CLEAN_KEY_FOR_TESTS: &str = "beans.packages-clean";
const MAX_PACKAGES_BYTES: usize = 256 << 10;
/// Roots held in memory at once; the rest are written out and dropped.
const MAX_ROOTS: usize = 8;
const MAX_PACKAGES: usize = 8192;
const MAX_CANDIDATES: u32 = 16;
const MAX_SEARCH_HITS: u32 = 32;
/// Unproven misses retry after this long; proven ones are re-proven by the
/// lookup itself, so they carry no TTL.
const MISS_TTL: Duration = Duration::from_secs(8);
/// Proven package entries written back this often, so a long session (or a
/// crash) loses at most a few.
const SAVE_EVERY: usize = 32;
const MAX_CLASS: usize = 512;
const MAX_PROJECTS: usize = 8;

/// Where a package's sources live; several dirs cover multiple source roots
/// (a generated `target/generated-sources` beside `src/main/java`).
#[derive(Clone, Default)]
struct PackageDirs(BTreeSet<String>);

/// The project's package directories, in memory, with the persisted copy.
#[derive(Default)]
pub(crate) struct Locator {
    packages: BTreeMap<String, BTreeMap<String, PackageDirs>>,
    /// Classes proven absent everywhere, with when: repeated lookups of one
    /// missing class must not re-search every call.
    misses: BTreeMap<(String, String), Instant>,
    /// The root whose packages new entries belong to; set per lookup.
    current_root: Option<String>,
    new_packages: usize,
    /// Files read (and parsed) for one lookup at most, so a class named in a
    /// thousand files costs one read per call, not one read per file.
    parsed: BTreeMap<String, ()>,
    /// The call's deadline, when the caller set one (`document_links` runs
    /// under the host's 500 ms call budget that one slow workspace search
    /// can exhaust): past it the layers decline instead of searching. A
    /// timed-out lookup returns `None` without recording a miss, so the
    /// class retries once the pressure is off.
    deadline: Option<Instant>,
    /// Whether the workspace-declaration searches may run at all. A deadline
    /// only prevents *starting* a slow host call — a cold `workspace.search-text`
    /// alone can cost 500 ms, so the document-links call (whose host budget is a
    /// hard 500 ms) must not start one; definition runs on the navigation
    /// budget (2 s hard) and may. A caller turning this off restores it after.
    allow_search: bool,
}

impl Locator {
    /// Searches on by default: only a caller under a hard budget turns them
    /// off for its own call (and restores the default afterwards).
    pub(crate) fn new() -> Self {
        Self { allow_search: true, ..Default::default() }
    }

    /// Bounds this call's searches to `deadline`; `None` lifts the bound.
    /// Callers without their own deadline (a definition click resolves one
    /// class) leave it unset.
    pub(crate) fn set_deadline(&mut self, deadline: Option<Instant>) {
        self.deadline = deadline;
    }

    /// Forbids (or restores) the workspace searches: for callers whose host
    /// budget a single cold search can exceed.
    pub(crate) fn set_allow_search(&mut self, on: bool) {
        self.allow_search = on;
    }

    /// Whether the call's search budget has run out.
    fn expired(&self) -> bool {
        self.deadline.is_some_and(|at| Instant::now() >= at)
    }

    /// Whether a workspace search may still start in this call.
    fn search_allowed(&self) -> bool {
        self.allow_search && !self.expired()
    }

    /// The persisted copy of one project, lazily: providers stay cheap, and
    /// a session that never leaves the cached files pays nothing. Only the
    /// root being looked at is read; the others load when visited.
    fn ensure_loaded(&mut self, root: &str) {
        if self.packages.contains_key(root) {
            return;
        }
        self.load_root(root);
        // Beyond the memory bound, the least-recently touched root is
        // written to its own file and dropped; it reloads on the next visit.
        while self.packages.len() > MAX_ROOTS {
            let Some(old) = self.packages.keys().next().cloned() else { break };
            if old == root {
                break;
            }
            let json = Self::serialize_root(&self.packages.remove(&old).unwrap_or_default());
            if !json.is_empty() {
                let _ = host::storage::set(&packages_key(&old), &json);
            }
        }
    }

    fn load_root(&mut self, root: &str) {
        let mut parsed = BTreeMap::new();
        if let Ok(Some(json)) = host::storage::get(&packages_key(root)) {
            // After a crash the copy may be stale; entries are re-proven by
            // reading anyway, so trusting it only risks extra lookups. A
            // clean exit marks the copy trustworthy — not required for
            // correctness, but it skips re-searching known-moved packages.
            if matches!(host::storage::get(CLEAN_KEY), Ok(Some(v)) if v == "1")
                && let Ok(value) = serde_json::from_str::<serde_json::Value>(&json)
                && value.get("version").and_then(|v| v.as_u64()) == Some(1)
            {
                let packages = value.get("packages").and_then(|p| p.as_object());
                if let Some(packages) = packages {
                    for (pkg, dirs) in packages {
                        let Some(dirs) = dirs.as_array() else { continue };
                        let dirs: BTreeSet<String> = dirs.iter().filter_map(|d| d.as_str()).map(str::to_owned).collect();
                        if dirs.is_empty() || !valid_package(pkg) || dirs.iter().any(|d| !valid_dir(d, root)) {
                            continue;
                        }
                        parsed.insert(pkg.clone(), PackageDirs(dirs));
                    }
                }
            }
        }
        self.packages.insert(root.to_owned(), parsed);
    }

    /// One root's packages as the per-project storage file's JSON.
    fn serialize_root(packages: &BTreeMap<String, PackageDirs>) -> String {
        let mut out = serde_json::Map::new();
        for (pkg, dirs) in packages.iter() {
            out.insert(pkg.clone(), serde_json::Value::Array(dirs.0.iter().map(|d| serde_json::Value::String(d.clone())).collect()));
        }
        let value = serde_json::json!({"version": 1, "packages": out});
        serde_json::to_string(&value).unwrap_or_default()
    }

    /// Persists the in-memory packages to each root's own file — mybatis-helper's
    /// `save_index`, per project. Called when the user switches projects (see
    /// `on_root_change`) and from `deactivate` on a clean exit (disable,
    /// unload, IDE shutdown) — never after a crash, whose trap ends the
    /// plugin thread without either. Entries are kept as paths only; the next
    /// session re-proves each by reading the class file.
    pub(crate) fn save(&mut self) {
        for root in self.dirty_roots() {
            self.save_root(&root);
        }
    }

    /// The roots to persist: the one being looked at, then any other root
    /// still in memory (evicted ones were written on eviction).
    fn dirty_roots(&self) -> Vec<String> {
        let mut roots: Vec<String> = self.current_root.iter().cloned().collect();
        for root in self.packages.keys() {
            if !roots.contains(root) {
                roots.push(root.clone());
            }
        }
        roots
    }

    fn save_root(&mut self, root: &str) {
        let Some(packages) = self.packages.get(root) else { return };
        if packages.is_empty() {
            // Nothing worth keeping: drop any older copy (mybatis-helper's
            // `save_index` does the same for an empty index).
            let _ = host::storage::delete(&packages_key(root));
            return;
        }
        let json = Self::serialize_root(packages);
        if json.len() <= MAX_PACKAGES_BYTES {
            let _ = host::storage::set(&packages_key(root), &json);
            self.new_packages = 0;
        } else {
            // Over the per-file bound the older half of the packages is
            // dropped rather than written: a few lost entries only cost
            // their next lookup a fresh search.
            let half: BTreeMap<String, PackageDirs> = packages
                .iter()
                .skip(packages.len() / 2)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let json = Self::serialize_root(&half);
            if json.len() <= MAX_PACKAGES_BYTES {
                let _ = host::storage::set(&packages_key(root), &json);
            }
            self.new_packages = 0;
        }
    }

    /// The user switched projects (or a project closed): persist the root
    /// left behind into its own file, as mybatis-helper's `on_file_opened`
    /// does, so each project's entries survive.
    pub(crate) fn on_root_change(&mut self) {
        self.save();
        let _ = host::storage::set(CLEAN_KEY, "1");
    }

    #[cfg(test)]
    pub(crate) fn clear_packages(&mut self, root: &str) {
        self.packages.insert(root.to_owned(), BTreeMap::new());
    }

    /// The clean-exit write: persist everything, then mark the stored copies
    /// trustworthy for the next start (mybatis-helper's `deactivate`). The
    /// marker is *not* consumed on load: it says the stored copy is complete
    /// as of its last write, which stays true across restarts (the next
    /// write replaces both). A crash before the first write of a session
    /// leaves no marker, so the next start discards the copies. Entries are
    /// re-proven by reading, so a copy that is a little stale only costs a
    /// re-read, never a wrong jump.
    pub(crate) fn deactivate(&mut self) {
        self.save();
        let _ = host::storage::set(CLEAN_KEY, "1");
    }

    /// The file of `class` (a qualified name), through the three layers. The
    /// found file has already been parsed into `cache`, so the caller reads
    /// its types from `cache.files()` directly.
    pub(crate) fn class_path(&mut self, cache: &mut Cache, project: &Project, class: &str) -> Option<String> {
        if class.is_empty() || class.len() > MAX_CLASS {
            return None;
        }
        let Ok(root) = project.root() else { return None };
        if root.is_empty() {
            return None;
        }
        self.ensure_loaded(&root);
        self.current_root = Some(root.clone());
        self.parsed.clear();
        // The project cache is layer 0: a file already read answers without I/O.
        if let Some(found) = typed_in(cache, class) {
            return Some(found);
        }
        let key = (root.clone(), class.to_owned());
        if self.misses.get(&key).is_some_and(|at| at.elapsed() < MISS_TTL) {
            return None;
        }
        let simple = simple_name(class);
        let found = self.from_packages(cache, project, &root, class, &simple)
            .or_else(|| self.from_project(cache, project, class, &simple))
            .or_else(|| self.from_other_projects(cache, &root, class, &simple));
        match found {
            Some(path) => {
                self.misses.remove(&key);
                Some(path)
            }
            // Out of budget, not proven absent: no miss recorded, so the
            // class resolves on a later call once the search pressure is off.
            None if self.expired() => None,
            None => {
                self.misses.insert(key, Instant::now());
                None
            }
        }
    }

    /// Layer 1: the package cache. A hit needs one read: `{dir}/{Simple}.java`.
    fn from_packages(&mut self, cache: &mut Cache, project: &Project, root: &str, class: &str, simple: &str) -> Option<String> {
        let package = package_of(class)?;
        // Cloned out: the entry is re-proved and possibly rewritten below,
        // and the loop reads files through `self` meanwhile.
        let dirs: Vec<String> = self.packages.get(root)?.get(&package)?.0.iter().cloned().collect();
        self.current_root = Some(root.to_owned());
        let mut stale: Vec<String> = Vec::new();
        let mut found = None;
        for dir in &dirs {
            let path = format!("{dir}/{simple}.java");
            match self.read_class(cache, project, &path, class) {
                Ok(true) => {
                    found = Some(path);
                    break;
                }
                Ok(false) => {}
                Err(Error::NotFound(_)) => stale.push(path),
                Err(_) => {}
            }
        }
        if !stale.is_empty() && !self.expired() {
            // The package moved or the class was renamed: re-prove the whole
            // entry, not just the one path that 404'd. Skipped past the
            // deadline — the un-proven entry stays, and the next lookup
            // re-proves it when the pressure is off.
            let proven: BTreeSet<String> = dirs
                .iter()
                .filter(|dir| project.read_file(&format!("{dir}/{simple}.java")).is_ok())
                .cloned()
                .collect();
            if proven.is_empty() {
                if let Some(packages) = self.packages.get_mut(root) {
                    packages.remove(&package);
                }
            } else {
                if let Some(packages) = self.packages.get_mut(root) {
                    packages.insert(package.clone(), PackageDirs(proven));
                }
            }
            self.new_packages += 1;
        }
        if found.is_some() {
            self.note_used();
        }
        if found.is_none() && self.expired() {
            return None;
        }
        found.or_else(|| self.from_project(cache, project, class, simple))
    }

    /// Layer 2: the current project, through the host's index: file names
    /// first (`find_files`), then a class-declaration search for the classes
    /// whose file name does not match (Kotlin, several top-level types).
    fn from_project(&mut self, cache: &mut Cache, project: &Project, class: &str, simple: &str) -> Option<String> {
        if self.expired() {
            return None;
        }
        let named = project
            .find_files(&format!("**/{simple}.java"), MAX_CANDIDATES)
            .unwrap_or_default();
        let mut proven_miss = named.len() < MAX_CANDIDATES as usize;
        for path in &named {
            match self.read_class(cache, project, path, class) {
                Ok(true) => {
                    self.note_found(class, path);
                    return Some(path.clone());
                }
                Ok(false) => {}
                Err(Error::NotFound(_)) => {}
                // A read that failed for another reason leaves the answer uncertain.
                Err(_) => proven_miss = false,
            }
        }
        if !proven_miss {
            return None;
        }
        // The declaration search scans the project's sources: on a large
        // tree it is the single slowest host call a lookup makes — a cold
        // one alone can run 500 ms, beyond some callers' whole budget.
        if !self.search_allowed() {
            return None;
        }
        let mut query = TextQuery::default();
        query.pattern = format!(r"class {simple}[<({{;[:space:]]");
        query.regex = true;
        query.case_sensitive = true;
        query.include = vec!["**/*.java".into(), "**/*.kt".into()];
        let Ok(search) = project.search_text(&query, MAX_SEARCH_HITS) else { return None };
        if search.limit_hit {
            return None;
        }
        let mut paths: Vec<String> = search.matches.iter().map(|m| m.location.path.clone()).collect();
        paths.sort();
        paths.dedup();
        for path in &paths {
            match self.read_class(cache, project, path, class) {
                Ok(true) => {
                    self.note_found(class, path);
                    return Some(path.clone());
                }
                Ok(false) => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Layer 3: the other open projects, nearest first — a workspace group's
    /// modules share the caller's path prefix. Reads go through each project
    /// of its own (the workspace group lets them read each other); the first
    /// project holding the class wins, and its package is recorded under the
    /// caller's root.
    fn from_other_projects(&mut self, cache: &mut Cache, root: &str, class: &str, simple: &str) -> Option<String> {
        // Per project a `find_files` plus reads; searches inside would multiply
        // that. Under a no-search caller (or a deadline) the layer is skipped.
        if !self.search_allowed() {
            return None;
        }
        let mut others: Vec<Project> = host::projects().unwrap_or_default();
        others.retain(|other| other.root().ok().is_some_and(|other_root| !other_root.is_empty() && other_root != root));
        others.truncate(MAX_PROJECTS);
        others.sort_by_key(|other| std::cmp::Reverse(other.root().ok().map(|r| common_prefix_len(root, &r)).unwrap_or(0)));
        for other in others {
            if self.expired() {
                return None;
            }
            if let Some(found) = self.from_project(cache, &other, class, simple) {
                return Some(found);
            }
        }
        None
    }

    /// Reads the class file, parses it into the project cache and answers
    /// whether the class is in it. The parse joins the cache, so the graph,
    /// checks and every other consumer see the file too.
    fn read_class(&mut self, cache: &mut Cache, project: &Project, path: &str, class: &str) -> Result<bool, Error> {
        // A read plus parse is the costliest per-file work a lookup does;
        // past the deadline no further ones start (a `find_files` batch can
        // name 16 candidates, each worth a read).
        if self.expired() {
            return Err(Error::NotFound(path.to_owned()));
        }
        if self.parsed.insert(path.to_owned(), ()).is_some() {
            // Already parsed this call: answer from the cache.
            return Ok(typed_in(cache, class).is_some());
        }
        if !path.ends_with(".java") && !path.ends_with(".kt") {
            return Ok(false);
        }
        let text = project.read_file(path)?;
        cache.update(path, &text);
        Ok(typed_in(cache, class).is_some())
    }

    /// Records the package of a class found by search, derived from its path:
    /// the fqn's tail segments matched right-to-left against the path.
    fn note_found(&mut self, class: &str, path: &str) {
        let Some(package) = package_of(class) else { return };
        let Some(dir) = package_dir(path, class) else { return };
        self.note_dir(&package, dir);
    }

    /// The package entry just used: past the save interval, write the
    /// in-memory tables so a crash loses little. These mid-session writes
    /// leave the clean marker alone (mybatis-helper saves only on a switch
    /// and at deactivate) — an unmarked copy is simply not trusted at load,
    /// and the re-prove-by-reading semantics make that harmless.
    fn note_used(&mut self) {
        if self.new_packages >= SAVE_EVERY {
            self.save();
        }
    }

    fn note_dir(&mut self, package: &str, dir: String) {
        let root = self.current_root.clone().unwrap_or_default();
        if root.is_empty() {
            return;
        }
        let packages = self.packages.entry(root).or_default();
        if packages.len() >= MAX_PACKAGES {
            // Drop the alphabetically first entry rather than grow without
            // bound; a dropped one only costs its next lookup a search.
            if let Some(old) = packages.keys().next().cloned() {
                packages.remove(&old);
            }
        }
        let entry = packages.entry(package.to_owned()).or_default();
        if entry.0.insert(dir) {
            self.new_packages += 1;
            self.note_used();
        }
    }

    /// The qualified name of `bean`'s type in `path`, as found earlier. The
    /// annotation match already proved the file declares the bean, so the
    /// type's simple name equal to the bean (the default naming) wins, then
    /// the case-folded match (`@Service("mailSender")` on `MailSender`),
    /// then the file's only type.
    pub(crate) fn cached_type(&mut self, cache: &mut Cache, path: &str, bean: &str) -> Option<String> {
        let model = cache.files().get(path)?;
        fn simple_of(t: &crate::model::TypeInfo) -> &str {
            t.qualified.rsplit(['.', '$']).next().unwrap_or(&t.qualified)
        }
        if let Some(t) = model.types.iter().find(|t| simple_of(t) == bean || t.qualified == bean) {
            return Some(t.qualified.clone());
        }
        if let Some(t) = model.types.iter().find(|t| simple_of(t).eq_ignore_ascii_case(bean)) {
            return Some(t.qualified.clone());
        }
        if model.types.len() == 1 {
            return Some(model.types[0].qualified.clone());
        }
        None
    }

    /// Where the bean named `bean` is declared: the `<bean id>` in any beans
    /// XML of the project (the answer is the declaration's own range), else a
    /// stereotype annotation naming it in Java/Kotlin (the answer is the
    /// class file, whose type range the caller reads from the cache). Two
    /// bounded, exact searches — no heuristic class-name derivation.
    pub(crate) fn bean_path(&mut self, cache: &mut Cache, project: &Project, bean: &str) -> BeanSite {
        if bean.is_empty() || bean.len() > MAX_CLASS || !bean.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '.') {
            return BeanSite::None;
        }
        let Ok(root) = project.root() else { return BeanSite::None };
        if root.is_empty() {
            return BeanSite::None;
        }
        self.current_root = Some(root.clone());
        self.parsed.clear();
        if self.expired() {
            return BeanSite::None;
        }
        // Layer 0: the XML declaration, from the files the cache has read.
        for (path, model) in cache.files().iter() {
            if let Some(b) = model.beans.iter().find(|b| b.name == bean) {
                return BeanSite::Xml(path.clone(), b.range);
            }
        }
        if self.misses.contains_key(&(root.clone(), bean.to_owned())) {
            return BeanSite::None;
        }
        // Layer 1: the project's XMLs name the bean's declaration; the same
        // element's class attribute names the class (often beside the actor
        // element itself). One search answers both.
        if !self.search_allowed() {
            return BeanSite::None;
        }
        let mut query = TextQuery::default();
        query.pattern = format!(r#"<bean[^>]*\bid=["']{bean}["']"#);
        query.regex = true;
        query.case_sensitive = true;
        query.include = vec!["**/*.xml".into()];
        let xml_hit = project.search_text(&query, MAX_SEARCH_HITS).ok().filter(|s| !s.limit_hit);
        let mut declared_class: Option<String> = None;
        let mut xml_sites: Vec<(String, Range)> = Vec::new();
        if let Some(search) = &xml_hit {
            for m in &search.matches {
                if self.expired() {
                    break;
                }
                let (path, found, class) = xml_bean_declaration(project, m, bean);
                if let Some(class) = class {
                    declared_class.get_or_insert(class);
                }
                xml_sites.push((path, found));
            }
        }
        // An XML bean with a class: resolve the class through the locator and
        // answer the XML element itself.
        if let Some(class) = &declared_class {
            let simple = class.rsplit(['.', '$']).next().unwrap_or(class);
            if let Some(path) = self.from_project(cache, project, class, simple) {
                self.note_found(class, &path);
                self.misses.remove(&(root, bean.to_owned()));
                if let Some((xp, xr)) = xml_sites.into_iter().find(|(p, _)| cached_bean_range(cache, p, bean)) {
                    return BeanSite::Xml(xp, xr);
                }
                return BeanSite::Class(path);
            }
        }
        if let Some((path, found)) = xml_sites.into_iter().find(|(p, _)| cached_bean_range(cache, p, bean)) {
            self.misses.remove(&(root, bean.to_owned()));
            return BeanSite::Xml(path, found);
        }
        // Layer 2: a stereotype annotation naming the bean (`@Component("x")`,
        // also `@Bean(name = "x")`); the class file itself is the answer.
        if !self.search_allowed() {
            return BeanSite::None;
        }
        let mut query = TextQuery::default();
        query.pattern = format!(r#"@(Component|Service|Repository|Controller|Bean)\s*\(\s*(name\s*=\s*)?["']{bean}["']"#);
        query.regex = true;
        query.case_sensitive = true;
        query.include = vec!["**/*.java".into(), "**/*.kt".into()];
        if let Ok(search) = project.search_text(&query, MAX_SEARCH_HITS)
            && !search.limit_hit
        {
            let mut paths: Vec<String> = search.matches.iter().map(|m| m.location.path.clone()).collect();
            paths.sort();
            paths.dedup();
            for path in &paths {
                if let Ok(true) = self.read_any(cache, project, path) {
                    self.misses.remove(&(root, bean.to_owned()));
                    return BeanSite::Class(path.clone());
                }
            }
        }
        if self.expired() {
            // Out of budget, not proven absent: no miss recorded.
            return BeanSite::None;
        }
        self.misses.insert((root, bean.to_owned()), Instant::now());
        BeanSite::None
    }

    /// Reads a Java or Kotlin source (no extension filter beyond the path:
    /// the annotation search only returns sources).
    fn read_any(&mut self, cache: &mut Cache, project: &Project, path: &str) -> Result<bool, Error> {
        if self.expired() {
            return Err(Error::NotFound(path.to_owned()));
        }
        if self.parsed.insert(path.to_owned(), ()).is_some() {
            return Ok(cache.files().contains_key(path));
        }
        if !path.ends_with(".java") && !path.ends_with(".kt") {
            return Ok(false);
        }
        let text = project.read_file(path)?;
        cache.update(path, &text);
        Ok(true)
    }
}

/// Where a bean name was found.
pub(crate) enum BeanSite {
    /// A `<bean id>` declaration: path and the element's own range.
    Xml(String, Range),
    /// A stereotype-annotated class: the file declaring it.
    Class(String),
    None,
}

/// The declaration range of the `<bean id="bean">` at a search match, from
/// the cached parse of the file (re-parsed by `read_xml` when stale). The
/// element's class attribute comes back too, when present.
fn xml_bean_declaration(project: &Project, m: &TextMatch, bean: &str) -> (String, Range, Option<String>) {
    let path = m.location.path.clone();
    let text = project.read_file(&path).unwrap_or_else(|_| m.line.clone());
    let els = xml::elements(&text);
    for e in &els {
        let id = e.attrs.iter().find(|a| a.name == "id").map(|a| a.value.as_str());
        if id == Some(bean) && e.local() == "bean" {
            let class = e.attrs.iter().find(|a| a.name == "class").map(|a| a.value.clone());
            return (path, range(&text, e.start, e.tag_end), class);
        }
    }
    (path, m.location.range, None)
}

/// Whether the cache's parse of `path` declares the bean, for site selection.
fn cached_bean_range(cache: &Cache, path: &str, bean: &str) -> bool {
    cache.files().get(path).is_some_and(|m| m.beans.iter().any(|b| b.name == bean))
}

/// The cached file declaring `class`, if the cache has read it.
fn typed_in(cache: &Cache, class: &str) -> Option<String> {
    cache
        .files()
        .iter()
        .find(|(_, m)| m.types.iter().any(|t| t.qualified == class))
        .map(|(p, _)| p.clone())
}

/// `com.a.b.C.D` → `C` (the outer type's file name); `com.a.b.C` → `C`.
/// A capitalized segment before the last one marks a nested type, whose
/// file is the outer class's (`definition` hands the `$` in as a `.`).
pub(crate) fn simple_name(class: &str) -> &str {
    let mut parts: Vec<&str> = class.split('.').collect();
    if parts.len() >= 2 {
        let outer = parts[parts.len() - 2];
        if outer.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            parts.pop();
        }
    }
    parts.last().copied().unwrap_or(class)
}

/// The package segments of a class fqn: every segment up to the first
/// capitalized one (`com.a.b.C.D` → `com.a.b`; `com.a.b.C` → `com.a.b`).
/// Ambiguous for a package with capitalized segments — rare, and the cache
/// only keys candidate dirs, which the read re-proves.
fn package_of(class: &str) -> Option<String> {
    let mut pkg = Vec::new();
    for part in class.split('.') {
        if part.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            break;
        }
        pkg.push(part);
    }
    (!pkg.is_empty()).then(|| pkg.join("."))
}

/// The directory of a class found by search: the path minus the source root
/// prefix and the file name, derived by matching the package segments
/// right-to-left (`…/com/a/b/C.java` with `com.a.b.C` → `…/com/a/b`).
fn package_dir(path: &str, class: &str) -> Option<String> {
    let file = path.rsplit('/').next()?;
    if !file.ends_with(".java") && !file.ends_with(".kt") {
        return None;
    }
    let without_file = &path[..path.len() - file.len() - 1];
    let package = package_of(class)?;
    let tail = package.replace('.', "/");
    let dir = without_file.strip_suffix(&tail)?;
    Some(dir.trim_end_matches('/').to_owned() + "/" + &tail)
}

fn valid_package(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= MAX_CLASS
        && pkg.split('.').all(|part| {
            !part.is_empty()
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
                && !part.chars().next().is_some_and(|c| c.is_ascii_digit())
        })
}

fn valid_dir(dir: &str, root: &str) -> bool {
    dir.starts_with(root)
        && !dir.contains('\\')
        && !dir.split('/').any(|part| part == "." || part == "..")
        && dir.len() <= 4096
}

fn common_prefix_len(a: &str, b: &str) -> usize {
    a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count()
}
