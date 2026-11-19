//! Test playbooks for the VM oracle's `labtwo_<role>` cases of the two roles
//! this site still owns (`maasfix`, `h11ssl_reboot_fix`): one role of
//! `ansible_labtwo_2/playbooks/labtwo.yml` each, run on its own so the
//! oracle compares just that role against the Ansible original.
//! `scripts/test-vm-oracle.sh` runs them (`OC_TP`). They are not in any
//! YAML. The one-role playbooks of the library's roles (`cuda`, `root_user`,
//! `hashicorp_packer`, `systemd_time`) are `tp_roles`' now.
//!
//! The `labtwo` playbook itself (T157) is the YAML as one function: the
//! per-group plays of `playbooks/labtwo.yml`, then one reboot barrier.
//!
//! What the port kept from the playbook (its understanding doc left
//! `conversion/` in T162; the roles' own facts are in `src/roles/<role>.rs`):
//!
//! - Source. `playbooks/labtwo.yml` exists only in `ansible_labtwo_2`, taken
//!   from the working tree of 67988b9 (it modifies the committed file), sha256
//!   `f81a5d4f510c5c4d8d71053a88fe850c2187c7aef3964c229eefc30fad6b4f61`. Its six
//!   newly ported roles (maasfix, H11SSL_reboot_fix, root_user,
//!   hashicorp_packer, systemd_time, cuda) are byte-identical to the ansible
//!   repo at 79d1ca1, which the oracle runs; the tree hashes that showed it
//!   are in git history (`conversion/SOURCE` before T162).
//! - Purpose: it configures lab two's bare-metal servers, MAAS deploys of the
//!   Ubuntu 24.04 cloud image. Two plays exist only to undo quirks of those
//!   installs (maasfix) and of one motherboard's EFI reboot
//!   (H11SSL_reboot_fix).
//! - Groups: every lab server is in `servers`, `maas_installs` and
//!   `H11SSL_motherboards`; one is also the only `gpu_servers` member.
//!   `storage_servers` holds one storage host that is not a lab server; it
//!   stays in the third play's condition so the playbook matches the YAML.
//!   Every host logs in as a non-root user with sudo (`sudo -n`).
//! - The third play's vars `vault_addr` and `vault_token` (from the
//!   controller environment) are read by no role, so they map to nothing in
//!   `Vars`; `telepatch-openbao` reads `BAO_*`/`VAULT_*` itself when a secret
//!   reference needs it.
//! - Left out: `zsh` (user ruling, 2026-11-14); anything for Ubuntu 22.04
//!   (deprecated, same day); the commented-out roles `golang`, `rust_tools`,
//!   `cockpit`, `aptly_cli`, `xterm_ghostty` and `networkd_wait_fix` (the
//!   YAML's comment asks whether it is redundant; maasfix carries the same
//!   wait-online drop-in), and the commented-out "Client tools" play.
//! - Order: `hashicorp_packer` follows `vm_server`, which creates the `kvm`
//!   and `libvirt` groups it adds the admin users to.
//! - Reboot: the YAML reboots in cuda's handler; here `H11SSL_reboot_fix`
//!   (kernel_args) and cuda's driver op mark, and the one barrier at the end
//!   crosses it.
//! - One server carries a third-party apt source that no labtwo role writes;
//!   no role acts on it.
//! - What is proved and what is not: the README's "The labtwo playbook".

use telepatch::{Host, Playbook, PlaybookFuture, TraceError};

use crate::roles::h11ssl_reboot_fix::h11ssl_reboot_fix;
use crate::roles::maasfix::maasfix;
use crate::vars::Vars;
use tp_roles_base::admin_users::admin_users;
use tp_roles_base::cuda::cuda;
use tp_roles_base::dev_common::dev_common;
use tp_roles_base::docker::docker;
use tp_roles_base::hashicorp_packer::hashicorp_packer;
use tp_roles_base::kernel_build::kernel_build;
use tp_roles_base::root_user::root_user;
use tp_roles_base::rust_build::rust_build;
use tp_roles_base::src_repos::src_repos;
use tp_roles_base::systemd_time::systemd_time;
use tp_roles_base::tmux::tmux;
use tp_roles_base::vm_server::vm_server;

/// Every labtwo test playbook, registered under its oracle case name.
pub fn all() -> Vec<Playbook<Vars>> {
    vec![
        Playbook::new("labtwo", labtwo_entry),
        Playbook::new("labtwo_maasfix", labtwo_maasfix_entry),
        Playbook::new("labtwo_h11ssl_reboot_fix", labtwo_h11ssl_reboot_fix_entry),
    ]
}

/// The `labtwo` playbook's entry (public so the plan tests can trace it with
/// inventory groups set).
pub fn labtwo_entry(h: Host<Vars>) -> PlaybookFuture {
    Box::pin(async move { labtwo(&h).await })
}

/// `playbooks/labtwo.yml`, per host by inventory group, in the YAML's play
/// order: `maas_installs` (maasfix), `H11SSL_motherboards`
/// (H11SSL_reboot_fix), `servers` and `storage_servers` (the third play's
/// roles in YAML order; `zsh`, listed after `dev_common`, was dropped by the
/// user), `gpu_servers` (cuda). The single reboot barrier follows them all:
/// roles mark `.needs_reboot()`, the playbook places the barrier. A host in
/// no group gets nothing, and no barrier either (nothing can be pending).
async fn labtwo(h: &Host<Vars>) -> Result<(), TraceError> {
    let mut any = false;
    if h.in_group("maas_installs") {
        maasfix(h).await?;
        any = true;
    }
    if h.in_group("H11SSL_motherboards") {
        h11ssl_reboot_fix(h).await?;
        any = true;
    }
    if h.in_group("servers") || h.in_group("storage_servers") {
        admin_users(h, &h.vars.admin_users).await?;
        root_user(h).await?;
        dev_common(h).await?;
        src_repos(h).await?;
        kernel_build(h).await?;
        docker(h, &h.vars.docker).await?;
        vm_server(h, &h.vars.vm_server).await?;
        hashicorp_packer(h, &h.vars.hashicorp_packer).await?;
        rust_build(h, &h.vars.rust_build).await?;
        tmux(h).await?;
        systemd_time(h, &h.vars.systemd_time).await?;
        any = true;
    }
    if h.in_group("gpu_servers") {
        cuda(h, &h.vars.cuda).await?;
        any = true;
    }
    if any {
        h.reboot().if_pending();
    }
    Ok(())
}

fn labtwo_maasfix_entry(h: Host<Vars>) -> PlaybookFuture {
    Box::pin(async move { labtwo_maasfix(&h).await })
}

/// `playbooks/labtwo.yml:4-7`, the "Fix up quirks of the MAAS installs" play.
async fn labtwo_maasfix(h: &Host<Vars>) -> Result<(), TraceError> {
    maasfix(h).await
}

fn labtwo_h11ssl_reboot_fix_entry(h: Host<Vars>) -> PlaybookFuture {
    Box::pin(async move { labtwo_h11ssl_reboot_fix(&h).await })
}

/// `playbooks/labtwo.yml:9-12`, the `H11SSL_motherboards` play: its one role.
async fn labtwo_h11ssl_reboot_fix(h: &Host<Vars>) -> Result<(), TraceError> {
    h11ssl_reboot_fix(h).await
}
