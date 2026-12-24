---
name: continuous-development
description: Keep developing Frottle nonstop in verified rounds. Use when asked to continuously develop/refine Frottle, compare language ecosystems, add missing packages/features, or run ongoing improvement loops.
license: AGPL-3.0-or-later
---

# Continuous development for Frottle

Frottle is developed in repeated, verified rounds. A round never ends with only
a plan: it ends with code, verification, a commit, and a push.

## Each round

1. **Pick a gap** by comparing Frottle with Rust, Haskell, Python, Go, Swift,
   OCaml, or the audit/refinement findings. Prefer the highest-impact missing
   language feature, stdlib primitive, package, or correctness fix.
2. **Implement in Frottle.** Repo source is Frottle-only (`selfhost/`,
   `lib/prelude.fr`, `examples/`, packages under `.repos/frackages/packages/`,
   `.repos/frmanager/frmanager.fr`). No external crates and no system commands
   in Frottle code; use runtime primitives (`mkdir`, `copyFile`, `downloadFile`,
   `httpRequestUrl`, `checkFile`, `runFile`, arrays, spaces/diff memory).
3. **Keep Frottle quirks.** Use diff-memory spaces for mutable state, contiguous
   `Array<T>` for numeric kernels, explicit `#[unconfined]` for effects, and
   exhaustive match checking. No hardcoded package versions: versions come from
   git commit hashes.
4. **Verify** before claiming done:
   - `./bootstrap/frottle-seed check <file.fr>`
   - `./bootstrap/frottle-seed run .repos/frackages/packages/linter/linter.fr .repos/frackages/packages/*/*.fr .repos/frmanager/frmanager.fr`
   - `python3 /tmp/opencode/check_pkgs.py` (or equivalent full package check)
   - `./bootstrap/frottle-seed run examples/smoke.fr` and selfhost smoke
   - new package must pass `frinter` cleanly (SPDX header line 1, module doc
     line 3, ASCII, lines <=100, explicit `->` return types, no banned markers)
5. **Update metadata**: package `frpackage` manifest (no `version:` line),
   `frackages/index`, `frackages/README.md`, `frackages/NOTICE` attribution.
6. **Commit and push each round** as `morawskidotmy`; descriptive message.

## Comparison matrix

Check gaps against:

- Rust: Result/Option combinators, iterators, formatting, modules, testing
- Haskell: persistent collections, folds, typeclasses, laziness
- Python: stdlib breadth (datetime, random, logging, csv, toml, regex, statistics)
- Go: formatting tooling, concurrency, structured logging, simple CLI tooling
- Swift/OCaml: pattern matching, optionals, modules, tooling

When no new idea appears, audit existing packages for crashes, unchecked
inputs, O(n^2) recursion, and missing invariants, then fix and push.

## Guardrails

- Never sacrifice Frottle's design: diff memory, arrays, effects, selfhost.
- Never add a dependency or shell-out to a system command in Frottle code.
- Never claim checks pass without running them; report failures honestly.
- Keep commits small, one round per commit, pushed to the relevant repo.
