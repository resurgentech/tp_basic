//! `#[role]` registers each role in the binary (telepatch `roles()`), which
//! `run --only` checks names against before any host is contacted. The
//! library's 15 roles are checked in `tp_roles`' companion, and another
//! site's own roles in its repo; here, that no role reads the site's `Vars`.

/// No role reads the site's `Vars` (T176): each takes its own section as an
/// argument, so it is generic over the site's vars type.
#[test]
fn no_role_names_site_vars() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/roles");
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let src = std::fs::read_to_string(&p).unwrap();
        for bad in ["h.vars", "crate::vars::Vars", "crate::vars::{"] {
            for (i, l) in src.lines().enumerate() {
                // Doc and comment lines may name them.
                if l.trim_start().starts_with("//") {
                    continue;
                }
                assert!(
                    !(l.contains(bad)
                        && (bad != "crate::vars::{"
                            || l.contains("Vars,")
                            || l.contains(" Vars}"))),
                    "{}:{}: {l}",
                    p.display(),
                    i + 1
                );
            }
        }
    }
}
