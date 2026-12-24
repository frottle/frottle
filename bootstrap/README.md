# Frottle bootstrap seed

`frottle-seed` is a prebuilt stage-0 bootstrap binary used only to start the
self-hosted Frottle interpreter (`selfhost/frottle.fr`). There is no Rust
source in this repository: the toolchain source is Frottle.

```sh
./bootstrap/frottle-seed run selfhost/frottle.fr examples/smoke.fr
```

## Provenance and trust

- Seed SHA-256:
  `db2d5e2bfb8ffedf322c2f550b143342168cd0b7f536eaa023d1450d79c02818`
- The seed is a prebuilt Linux x86-64 stage-0 executable. Its baseline
  stage-0 source existed in git history at commit `5428e06fd`; later language
  primitives (match guards, arrays, effects, imports, filesystem/HTTP,
  process primitives) were added to the stage-0 binary while keeping the
  repository source tree Frottle-only. No Rust source is present in the
  current tree.
- The seed provides the bootstrap evaluator and runtime primitives
  (filesystem, HTTP/TLS, TCP, arrays, spaces). Everything in `selfhost/`,
  `lib/`, `examples/`, `frmanager`, and `frackages` is Frottle source.
- `frmanager` typechecks packages with the bootstrap `checkFile` primitive;
  the Frottle `frinter` linter is installed as the first package. The
  self-hosted interpreter (`selfhost/frottle.fr`) is the Frottle toolchain
  entrypoint; the seed is still required as stage-0.
