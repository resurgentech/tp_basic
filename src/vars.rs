//! Playbook variables, mirroring `inventories/group_vars/all` of the Ansible
//! repo for the parts the ported roles use.
//!
//! `Vars` is a struct of role sections, one vars struct per role, and a role
//! reads only its own, passed as an argument: `rust_build(h, &h.vars.rust_build)`.
//! The roles' structs are the library's (`tp_roles_base::<role>::<Role>Vars`,
//! each at the end of its role's file); this file holds the site's aggregate
//! and the test-only sections. A vars file is layered per section by
//! `telepatch::vars`: the role's `[section]`, then a top-level key of the
//! same name (every role with a field of that name), then the playbook's
//! defaults (`services_vm` and `reboot_vm` alone supply any), then the role's
//! own `Default`. A top-level key no role has, or an unknown key in a
//! section, is an error naming the file and line.

use serde::{Deserialize, Serialize};
use tp_roles_base::admin_users::AdminUsersVars;
use tp_roles_base::cuda::CudaVars;
use tp_roles_base::docker::DockerVars;
use tp_roles_base::hashicorp_packer::HashicorpPackerVars;
use tp_roles_base::rust_build::RustBuildVars;
use tp_roles_base::rust_kernel::RustKernelVars;
use tp_roles_base::systemd_time::SystemdTimeVars;
use tp_roles_base::vm_server::VmServerVars;

/// `playbooks/desktop.rs` `services_vm` (test-only, not a role): the vars
/// `scripts/test-vm.sh` changes. `probe_description` between runs 2 and 3
/// (the unit file); `probe_conf` on run 4 (the conf file, not the unit).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ServicesVmVars {
    /// The `Description=` line of the probe unit `tp-probe.service`: the
    /// only part of the unit file a var sets, so changing it changes the
    /// unit's content and nothing else.
    pub probe_description: String,
    /// The body of `/etc/tp-probe.conf`. The default is the literal the
    /// file op used before this var existed, so a plan that does not set
    /// it does not move.
    pub probe_conf: String,
}

impl Default for ServicesVmVars {
    fn default() -> Self {
        ServicesVmVars {
            probe_description: "telepatch probe (role default)".to_string(),
            probe_conf: "probe=1\n".to_string(),
        }
    }
}

/// `playbooks/reboot.rs` `reboot_vm` (test-only, not a role): the vars
/// `scripts/test-vm.sh` changes on run 3, a fresh mark and a changed file
/// after the barrier.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct RebootVmVars {
    /// The body of `/etc/tp-reboot-marked`, the file op marked
    /// `.needs_reboot()`.
    pub marked: String,
    /// The body of `/etc/tp-reboot-after`, the file op after the barrier.
    pub after: String,
}

impl Default for RebootVmVars {
    fn default() -> Self {
        RebootVmVars {
            marked: "marked=1\n".to_string(),
            after: "after=1\n".to_string(),
        }
    }
}

/// Roles with vars of their own. A role not listed reads none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Vars {
    pub admin_users: AdminUsersVars,
    pub docker: DockerVars,
    pub vm_server: VmServerVars,
    pub rust_kernel: RustKernelVars,
    pub rust_build: RustBuildVars,
    pub hashicorp_packer: HashicorpPackerVars,
    pub cuda: CudaVars,
    pub systemd_time: SystemdTimeVars,
    pub services_vm: ServicesVmVars,
    pub reboot_vm: RebootVmVars,
}
