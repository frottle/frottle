#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Build and run the Frottle Debian 13 (trixie) image with Podman.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
PODMAN="${PODMAN:-podman}"
IMAGE="${FROTTLE_IMAGE:-localhost/frottle:debian13}"

die() {
    echo "podman.sh: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: scripts/podman.sh <command> [args...]

Commands:
  build                    Build the Debian 13 (trixie) image with Podman
  run <file.fr> [args...]  Run a Frottle file inside the container
  smoke                    Run examples/smoke.fr inside the container
  shell                    Open an interactive bash shell in the container

Environment:
  FROTTLE_IMAGE     image tag (default: localhost/frottle:debian13)
  PODMAN            podman binary (default: podman)
  PODMAN_RUN_ARGS   extra arguments for `podman run` (e.g. "-p 8080:8080")
EOF
}

build() {
    "$PODMAN" build --file "$ROOT/Dockerfile" --tag "$IMAGE" "$ROOT"
}

ensure_image() {
    if ! "$PODMAN" image exists "$IMAGE" >/dev/null 2>&1; then
        build
    fi
}

run_args=()
if [[ -n "${PODMAN_RUN_ARGS:-}" ]]; then
    read -r -a run_args <<< "$PODMAN_RUN_ARGS"
fi

cmd="${1:-help}"
if [[ $# -gt 0 ]]; then
    shift
fi

case "$cmd" in
    build)
        build
        ;;
    run)
        if [[ $# -lt 1 ]]; then
            die "run requires a Frottle file (for example examples/smoke.fr)"
        fi
        ensure_image
        "$PODMAN" run --rm "${run_args[@]}" "$IMAGE" "$@"
        ;;
    smoke)
        ensure_image
        "$PODMAN" run --rm "${run_args[@]}" "$IMAGE" examples/smoke.fr
        ;;
    shell)
        ensure_image
        tty=()
        if [[ -t 0 && -t 1 ]]; then
            tty=(-t)
        fi
        "$PODMAN" run --rm -i "${tty[@]}" "${run_args[@]}" --entrypoint /bin/bash "$IMAGE"
        ;;
    help|-h|--help)
        usage
        ;;
    *)
        usage >&2
        die "unknown command: $cmd"
        ;;
esac
