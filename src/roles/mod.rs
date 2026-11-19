//! Roles that only this site's playbooks use, one module each. The shared
//! machine-setup roles are the library `tp-roles-base` (`../tp_roles`).

pub mod edge;
pub mod edge_extra;
pub mod h11ssl_reboot_fix;
pub mod maasfix;
