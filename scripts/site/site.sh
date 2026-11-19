# shellcheck shell=bash
# tp_basic's config for the shared test harness (../telepatch/scripts/harness,
# T180). Sourced, never run: by run.sh (the one way the justfile calls a
# harness script) and by the scripts here that source harness libs. Every
# value can be overridden by an environment variable of the same name. This is
# where the site's binary is named; the harness holds none. The machine
# provider is not set here: TP_MACHINES comes from the caller's environment or
# this repo's .env (see .env.example). The
# oracle's Ansible commit is ../tp_roles/conversion/SOURCE (the one copy, T181).
_tp_site=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
export TP_SITE_DIR=${TP_SITE_DIR:-$_tp_site}
export TP_HARNESS=${TP_HARNESS:-$TP_SITE_DIR/../telepatch/scripts/harness}
export TP_SITE_BIN=${TP_SITE_BIN:-build/tp-basic}
export TP_VM_CASES=${TP_VM_CASES:-$TP_SITE_DIR/scripts/site/vm.cases}
export TP_VM_CHECKS=${TP_VM_CHECKS:-$TP_SITE_DIR/scripts/site/vm-checks.sh}
export TP_ORACLE_CASES=${TP_ORACLE_CASES:-$TP_SITE_DIR/scripts/site/oracle.cases}
export TP_ORACLE_CHECKS=${TP_ORACLE_CHECKS:-$TP_SITE_DIR/scripts/site/oracle-checks.sh}
export TP_INTENDED_DIR=${TP_INTENDED_DIR:-$TP_SITE_DIR/tests/oracle/intended}
export TP_ORACLE_SOURCE=${TP_ORACLE_SOURCE:-$TP_SITE_DIR/../tp_roles/conversion/SOURCE}
export TP_ANSIBLE_REPO=${TP_ANSIBLE_REPO:-$TP_SITE_DIR/../ansible}
export TP_GUARD_TARGETS=${TP_GUARD_TARGETS:-$TP_SITE_DIR/scripts/site/guard.targets}
unset _tp_site
