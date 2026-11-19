//! `#[role]` registers each role in the binary (telepatch `roles()`), which
//! `run --only` checks names against before any host is contacted.

#[test]
fn roles_holds_dev_common() {
    // Referencing the library keeps its roles linked into this test binary.
    let _ = tp_basic::roles::dev_common::dev_common::<tp_basic::vars::Vars>;
    assert!(telepatch::roles().contains(&"dev_common"));
}

#[test]
fn roles_holds_root_user() {
    let _ = tp_basic::roles::root_user::root_user::<tp_basic::vars::Vars>;
    assert!(telepatch::roles().contains(&"root_user"));
}

#[test]
fn roles_holds_hashicorp_packer() {
    let _ = tp_basic::roles::hashicorp_packer::hashicorp_packer::<tp_basic::vars::Vars>;
    assert!(telepatch::roles().contains(&"hashicorp_packer"));
}

#[test]
fn roles_holds_h11ssl_reboot_fix() {
    let _ = tp_basic::roles::h11ssl_reboot_fix::h11ssl_reboot_fix::<tp_basic::vars::Vars>;
    assert!(telepatch::roles().contains(&"h11ssl_reboot_fix"));
}

#[test]
fn roles_holds_cuda() {
    let _ = tp_basic::roles::cuda::cuda::<tp_basic::vars::Vars>;
    assert!(telepatch::roles().contains(&"cuda"));
}

/// Every role the `labtwo` playbook calls (`run --only` names them).
#[test]
fn roles_holds_every_labtwo_role() {
    let _ = tp_basic::playbooks::labtwo::labtwo_entry;
    for r in [
        "maasfix",
        "h11ssl_reboot_fix",
        "admin_users",
        "root_user",
        "dev_common",
        "src_repos",
        "kernel_build",
        "docker",
        "vm_server",
        "hashicorp_packer",
        "rust_build",
        "tmux",
        "systemd_time",
        "cuda",
    ] {
        assert!(telepatch::roles().contains(&r), "{r}");
    }
    assert!(!telepatch::roles().contains(&"zsh"));
}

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
