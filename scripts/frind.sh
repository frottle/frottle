#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# frind - keep OpenCode developing Frottle every 5 minutes in the background.
#
# Usage:
#   ./scripts/frind.sh [interval_seconds]   start detached loop (default 300s), exits immediately
#   ./scripts/frind.sh tick                 run one continuation prompt and exit (for cron)
#   ./scripts/frind.sh status               show whether the loop is running
#   ./scripts/frind.sh stop                 stop the background loop
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"
PIDFILE="$ROOT/.frind.pid"
LOG="${FRIND_LOG:-$ROOT/.frind.log}"
BIN="${OPENCODE_BIN:-/home/dj/.opencode/bin/opencode}"
SESSION="${OPENCODE_SESSION_ID:-}"
PROMPT="${FRIND_PROMPT:-Continue developing Frottle nonstop using skills/continuous-development/SKILL.md: implement the next verified round, verify with check/frinter, commit and push. Do not stop.}"

cmd="${1:-start}"
case "$cmd" in
    tick)
        if [ -n "$SESSION" ]; then
            exec "$BIN" run --session "$SESSION" --auto "$PROMPT"
        else
            exec "$BIN" run --continue --auto "$PROMPT"
        fi
        ;;
    status)
        if [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
            echo "frind running pid $(cat "$PIDFILE") log $LOG"
        else
            echo "frind not running"
        fi
        ;;
    stop)
        if [ -f "$PIDFILE" ]; then
            pid="$(cat "$PIDFILE")"
            if kill -0 "$pid" 2>/dev/null; then
                kill "$pid" 2>/dev/null || true
                echo "stopped frind pid $pid"
            fi
            rm -f "$PIDFILE"
        else
            echo "frind not running"
        fi
        ;;
    start|*)
        interval="$cmd"
        case "$interval" in
            ''|*[!0-9]*) interval=300 ;;
        esac
        if [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
            echo "frind already running pid $(cat "$PIDFILE")"
            exit 0
        fi
        nohup sh "$ROOT/scripts/frind-loop.sh" "$interval" "$BIN" "$SESSION" "$LOG" \
            >/dev/null 2>&1 &
        echo $! > "$PIDFILE"
        echo "frind started pid $! interval ${interval}s log $LOG"
        exit 0
        ;;
esac
