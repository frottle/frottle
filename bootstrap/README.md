# Frottle bootstrap seed

`frottle-seed` is a prebuilt bootstrap binary used only to start the
self-hosted Frottle interpreter (`selfhost/frottle.fr`). There is no Rust
source in this repository: the toolchain source is Frottle.

Run a Frottle program through the self-hosted interpreter:

```sh
./bootstrap/frottle-seed run selfhost/frottle.fr examples/smoke.fr
```

The seed is a stage-0 artifact. Once Frottle is installed system-wide through
`frmanager`, the self-hosted interpreter is the toolchain.
