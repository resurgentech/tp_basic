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
# case needs its own (cuda's small lists: vars/labtwo_cuda.toml; hashicorp_packer's
# login user: vars/labtwo_hashicorp_packer.toml). Pre-seed scripts
# (scripts/oracle-preseed/<case>.sh) run as root on both VMs before the pre-state
# capture: maasfix a MAAS-style sources.list, cuda docker.io, hashicorp_packer
# vm_server's packages (for its groups).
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
        [labtwo_systemd_time]='playbooks/tp_labtwo_systemd_time.yml|labtwo_systemd_time|vars/container.toml|systemd_time|'
        [labtwo_root_user]='playbooks/tp_labtwo_root_user.yml|labtwo_root_user|vars/container.toml|root_user|'
        [labtwo_hashicorp_packer]='playbooks/tp_labtwo_hashicorp_packer.yml|labtwo_hashicorp_packer|vars/labtwo_hashicorp_packer.toml|hashicorp_packer|scripts/oracle-preseed/labtwo_hashicorp_packer.sh'
        [labtwo_h11ssl_reboot_fix]='playbooks/tp_labtwo_h11ssl_reboot_fix.yml|labtwo_h11ssl_reboot_fix|vars/container.toml|H11SSL_reboot_fix|'
        [labtwo_cuda]='playbooks/tp_labtwo_cuda.yml|labtwo_cuda|vars/labtwo_cuda.toml|cuda|scripts/oracle-preseed/labtwo_cuda.sh'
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
    got=$(oracle_config labtwo_systemd_time && echo "$OC_EXTRA")
    [[ $got == '{"iana_tz":"America/Los_Angeles"}' ]] || { echo "FAIL systemd_time extra: $got"; fails=1; }
    got=$(oracle_config labtwo_hashicorp_packer && echo "$OC_EXTRA")
    [[ $got == '{"admin_users":["bot"]}' ]] || { echo "FAIL hashicorp_packer extra: $got"; fails=1; }
    # both sides get the same admin_users (the extra vars' and the vars file's)
    got=$(sed -n 's/^admin_users *= *//p' "$ROOT/vars/labtwo_hashicorp_packer.toml")
    [[ $got == '["bot"]' ]] || { echo "FAIL hashicorp_packer vars file admin_users: $got"; fails=1; }
    got=$(oracle_config labtwo_cuda && echo "$OC_EXTRA")
    [[ $got == *'"nvidia_driver_packages":[]'* && $got == *'"cuda_packages":["nvtop"]'* ]] || { echo "FAIL cuda extra (small lists): $got"; fails=1; }
    # the old cases are unchanged by the new fields: no roles, no pre-seed
    got=$(oracle_config dev_base && echo "[$OC_ROLES][$OC_PRESEED]")
    [[ $got == '[][]' ]] || { echo "FAIL dev_base has roles or a pre-seed: $got"; fails=1; }
    for c in labtwo_H11SSL_reboot_fix labtwo_zsh labtwo_ labtwo_src_repos; do
        if (oracle_config "$c") >/dev/null 2>&1; then echo "FAIL oracle_config accepted $c"; fails=1; fi
    done
    echo "ok   oracle_config refuses uppercase, unknown and not-yet-added labtwo cases"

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
    # vm_server is a rewrite with no Ansible equivalent: the pre-seed stands in
    if [[ $(grep -n '^    - ' "$t/wrap/labtwo_hashicorp_packer.yml" | tr '\n' ' ') == '7:    - hashicorp_packer ' ]]
    then echo "ok   hashicorp_packer wrapper: the role alone"; else echo "FAIL hashicorp_packer wrapper roles"; fails=1; fi

    # the pre-seed scripts, on a fake root with a stub apt-get on PATH
    local r=$t/seed-root bin=$t/seed-bin
    mkdir -p "$r/etc/apt/sources.list.d" "$bin"
    printf '%s\n' '#!/bin/sh' 'echo "apt-get $*" >>"$APT_LOG"' >"$bin/apt-get"; chmod +x "$bin/apt-get"
    for c in labtwo_maasfix labtwo_cuda labtwo_src_repos labtwo_hashicorp_packer; do
        sh -n "$ROOT/scripts/oracle-preseed/$c.sh" || { echo "FAIL $c pre-seed does not parse"; fails=1; }
    done
    PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_maasfix.sh" >/dev/null
    if grep -qE '^deb http://[^ ]+ noble main' "$r/etc/apt/sources.list" \
        && grep -qE '^deb http://[^ ]+ noble-security ' "$r/etc/apt/sources.list" \
        && [[ $(grep -cE '^deb ' "$r/etc/apt/sources.list") -ge 3 ]]
    then echo "ok   maasfix pre-seed: sources.list with live entries"; else echo "FAIL maasfix pre-seed:"; sed 's/^/     | /' "$r/etc/apt/sources.list"; fails=1; fi
    PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_maasfix.sh" >/dev/null
    [[ $(grep -cE '^deb ' "$r/etc/apt/sources.list") -eq 3 ]] || { echo "FAIL maasfix pre-seed not idempotent"; fails=1; }
    : >"$t/apt.log"
    PATH=$bin:$PATH APT_LOG=$t/apt.log PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_cuda.sh" >/dev/null
    if grep -qE '^apt-get .*install .*docker\.io' "$t/apt.log"; then echo "ok   cuda pre-seed installs docker.io"
    else echo "FAIL cuda pre-seed: apt-get calls: $(cat "$t/apt.log")"; fails=1; fi
    : >"$t/apt.log"
    PATH=$bin:$PATH APT_LOG=$t/apt.log PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_hashicorp_packer.sh" >/dev/null
    if grep -qE '^apt-get .*install .*libvirt-daemon-system' "$t/apt.log"; then echo "ok   hashicorp_packer pre-seed installs vm_server's packages"
    else echo "FAIL hashicorp_packer pre-seed: apt-get calls: $(cat "$t/apt.log")"; fails=1; fi
    PRESEED_ROOT=$r sh "$ROOT/scripts/oracle-preseed/labtwo_src_repos.sh" >/dev/null
    if grep -q '^Types: deb-src' "$r/etc/apt/sources.list.d/ubuntu-src.sources"
    then echo "ok   src_repos pre-seed: ubuntu-src.sources (not yet a case; T158)"; else echo "FAIL src_repos pre-seed"; fails=1; fi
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
