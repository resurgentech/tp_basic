#!/usr/bin/env bash
# The manual edge matrix (T97f): the edge cell (scripts/test-edge.sh cell) on
# every tests/plans.rs distro, one after another, on ONE docker endpoint (the
# daemon of a disposable machine). Not a goal gate: Jared starts it. The goal
# gate stays `just test-edge`, ubuntu2404 only. The matrix is started by the
# site that owns the machines: it makes the machine and runs this repo's
# `just test-edge-cells` against its daemon, which calls `cells` below.
#
#   scripts/test-edge-matrix.sh cells      with a docker endpoint only (the docker guard
#       first): for each distro in tests/plans.rs order, `test-edge.sh cell
#       <distro>` with its own 10/30 minute clock. omarchy has no stock image:
#       it prints `SKIP omarchy`, is not baked from ../docker_images and fails
#       nothing. A failed cell does not stop the next one. Summary: one PASS,
#       FAIL or SKIP line per distro; exit 1 when any cell failed.
#   scripts/test-edge-matrix.sh distros    the matrix's distros, one per line.
#   scripts/test-edge-matrix.sh --self-test  stubs only: no daemon, no VM.
#
# Outputs (gitignored): build/test-edge/<distro>/ per cell (test-edge.sh),
# build/test-edge-matrix/<distro>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
die() { echo "test-edge-matrix: $*" >&2; exit 2; }
# the shared harness (../telepatch/scripts/harness) and this repo's config for it
# shellcheck source=site/site.sh
source "$ROOT/scripts/site/site.sh"
# shellcheck source=/dev/null
source "$TP_HARNESS/lib/docker-guard.sh"

# matrix_distros : tests/plans.rs DISTROS, in order (the plan snapshots' list).
matrix_distros() {
    local d
    d=$(sed -n '/^const DISTROS/,/^];/p' "$ROOT/tests/plans.rs" | grep -oE '"[a-z0-9]+"' | tr -d '"')
    [[ -n $d ]] || die "no DISTROS in tests/plans.rs"
    printf '%s\n' "$d"
}

# matrix_cell <distro> : one edge cell, its output kept per distro.
matrix_cell() {
    local logs=$ROOT/build/test-edge-matrix
    mkdir -p "$logs"
    bash "$ROOT/scripts/test-edge.sh" cell "$1" 2>&1 | tee "$logs/$1.log"
    return "${PIPESTATUS[0]}"
}

matrix_cells() {
    docker_guard
    local d rc failed=0 lines=() t0
    for d in $(matrix_distros); do
        if ! bash "$ROOT/scripts/test-edge.sh" image "$d" >/dev/null 2>&1; then
            echo "SKIP $d"
            lines+=("SKIP $d (no stock image)")
            continue
        fi
        echo "=== edge cell: $d ==="
        t0=$SECONDS rc=0
        matrix_cell "$d" || rc=$?
        if [[ $rc -eq 0 ]]; then lines+=("PASS $d ($((SECONDS - t0))s)")
        else lines+=("FAIL $d (exit $rc, $((SECONDS - t0))s)"); failed=1; fi
    done
    echo "=== edge matrix ==="
    printf '%s\n' "${lines[@]}"
    return $failed
}

# ---- self-test ------------------------------------------------------------------

matrix_self_test() {
    set +e +o pipefail   # every check counts its own failure
    local self=$ROOT/scripts/test-edge-matrix.sh t fails=0 rc d want got
    t=$(mktemp -d)
    ok() { echo "ok   $*"; }
    bad() { echo "FAIL $*"; fails=1; }

    # the map: tests/plans.rs DISTROS, in order, to the stock images
    local -A images=([debian12]=debian:12 [debian13]=debian:13 [ubuntu2404]=ubuntu:24.04
        [ubuntu2604]=ubuntu:26.04 [fedora43]=fedora:43 [fedora44]=fedora:44 [rockylinux9]=rockylinux/rockylinux:9
        [rockylinux10]=rockylinux/rockylinux:10 [almalinux9]=almalinux:9 [almalinux10]=almalinux:10
        [amazonlinux2023]=amazonlinux:2023 [arch]=archlinux:latest)
    local plans
    plans=$(sed -n '/^const DISTROS/,/^];/p' "$ROOT/tests/plans.rs" | grep -oE '"[a-z0-9]+"' | tr -d '"' | tr '\n' ' ')
    got=$(bash "$self" distros 2>&1 | tr '\n' ' ') || got=
    [[ -n $plans && $got == "$plans" ]] && ok "map: the matrix is tests/plans.rs DISTROS in order ($(wc -w <<<"$plans"))" \
        || bad "map: matrix '$got', plans.rs '$plans'"
    for d in $plans; do
        if [[ $d == omarchy ]]; then
            rc=0; got=$(bash "$ROOT/scripts/test-edge.sh" image omarchy 2>/dev/null) || rc=$?
            [[ $rc -ne 0 && -z $got ]] && ok "map: omarchy has no stock image" || bad "map: omarchy -> '$got'"
            continue
        fi
        want=${images[$d]:-}
        got=$(bash "$ROOT/scripts/test-edge.sh" image "$d" 2>/dev/null) || got=
        [[ -n $want && $got == "$want" ]] && ok "map: $d -> $got" || bad "map: $d -> '$got', wanted '${want:-unlisted}'"
    done

    # cells: guard first; omarchy prints SKIP and fails nothing; a failing cell
    # does not stop the others; the summary names it and the exit is 1
    local log=$t/cells.log
    rc=0
    (
        source "$self"
        docker_guard() { echo guard >>"$log"; }
        matrix_cell() { echo "cell $1" >>"$log"; [[ $1 != fedora43 ]]; }
        matrix_cells
    ) >"$t/cells.out" 2>&1 || rc=$?
    [[ $(head -1 "$log") == guard ]] && ok "cells: the docker guard runs first" || bad "cells: guard not first"
    grep -qx 'SKIP omarchy' "$t/cells.out" && ok "cells: prints 'SKIP omarchy'" || bad "cells: no 'SKIP omarchy'"
    grep -q 'cell omarchy' "$log" && bad "cells: omarchy was run" || ok "cells: omarchy is not run (nothing baked)"
    got=$(grep '^cell ' "$log" | cut -d' ' -f2 | tr '\n' ' ')
    want=$(tr ' ' '\n' <<<"$plans" | grep -vx omarchy | grep . | tr '\n' ' ')
    [[ $got == "$want" ]] && ok "cells: one after another, in order, a failure does not stop the rest" || bad "cells: ran '$got', wanted '$want'"
    [[ $rc -eq 1 ]] && grep -qE '^FAIL +fedora43' "$t/cells.out" && grep -qE '^PASS +arch' "$t/cells.out" \
        && ok "cells: summary FAIL fedora43, PASS arch, exit 1" || { bad "cells: exit $rc / summary"; sed 's/^/     | /' "$t/cells.out" | tail -8; }
    rc=0
    ( source "$self"; docker_guard() { :; }; matrix_cell() { :; }; matrix_cells ) >"$t/cells.out" 2>&1 || rc=$?
    [[ $rc -eq 0 ]] && grep -q 'SKIP omarchy' "$t/cells.out" && ok "cells: all pass, omarchy skipped: exit 0" || bad "cells: all pass gave exit $rc"
    rc=0
    env -u TP_DOCKER_VM -u DOCKER_HOST PATH="$t/nodocker:$PATH" bash "$self" cells >"$t/o" 2>&1 || rc=$?
    [[ $rc -eq 2 ]] && grep -q 'docker workloads run only on a disposable daemon' "$t/o" && ok "cells: without a labelled daemon, the guard refuses (exit 2)" || bad "cells: without a labelled daemon exit $rc"
    rm -rf "$t"
    return $fails
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    case ${1:-} in
        --self-test) matrix_self_test; exit $? ;;
        cells) matrix_cells ;;
        distros) matrix_distros ;;
        *) die "usage: test-edge-matrix.sh cells | distros | --self-test" ;;
    esac
fi
