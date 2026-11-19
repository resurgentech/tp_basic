//! Plan snapshots for the container playbooks and `dev_desktop` on all 13 images.

use tp_basic::{playbooks, vars::Vars};

const DISTROS: [&str; 13] = [
    "debian12",
    "debian13",
    "ubuntu2404",
    "ubuntu2604",
    "fedora43",
    "fedora44",
    "rockylinux9",
    "rockylinux10",
    "almalinux9",
    "almalinux10",
    "amazonlinux2023",
    "arch",
    "omarchy",
];

fn plan(name: &str, distro: &str) -> String {
    let pbs = playbooks();
    let pb = pbs
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no playbook {name}"));
    telepatch::testing::plan_for_playbook(distro, pb, None)
}

#[test]
fn dev_base_plans() {
    for d in DISTROS {
        let text = plan("container/dev_base", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("dev_base__{d}"), text);
        });
    }
}

#[test]
fn rust_build_plans() {
    for d in DISTROS {
        let text = plan("container/rust", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("rust_build__{d}"), text);
        });
    }
}

/// The old repair and update branches read `bin_exists("cargo")` and
/// `bin_version("rustc")` per user. The `Rustup` and `Cargo` sources probe
/// on the host instead, so the plan has no fact reads and no `sh` op in the
/// per-user block, whatever state the host is in.
#[test]
fn rust_build_per_user_block_reads_no_facts() {
    let text = plan("container/rust", "ubuntu2404");
    assert!(text.contains("blocking reads: 0"), "{text}");
    assert!(text.contains("pkg[rustup] as login:root"), "{text}");
    assert!(text.contains("pkg[cargo] as login:root"), "{text}");
    let role = &text[text.find("role rust_build").expect("role rust_build")..];
    assert!(!role.contains("  sh as "), "{role}");
}

#[test]
fn kernel_build_plans() {
    for d in DISTROS {
        let text = plan("container/kernel_build", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("kernel_build__{d}"), text);
        });
    }
}

#[test]
fn latest_kernel_build_plans() {
    for d in DISTROS {
        let text = plan("container/latest_kernel_build", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("latest_kernel_build__{d}"), text);
        });
    }
}

/// `rust_build` installs `stable` (latest, with a target) and `rust_kernel`
/// adds `rust-src` to it: one `pkg[rustup]` op per user and toolchain on
/// every distro, carrying the component.
#[test]
fn latest_kernel_build_has_one_rustup_op_per_toolchain() {
    for d in DISTROS {
        let text = plan("container/latest_kernel_build", d);
        let mut seen: Vec<(String, String)> = Vec::new();
        for line in text.lines().filter(|l| l.contains(" pkg[rustup] as ")) {
            let post = &line[line
                .find(" post [")
                .unwrap_or_else(|| panic!("{d}: {line}"))..];
            // The toolchain's own key: `pkg:rustup:<user>:<tc>=Installed`.
            let tc_key = post
                .split(['[', ',', ']'])
                .map(str::trim)
                .find(|k| k.starts_with("pkg:rustup:") && !k.contains('/'))
                .unwrap_or_else(|| panic!("{d}: no toolchain key in {line}"));
            let tc_key = tc_key.trim_end_matches("=Installed");
            let mut parts = tc_key.trim_start_matches("pkg:rustup:").splitn(2, ':');
            let user = parts.next().unwrap().to_string();
            let tc = parts.next().unwrap().to_string();
            assert!(
                post.contains(&format!("{tc_key}/component/rust-src=Installed")),
                "{d}: {line}"
            );
            assert!(
                !seen.contains(&(user.clone(), tc.clone())),
                "{d}: a second pkg[rustup] op for {user} {tc}:\n{text}"
            );
            seen.push((user, tc));
        }
        assert!(!seen.is_empty(), "{d}: no pkg[rustup] op\n{text}");
    }
}

/// `vars/desktop.toml`, as `tp-basic run dev_desktop --vars vars/desktop.toml`
/// loads it (the same layering); `Vars::default()` would plan for `root` only.
fn desktop_vars() -> Vars {
    telepatch::vars::load_file(Some(std::path::Path::new("vars/desktop.toml")), "").unwrap()
}

fn desktop_plan_of(name: &str, distro: &str) -> String {
    let pbs = playbooks();
    let pb = pbs
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no playbook {name}"));
    telepatch::testing::plan_for(distro, pb, desktop_vars())
}

fn desktop_plan(distro: &str) -> String {
    desktop_plan_of("dev_desktop", distro)
}

/// The text of one `role <name>` section, up to the next `role ` line.
fn role_section(text: &str, name: &str) -> String {
    let from = text
        .find(&format!("role {name}"))
        .unwrap_or_else(|| panic!("no role {name} in {text}"));
    let rest = &text[from + 5..];
    let to = rest.find("\nrole ").map_or(text.len(), |i| from + 5 + i);
    text[from..to].to_string()
}

#[test]
fn dev_desktop_kept_plans() {
    for d in DISTROS {
        let text = desktop_plan_of("dev_desktop_kept", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("dev_desktop_kept__{d}"), text);
        });
    }
}

#[test]
fn desktop_services_plans() {
    for d in DISTROS {
        let text = desktop_plan_of("desktop_services", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("desktop_services__{d}"), text);
        });
    }
}

/// `desktop_services` is a pkg op for `curl` and `ca-certificates` (the
/// `repo` op's precondition), then exactly `docker` and `vm_server`.
#[test]
fn desktop_services_is_docker_and_vm_server() {
    for d in DISTROS {
        let text = desktop_plan_of("desktop_services", d);
        let roles: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("role "))
            .collect();
        // the pkg op runs outside any role
        assert_eq!(roles.len(), 3, "{d}: {roles:?}");
        assert_eq!(roles[0], "(none)", "{d}: {roles:?}");
        let roles = &roles[1..];
        assert!(
            roles[0].starts_with("docker") && roles[1].starts_with("vm_server"),
            "{d}: {roles:?}"
        );
        let head = &text[..text.find("role docker").unwrap()];
        assert!(
            head.contains("curl") && head.contains("ca-certificates"),
            "{d}: {head}"
        );
    }
}

/// `node` runs after `docker`, which runs after `dev_common`. The mise op of
/// `node` writes `*`, so it cannot hoist over docker's group and user ops
/// into the `just` op of `dev_common`: each keeps its own mise transaction
/// (`just` in `dev_common`, `node` in `role node`), in YAML order. (Before
/// `docker` was ported the two merged.)
#[test]
fn dev_desktop_node_and_tmux_focus() {
    for d in DISTROS {
        let text = desktop_plan(d);
        let common = role_section(&text, "dev_common");
        assert!(
            common.contains("pkg:mise:root:just=Installed"),
            "{d}: {common}"
        );
        assert!(!common.contains("pkg:mise:root:node"), "{d}: {common}");
        assert!(common.contains("tp_want=('just')"), "{d}: {common}");
        let node = role_section(&text, "node");
        assert!(node.contains("pkg:mise:root:node=Installed"), "{d}: {node}");
        assert!(node.contains("tp_want=('node')"), "{d}: {node}");
        let at = |r: &str| {
            text.find(&format!("role {r}"))
                .unwrap_or_else(|| panic!("no role {r}"))
        };
        assert!(
            at("dev_common") < at("docker")
                && at("docker") < at("node")
                && at("node") < at("rust_build")
                && at("rust_build") < at("tmux"),
            "{d}"
        );
    }
}

/// The kept set is exactly `admin_users` and `tmux`.
#[test]
fn dev_desktop_kept_is_admin_users_and_tmux() {
    for d in DISTROS {
        let text = desktop_plan_of("dev_desktop_kept", d);
        let roles: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("role "))
            .collect();
        assert_eq!(roles.len(), 2, "{d}: {roles:?}");
        assert!(
            roles[0].starts_with("admin_users") && roles[1].starts_with("tmux"),
            "{d}: {roles:?}"
        );
    }
}

#[test]
fn dev_desktop_plans() {
    for d in DISTROS {
        let text = desktop_plan(d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("dev_desktop__{d}"), text);
        });
    }
}

/// `golang` sits after `node` and before `rust_build`; `dev_desktop_kept`
/// has none of it. (The role's own plan is in `tp_roles`' companion.)
#[test]
fn dev_desktop_golang_sits_between_node_and_rust_build() {
    let text = desktop_plan("ubuntu2404");
    let at = |r: &str| {
        text.find(&format!("role {r}"))
            .unwrap_or_else(|| panic!("no role {r}"))
    };
    assert!(
        at("node") < at("golang") && at("golang") < at("rust_build"),
        "{text}"
    );
    let kept = desktop_plan_of("dev_desktop_kept", "ubuntu2404");
    assert!(!kept.contains("golang"), "{kept}");
}

/// `vm_server` runs after `docker` and before `node`; `dev_desktop_kept`
/// has none of it.
#[test]
fn vm_server_sits_between_docker_and_node() {
    for d in DISTROS {
        let text = desktop_plan(d);
        let at = |r: &str| {
            text.find(&format!("role {r}"))
                .unwrap_or_else(|| panic!("{d}: no role {r}"))
        };
        assert!(
            at("docker") < at("vm_server") && at("vm_server") < at("node"),
            "{d}"
        );
        assert!(
            !desktop_plan_of("dev_desktop_kept", d).contains("vm_server"),
            "{d}"
        );
    }
}

/// `services_vm` (test-only, see `playbooks/desktop.rs`): the plan holds a
/// unit op and a drop-in for `tp-probe.service`, a state op (enabled and
/// started) with a guarded restart, a disabled and stopped unit, a masked
/// one, a file and a guarded reload.
#[test]
fn services_vm_plan_has_every_state() {
    for d in DISTROS {
        let text = plan("services_vm", d);
        // one op line per op: `  #<id> <kind> as ... writes [..] [when ..] post ..`
        let ops: Vec<&str> = text.lines().filter(|l| l.starts_with("  #")).collect();
        let n = |pred: &dyn Fn(&str) -> bool| ops.iter().filter(|l| pred(l)).count();
        let has = |what: &str, c: usize| assert_eq!(c, 1, "{d}: {what}:\n{}", ops.join("\n"));
        has(
            "unit op for tp-probe.service",
            n(&|l| {
                l.contains(" unit ") && l.contains("file:/etc/systemd/system/tp-probe.service,")
            }),
        );
        has(
            "drop-in on tp-probe.service",
            n(&|l| l.contains(" unit ") && l.contains("tp-probe.service.d/override.conf")),
        );
        has(
            "unit op for tp-probe-off.service",
            n(&|l| {
                l.contains(" unit ") && l.contains("file:/etc/systemd/system/tp-probe-off.service")
            }),
        );
        has(
            "file op",
            n(&|l| l.contains(" file ") && l.contains("file:/etc/tp-probe.conf")),
        );
        // svc ops of tp-probe.service: the state op (no guard), the restart
        // guarded on the unit op (#0), the reload guarded on the file op
        let probe: Vec<&&str> = ops
            .iter()
            .filter(|l| l.contains(" svc ") && l.contains("svc:tp-probe.service]"))
            .collect();
        assert_eq!(probe.len(), 3, "{d}: {probe:?}");
        assert!(
            !probe[0].contains(" when "),
            "{d}: state op is unguarded: {}",
            probe[0]
        );
        assert!(
            probe[1].contains("when changed(#0)"),
            "{d}: restart: {}",
            probe[1]
        );
        assert!(
            probe[2].contains("when changed(#2)"),
            "{d}: reload: {}",
            probe[2]
        );
        has(
            "svc tp-probe-off.service",
            n(&|l| l.contains(" svc ") && l.contains("svc:tp-probe-off.service]")),
        );
        has(
            "svc tp-probe-masked.service",
            n(&|l| l.contains(" svc ") && l.contains("svc:tp-probe-masked.service]")),
        );
        // what the scripts do: enable+start, restart, reload, disable+stop, mask
        assert!(text.contains("systemctl restart -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl reload -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl enable -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl start -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl disable -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl stop -- \"$tp_u\""), "{d}");
        assert!(text.contains("systemctl mask -- \"$tp_u\""), "{d}");
    }
}

#[test]
fn services_vm_plans() {
    for d in DISTROS {
        let text = plan("services_vm", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("services_vm__{d}"), text);
        });
    }
}

/// The unit's `Description=` is the one var of `services_vm`; the VM script
/// changes it between runs 2 and 3, so the unit file is the only thing that
/// differs: the plan of `vars/services_vm.toml` equals the default's, and a
/// different description changes the plan's unit op only.
#[test]
fn services_vm_description_var_is_the_units_content() {
    let pbs = playbooks();
    let pb = pbs.iter().find(|p| p.name == "services_vm").unwrap();
    let file = std::path::Path::new("vars/services_vm.toml");
    // the shipped file is what the playbook defaults to
    let from_file: Vars = telepatch::vars::load_file_for(pb, Some(file)).unwrap();
    assert_eq!(from_file, telepatch::vars::load_file_for(pb, None).unwrap());
    let a = telepatch::testing::plan_for_playbook("ubuntu2404", pb, Some(file));
    assert_eq!(
        a,
        telepatch::testing::plan_for_playbook("ubuntu2404", pb, None)
    );
    let mut other: Vars = telepatch::vars::load_file_for(pb, None).unwrap();
    other.services_vm.probe_description = "changed".into();
    let b = telepatch::testing::plan_for("ubuntu2404", pb, other);
    assert_ne!(a, b);
}

/// `reboot_vm` (test-only, see `playbooks/reboot.rs`): the marked file op,
/// the reboot barrier, then the file op after it.
#[test]
fn reboot_vm_plan_has_mark_barrier_and_after_op() {
    for d in DISTROS {
        let text = plan("reboot_vm", d);
        let lines: Vec<&str> = text.lines().collect();
        let at = |pred: &dyn Fn(&str) -> bool, what: &str| {
            let v: Vec<usize> = (0..lines.len()).filter(|&i| pred(lines[i])).collect();
            assert_eq!(v.len(), 1, "{d}: {what}:\n{text}");
            v[0]
        };
        let marked = at(
            &|l| l.starts_with("  #") && l.contains("file:/etc/tp-reboot-marked"),
            "marked file op",
        );
        assert!(
            lines[marked].contains("needs_reboot"),
            "{d}: {}",
            lines[marked]
        );
        let barrier = at(&|l| l.contains("reboot if pending"), "barrier line");
        let after = at(
            &|l| l.starts_with("  #") && l.contains("file:/etc/tp-reboot-after"),
            "after op",
        );
        assert!(
            !lines[after].contains("needs_reboot"),
            "{d}: {}",
            lines[after]
        );
        assert!(marked < barrier && barrier < after, "{d}: order\n{text}");
    }
}

#[test]
fn reboot_vm_plans() {
    for d in DISTROS {
        let text = plan("reboot_vm", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("reboot_vm__{d}"), text);
        });
    }
}

/// `reboot_vm_clean` (test-only, see `playbooks/reboot.rs`): exactly two
/// ops, each removing one of `reboot_vm`'s two files, in the order
/// `reboot_vm` writes them; nothing marks a reboot and there is no barrier.
#[test]
fn reboot_vm_clean_plan_removes_both_files_and_marks_nothing() {
    for d in DISTROS {
        let text = plan("reboot_vm_clean", d);
        let ops: Vec<&str> = text.lines().filter(|l| l.starts_with("  #")).collect();
        assert_eq!(ops.len(), 2, "{d}: two ops\n{text}");
        for (op, p) in ops
            .iter()
            .zip(["/etc/tp-reboot-marked", "/etc/tp-reboot-after"])
        {
            assert!(
                op.contains(&format!("writes [file:{p}]"))
                    && op.contains(&format!("post [file:{p}=Exists(false)]")),
                "{d}: {op}"
            );
            assert!(!op.contains("needs_reboot"), "{d}: {op}");
        }
        assert!(!text.contains("reboot if pending"), "{d}: barrier\n{text}");
    }
}

#[test]
fn reboot_vm_clean_plans() {
    for d in DISTROS {
        let text = plan("reboot_vm_clean", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("reboot_vm_clean__{d}"), text);
        });
    }
}

/// Every registered playbook, planned twice on every distro, is the same
/// text. The plan has no per-process token (T86c).
#[test]
fn plans_are_byte_identical() {
    let pbs = playbooks();
    for pb in &pbs {
        for d in DISTROS {
            let a = telepatch::testing::plan_for_playbook(d, pb, None);
            let b = telepatch::testing::plan_for_playbook(d, pb, None);
            assert_eq!(a, b, "{} on {d}", pb.name);
        }
    }
}

fn op_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("  #")).collect()
}

/// `edge` is `edge` then `edge_extra` and nothing else. On ubuntu2404 one
/// `pkg[rustup]` names `rust-src`, `curl` is before that op and before the
/// repo, and `docker-ce-cli` is after the repo.
#[test]
fn edge_ubuntu2404_is_one_rustup_after_curl_and_the_repo() {
    let text = plan("edge", "ubuntu2404");
    // `edge_extra`'s only op merges into `edge`'s rustup, so the window
    // keeps the `role edge` heading and names the second role on the
    // merged-from line.
    let roles: Vec<&str> = text.lines().filter(|l| l.starts_with("role ")).collect();
    assert!(roles.iter().all(|l| *l == "role edge"), "{roles:?}");
    assert!(text.contains("merged from edge "), "{text}");
    assert!(text.contains(", edge_extra "), "{text}");
    let ops = op_lines(&text);
    let rustup: Vec<_> = ops.iter().filter(|l| l.contains("pkg[rustup]")).collect();
    assert_eq!(rustup.len(), 1, "{text}");
    assert!(
        rustup[0].contains("pkg:rustup:root:stable/component/rust-src"),
        "{}",
        rustup[0]
    );
    let at = |pred: &dyn Fn(&str) -> bool| ops.iter().position(|l| pred(l));
    let curl = at(&|l| l.contains(" pkg ") && l.contains("pkg:curl")).expect("curl pkg");
    let repo = at(&|l| l.contains(" repo ")).expect("repo");
    let cli = at(&|l| l.contains("pkg:docker-ce-cli")).expect("docker-ce-cli");
    let ru = at(&|l| l.contains("pkg[rustup]")).unwrap();
    assert!(curl < repo && curl < ru && repo < cli, "{ops:?}");
    assert!(
        text.contains("https://download.docker.com/linux/ubuntu"),
        "{text}"
    );
    assert!(text.contains("libz-dev"), "{text}");
    assert!(text.contains("zlib1g-dev"), "{text}");
    assert!(
        text.contains("5942c9b0934e510ee61eb3e30273f1b3fe2590df93933a93d7c58b81d19c8ff5"),
        "{text}"
    );
    assert!(text.contains("/usr/local/bin/edge-jq"), "{text}");
    assert!(
        text.contains("/usr/local/share/telepatch-edge.txt"),
        "{text}"
    );
}

/// Family branches from the edge table: Debian apt, Fedora `fedora`, Rocky
/// and Alma `rhel`, Amazon and Arch no Docker repo.
#[test]
fn edge_family_branches_match_the_table() {
    let deb = plan("edge", "debian12");
    assert!(deb.contains("https://download.docker.com/linux/debian"));
    assert!(deb.contains("libz-dev"));
    assert!(deb.contains("zlib1g-dev"));
    assert!(!deb.contains("mailx"));
    let fed = plan("edge", "fedora44");
    assert!(fed.contains("https://download.docker.com/linux/fedora/docker-ce.repo"));
    assert!(fed.contains("mailx"));
    assert!(fed.contains("s-nail"));
    let rocky = plan("edge", "rockylinux10");
    assert!(rocky.contains("https://download.docker.com/linux/rhel/docker-ce.repo"));
    assert!(rocky.contains("docker-ce-cli"));
    let alma = plan("edge", "almalinux9");
    assert!(alma.contains("https://download.docker.com/linux/rhel/docker-ce.repo"));
    // T133: EL9 asks for what its curl-minimal and s-nail provide (the file
    // provide /usr/bin/curl, the virtual name /bin/mailx); EL10 keeps the
    // names, and the window still splits after the curl install on both.
    for el9 in ["rockylinux9", "almalinux9"] {
        let p = plan("edge", el9);
        assert!(
            p.contains("tp_want=('/usr/bin/curl' 'ca-certificates' 's-nail' '/bin/mailx')"),
            "{el9}:\n{p}"
        );
        assert!(
            !p.contains("pkg:mailx") && !p.contains("pkg:curl,"),
            "{el9}:\n{p}"
        );
        assert!(p.contains("-- split after #1 (pkg curl)"), "{el9}:\n{p}");
    }
    for el10 in ["rockylinux10", "almalinux10"] {
        let p = plan("edge", el10);
        assert!(
            p.contains("tp_want=('curl' 'ca-certificates' 's-nail' 'mailx')"),
            "{el10}:\n{p}"
        );
    }
    let amz = plan("edge", "amazonlinux2023");
    assert!(amz.contains("mailx"));
    assert!(amz.contains("s-nail"));
    assert!(!amz.contains("download.docker.com"));
    assert!(!amz.contains("docker-ce-cli"));
    let arch = plan("edge", "arch");
    assert!(arch.contains("pkg:sh"));
    assert!(arch.contains("pkg:bash"));
    assert!(!arch.contains("download.docker.com"));
    assert!(!arch.contains("docker-ce-cli"));
    let oma = plan("edge", "omarchy");
    assert!(oma.contains("pkg:sh"));
    assert!(!oma.contains("download.docker.com"));
    for d in DISTROS {
        let text = plan("edge", d);
        assert!(
            text.contains("5942c9b0934e510ee61eb3e30273f1b3fe2590df93933a93d7c58b81d19c8ff5"),
            "{d}"
        );
        assert!(text.contains("rust-src"), "{d}");
        assert_eq!(
            op_lines(&text)
                .iter()
                .filter(|l| l.contains("pkg[rustup]"))
                .count(),
            1,
            "{d}:\n{text}"
        );
    }
}

#[test]
fn edge_plans() {
    for d in DISTROS {
        let text = plan("edge", d);
        insta::with_settings!({
            snapshot_path => "plans/snapshots",
            prepend_module_to_snapshot => false,
        }, {
            insta::assert_snapshot!(format!("edge__{d}"), text);
        });
    }
}

/// `undo_fs` (test-only, see `playbooks/undo.rs`): a content op over an
/// existing file, two `.absent()` ops and the fetch ops (one onto the root
/// filesystem, T139), then the mid-run listing op last.
#[test]
fn undo_fs_plan_has_three_file_ops_and_the_listing_last() {
    for d in DISTROS {
        let text = plan("undo_fs", d);
        let ops = op_lines(&text);
        let find = |what: &str| {
            let v: Vec<usize> = (0..ops.len()).filter(|&i| ops[i].contains(what)).collect();
            assert_eq!(v.len(), 1, "{d}: {what}:\n{text}");
            v[0]
        };
        let a = find("file:/srv/tpfs/tp-undo-file");
        let b = find("file:/srv/tpfs/tp-undo-gone");
        let c = find("file:/var/tmp/tp-undo-fs/gone");
        // T139: the root-filesystem fetch, which lands in the main cache
        let m = find("file:/opt/tp-undo-fs/main.bin");
        let last = ops.len() - 1;
        assert!(
            ops[last].contains("sh") && !ops[last].contains("file:"),
            "{d}: last op: {}",
            ops[last]
        );
        assert!(
            a < last && b < last && c < last && m < last,
            "{d}: the listing is not last\n{text}"
        );
        assert!(text.contains("/root/tp-undo-fs-mid.txt"), "{d}: {text}");
    }
}

#[test]
fn undo_fs_plans() {
    for d in DISTROS {
        let text = plan("undo_fs", d);
        insta::with_settings!({snapshot_path => "plans/snapshots"}, {
            insta::assert_snapshot!(format!("undo_fs__{d}"), text);
        });
    }
}

/// `local_user` (test-only, see `playbooks/local_user.rs`): a file op and an
/// `sh` op, both in the login shell of `tpuser`; the nologin variant is the
/// same plan for `tpnologin`. No snapshots: the plan is two lines.
#[test]
fn local_user_plans_run_in_the_users_login_shell() {
    for (name, user) in [
        ("local_user", "tpuser"),
        ("local_user_nologin", "tpnologin"),
    ] {
        let text = plan(name, "ubuntu2404");
        let ops = op_lines(&text);
        assert_eq!(ops.len(), 2, "{name}:\n{text}");
        assert!(
            ops[0].contains("file:~/file-marker") && ops[0].contains(&format!("login:{user}")),
            "{name}: {}",
            ops[0]
        );
        assert!(
            ops[1].contains("sh") && ops[1].contains(&format!("login:{user}")),
            "{name}: {}",
            ops[1]
        );
    }
}
