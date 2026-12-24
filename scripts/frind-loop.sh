#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Internal loop used by scripts/frind.sh.
set -eu

INTERVAL="${1:-300}"
BIN="${2:-/home/dj/.opencode/bin/opencode}"
SESSION="${3:-}"
LOG="${4:-$PWD/.frind.log}"
PROMPT="${FRIND_PROMPT:-Continue developing Frottle nonstop using skills/continuous-development/SKILL.md: implement the next verified round, verify with check/frinter, commit and push. Do not stop.}"

while true; do
    echo "[$(date -Is 2>/dev/null || date)] frind tick" >> "$LOG"
    if [ -n "$SESSION" ]; then
        "$BIN" run --session "$SESSION" --auto "$PROMPT" >> "$LOG" 2>&1 || true
    else
        "$BIN" run --continue --auto "$PROMPT" >> "$LOG" 2>&1 || true
    fi
    sleep "$INTERVAL"
done
