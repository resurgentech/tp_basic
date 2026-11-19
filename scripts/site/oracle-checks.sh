# shellcheck shell=bash
# tp_basic's checks for the harness's test-vm-oracle.sh (read through
# TP_ORACLE_CHECKS; scripts/site/site.sh sets it). The case table is
# scripts/site/oracle.cases; the runner, the comparison and the image-state
# self-test live in the harness. What is here: the expectations of this site's
# cases, their wrapper playbooks and their pre-seed scripts.
#
# labtwo_<role>: one role of ansible_labtwo_2's labtwo.yml, the case name
# lowercase because the VM name allows only tp-[a-z0-9-]+ (so the role dir
# H11SSL_reboot_fix is case labtwo_h11ssl_reboot_fix). The run name is the
# test playbook of the same name. The vars file is vars/container.toml until a
# case needs its own. Pre-seed scripts (scripts/oracle-preseed/<case>.sh) run as
# root on both VMs before the pre-state capture: maasfix a MAAS-style
# sources.list. The one-role cases of the shared library roles (systemd_time,
# root_user, hashicorp_packer, cuda) moved to ../tp_roles (T181); only maasfix
# and h11ssl_reboot_fix stay here until T183.
#
# dev_desktop_kept: the roles of playbooks/dev_desktop.yml that were kept as
# ports, admin_users and tmux (the others were rewritten and have no Ansible
# side to diff, and the real playbook needs unpinned Galaxy roles). The
# playbook is written into this run's export only; the Ansible checkout is not
# touched.

selftest_labtwo() {
    local t=$1 fails=0 got c role want side
    # case -> "playbook|tp|vars|roles|preseed" (extra is checked below)
    local -A expect=(
        [labtwo_maasfix]='playbooks/tp_labtwo_maasfix.yml|labtwo_maasfix|vars/container.toml|maasfix|scripts/oracle-preseed/labtwo_maasfix.sh'
        [labtwo_h11ssl_reboot_fix]='playbooks/tp_labtwo_h11ssl_reboot_fix.yml|labtwo_h11ssl_reboot_fix|vars/container.toml|H11SSL_reboot_fix|'
    )
    for c in "${!expect[@]}"; do
        got=$(oracle_config "$c" && echo "$OC_PLAYBOOK|$OC_TP|$OC_VARS|$OC_ROLES|$OC_PRESEED")
        if [[ $got == "${expect[$c]}" ]]; then echo "ok   oracle_config $c"; else echo "FAIL oracle_config $c -> '$got'"; fails=1; fi
        # the VM names of both sides pass vm.sh's guard (lowercase, no `_`)
        for side in ansible telepatch; do
            got=$(vm_name_for "$c" "$side" 20261114t051210z)
            vm_name_ok "$got" || { echo "FAIL vm name '$got' refused by vm_name_ok"; fails=1; }
        done
    done
    # the old cases are unchanged by the new fields: no roles, no pre-seed
    got=$(oracle_config dev_base && echo "[$OC_ROLES][$OC_PRESEED]")
    [[ $got == '[][]' ]] || { echo "FAIL dev_base has roles or a pre-seed: $got"; fails=1; }
    # the moved one-role cases (now ../tp_roles'), uppercase and unknown cases
    for c in labtwo_H11SSL_reboot_fix labtwo_zsh labtwo_ cuda root_user systemd_time hashicorp_packer src_repos; do
        if (oracle_config "$c") >/dev/null 2>&1; then echo "FAIL oracle_config accepted $c"; fails=1; fi
    done
    echo "ok   oracle_config refuses uppercase, unknown, not-yet-added and moved labtwo cases"

    # wrapper playbooks: hosts all, remote_user root, the roles in order
    mkdir -p "$t/wrap"
    for c in "${!expect[@]}"; do
        oracle_config "$c"
        write_role_playbook "$t/wrap/$c.yml" "$OC_PLAYNAME" $OC_ROLES
        want=$(printf '%s\n' '---' "$WRAP_COMMENT" \
            "- name: labtwo, ${OC_ROLES##* }" '  hosts: all' '  remote_user: root' '  roles:'
            for role in $OC_ROLES; do echo "    - $role"; done)
        if [[ $(cat "$t/wrap/$c.yml") == "$want" ]]; then echo "ok   wrapper playbook $c"
        else echo "FAIL wrapper playbook $c:"; sed 's/^/     | /' "$t/wrap/$c.yml"; fails=1; fi
    done
    grep -qx '    - H11SSL_reboot_fix' "$t/wrap/labtwo_h11ssl_reboot_fix.yml" || { echo "FAIL h11ssl wrapper lacks the real role dir name"; fails=1; }

    # the pre-seed scripts, on a fake root with a stub apt-get on PATH
    local r=$t/seed-root bin=$t/seed-bin
    mkdir -p "$r/etc/apt/sources.list.d" "$bin"
    printf '%s\n' '#!/bin/sh' 'echo "apt-get $*" >>"$APT_LOG"' >"$bin/apt-get"; chmod +x "$bin/apt-get"
    for c in labtwo_maasfix; do
        sh -n "$ROOT/scripts/oracle-preseed/$c.sh" || { echo "FAIL $c pre-seed does not parse"; fails=1; }
    done
    PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_maasfix.sh" >/dev/null
    if grep -qE '^deb http://[^ ]+ noble main' "$r/etc/apt/sources.list" \
        && grep -qE '^deb http://[^ ]+ noble-security ' "$r/etc/apt/sources.list" \
        && [[ $(grep -cE '^deb ' "$r/etc/apt/sources.list") -ge 3 ]]
    then echo "ok   maasfix pre-seed: sources.list with live entries"; else echo "FAIL maasfix pre-seed:"; sed 's/^/     | /' "$r/etc/apt/sources.list"; fails=1; fi
    PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_maasfix.sh" >/dev/null
    [[ $(grep -cE '^deb ' "$r/etc/apt/sources.list") -eq 3 ]] || { echo "FAIL maasfix pre-seed not idempotent"; fails=1; }
    return $fails
}

# site_self_test : the expectations of this site's cases.
site_self_test() {
    local t fails=0 got
    t=$(mktemp -d)
    trap 'rm -rf "$t"' RETURN
    # the playbook allowlist: dev_base and dev_desktop_kept
    got=$(oracle_config dev_base && echo "$OC_PLAYBOOK|$OC_TP|$OC_VARS|$OC_EXTRA|$OC_USERS")
    if [[ $got == 'playbooks/container/dev_base.yml|container/dev_base|vars/container.toml|{"admin_users":["root"],"vnc_users":["root"],"full_users":["root"]}|' ]]; then
        echo "ok   oracle_config dev_base"; else echo "FAIL oracle_config dev_base -> '$got'"; fails=1; fi
    got=$(oracle_config dev_desktop_kept && echo "$OC_PLAYBOOK|$OC_TP|$OC_VARS|$OC_EXTRA|$OC_USERS")
    if [[ $got == 'playbooks/tp_dev_desktop_kept.yml|dev_desktop_kept|vars/desktop.toml|{"admin_users":["bot","tpdev"],"default_password":""}|bot,tpdev' ]]; then
        echo "ok   oracle_config dev_desktop_kept"; else echo "FAIL oracle_config dev_desktop_kept -> '$got'"; fails=1; fi
    if (oracle_config dev_desktop) >/dev/null 2>&1; then echo "FAIL oracle_config dev_desktop accepted"; fails=1
    else echo "ok   oracle_config dev_desktop refused"; fi
    # dev_desktop_kept: a wrapper of the two kept roles, named as the original play
    got=$(oracle_config dev_desktop_kept && echo "$OC_ROLES|$OC_PLAYNAME")
    if [[ $got == 'admin_users tmux|dev_desktop, kept roles' ]]; then echo "ok   dev_desktop_kept roles and play name"
    else echo "FAIL dev_desktop_kept roles -> '$got'"; fails=1; fi
    mkdir -p "$t/src/playbooks"
    # shellcheck disable=SC2086  # OC_ROLES is a word list
    write_role_playbook "$t/src/playbooks/tp_dev_desktop_kept.yml" "$OC_PLAYNAME" $OC_ROLES
    if diff <(printf '%s\n' '---' "$WRAP_COMMENT" \
        '- name: dev_desktop, kept roles' '  hosts: all' '  remote_user: root' '  roles:' '    - admin_users' '    - tmux') \
        "$t/src/playbooks/tp_dev_desktop_kept.yml" >/dev/null; then echo "ok   kept playbook written"
    else echo "FAIL kept playbook:"; sed 's/^/     | /' "$t/src/playbooks/tp_dev_desktop_kept.yml"; fails=1; fi
    selftest_labtwo "$t" || fails=1
    return $fails
}
