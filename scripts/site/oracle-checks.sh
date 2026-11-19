# shellcheck shell=bash
# tp_basic's checks for the harness's test-vm-oracle.sh (read through
# TP_ORACLE_CHECKS; scripts/site/site.sh sets it). The case table is
# scripts/site/oracle.cases; the runner, the comparison and the image-state
# self-test live in the harness. What is here: the expectations of this site's
# cases, their wrapper playbooks and their pre-seed scripts.
#
# The one-role cases of the shared library roles are ../tp_roles'; those of
# the other sites' own roles are in those sites' repos (T181, T183). Only
# dev_base and dev_desktop_kept are here.
#
# dev_desktop_kept: the roles of playbooks/dev_desktop.yml that were kept as
# ports, admin_users and tmux (the others were rewritten and have no Ansible
# side to diff, and the real playbook needs unpinned Galaxy roles). The
# playbook is written into this run's export only; the Ansible checkout is not
# touched.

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
    # dev_base has no roles and no pre-seed
    got=$(oracle_config dev_base && echo "[$OC_ROLES][$OC_PRESEED]")
    [[ $got == '[][]' ]] || { echo "FAIL dev_base has roles or a pre-seed: $got"; fails=1; }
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
    return $fails
}
