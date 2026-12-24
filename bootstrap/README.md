# Frottle bootstrap seed

`frottle-seed` is a prebuilt stage-0 bootstrap binary used only to start the
self-hosted Frottle interpreter (`selfhost/frottle.fr`). There is no Rust
source in this repository: the toolchain source is Frottle.

```sh
./bootstrap/frottle-seed run selfhost/frottle.fr examples/smoke.fr
```

## Provenance and trust

- Seed SHA-256:
  `d7ced6f5314b726fac17e6a008e227d783914ab8ee0831b68f016548df868209`
- The seed is a Linux x86-64 executable built from the stage-0 interpreter
  source that existed in this repository's git history at commit
  `5428e06fd` (Rust standard library only, no third-party crates, release
  profile with LTO). The stage-0 source is kept in git history for audit; it
  is not part of the current source tree.
- Build recipe from that commit:
  `git checkout 5428e06fd && cargo build --release && cp target/release/frottle bootstrap/frottle-seed`
- The seed only provides language runtime primitives and the bootstrap
  evaluator. Everything in `selfhost/`, `lib/`, `examples/`, `frmanager`, and
  `frackages` is Frottle source.
- Once installed with `frmanager`, the Frottle-written interpreter and
  package manager are the toolchain. `frmanager` verifies packages with the
  Frottle-written typechecker and `frinter` linter before installing.
