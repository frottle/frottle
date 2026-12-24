# Working with this repository

Frottle is a functional language in the style of Rattle. All toolchain source
is written in Frottle (`selfhost/frottle.fr`, `lib/prelude.fr`, `examples/`,
packages in the `frackages` repo, `frmanager` in the `frmanager` repo). There
is no Rust source in this repository.

- `bootstrap/frottle-seed` is a prebuilt stage-0 seed binary used only to
  start the self-hosted interpreter:
  `./bootstrap/frottle-seed run selfhost/frottle.fr <file.fr> [args...]`.
- Language files use the `.fr` extension.
- Keep the compiler/interpreter dependency-free and written in Frottle.
- All code is AGPL-3.0-or-later.
- For ongoing development loops, read [skills/continuous-development/SKILL.md](skills/continuous-development/SKILL.md).
- The `rattle/`, `antt/`, and `x86-model/` folders are the original Rattle
  artifacts kept for reference. If you write Rattle or AnTT code there, read
  the matching skill first:

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |
