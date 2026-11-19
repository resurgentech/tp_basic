#!/usr/bin/env bash
# Runs one script of the shared harness (../telepatch/scripts/harness) with
# this repo's site config (site.sh): the justfile's one way in.
#
#   bash scripts/site/run.sh <script under the harness dir> [args...]
#   bash scripts/site/run.sh test-vm.sh ubuntu2404 dev_base
#   bash scripts/site/run.sh lib/docker-guard.sh
set -euo pipefail
# shellcheck source=site.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/site.sh"
[[ $# -ge 1 ]] || { echo "usage: run.sh <harness script> [args...]" >&2; exit 2; }
[[ -f $TP_HARNESS/$1 ]] || { echo "run.sh: $TP_HARNESS/$1 not found (is ../telepatch checked out beside this repo?)" >&2; exit 2; }
script=$1; shift
exec bash "$TP_HARNESS/$script" "$@"
