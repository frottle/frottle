# Working with this repository

Frottle is a functional language in the style of Rattle, implemented in Rust
at the repository root (`Cargo.toml`, `src/`, `lib/prelude.fr`, `examples/`).

- Build and test with `cargo build` and `cargo test`.
- Language files use the `.fr` extension.
- Keep the compiler dependency-free (Rust standard library only).
- The `rattle/`, `antt/`, and `x86-model/` folders are the original Rattle
  artifacts kept for reference. If you write Rattle or AnTT code there, read
  the matching skill first:

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` files, `specs/`, `proofs/`) | [skills/rattle/SKILL.md](skills/rattle/SKILL.md), then the one below |
| AnTT definitions or proofs (`.antt` files) | [skills/antt/SKILL.md](skills/antt/SKILL.md) |
