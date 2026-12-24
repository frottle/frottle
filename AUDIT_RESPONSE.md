# Frottle Audit Response

This document maps the issues raised by two external audits of Anthropic's
Rattle to Frottle's implementation, and records the provenance/lineage of this
repository.

- ML/architecture audit: <https://macintog.github.io/rattle-ml-audit/>
- Lineage/attribution audit: <https://www.garygitton.com/notes/rattle-lineage-audit>

Frottle is "Rattle, but functional": a working, dependency-free Rust
interpreter with a pure functional core, algebraic data types, pattern
matching, Hindley–Milner inference, runtime-checked contracts, and a hybrid
diff-based memory manager.

## 1. ML/architecture audit (seven structural classes)

### 1.1 AI-model refusals as compiler gatekeeper

**Issue:** Rattle requires opaque, AI-authored AnTT proofs for memory safety;
`--unproved` breaks safety, and proofs/oracles are withheld.

**Frottle:** There is no external prover and no `--unproved` mode. The
typechecker and evaluator are open source (AGPL-3.0) and run locally with no
network or model dependency. `requires`/`ensures` contracts are always checked
deterministically by the local evaluator; disabling them is not a path to
unsafe execution because Frottle has no unsafe constructs and all values live
inside Rust's memory-safe runtime.

### 1.2 Crippled quantized math and VNNI catch-22

**Issue:** Missing `f16`/`bf16`/`fp8`; scalar stack-spill casts; AVX-512/VNNI
disabled in normal code, under FFI, and under `--unproved`; no `erf`/`erfc`.

**Frottle:**
- `Float` is a first-class type with literals (`1.5`, `1e-3`), arithmetic,
  comparisons, and conversions (`intToFloat`, `floatToInt`, `strToFloat`,
  `floatToStr`).
- Low-precision formats are built in: `toF16`/`fromF16`,
  `toBF16`/`fromBF16`, `toFP8`/`fromFP8` (FP8 E4M3FN, max finite 448).
- Quantized helpers operate on whole lists in Rust: `dequantizeU8`,
  `dequantizeI8`, and `u8DotI8` (unsigned-byte × signed-byte dot product with
  wrapping `i32` accumulation, equivalent to the `vpdpbusd` accumulation
  contract). There is no 256-bit cap, no VNNI/FFI lockout, and no
  `--unproved` fallback that silently swaps implementations.
- Transcendentals include `floatSqrt`, `floatExp`, `floatLog`, `floatPow`,
  `floatTanh`, `floatSin`, `floatCos`, plus `erf` and `erfc` for GELU.

### 1.3 Mandatory 10×–100× subnormal float slowdowns

**Issue:** Rattle locks `MXCSR` `FTZ=false`, `DAZ=false`, and linking ML
libraries that enable them invalidates float proofs.

**Frottle:** `setFlushToZero(Bool)` and `setDenormalsAreZero(Bool)` control
FTZ/DAZ semantics for float operations, with `floatControlState(())` to
inspect them. Both modes are supported; the runtime applies input
denormal-to-zero and result flush-to-zero consistently, so enabling them does
not invalidate any hidden proof.

### 1.4 Zero proofs for Python extensions or GPU code

**Issue:** `rattle_join` strips verification (`--unproved`), bans `asm fn` and
callbacks with FFI, and blocks device `ioctl`s.

**Frottle:**
- The `frottle` crate builds both an `rlib` and a `cdylib`, and exports a C ABI
  (`frottle_eval`, `frottle_run`, `frottle_free_string`) for embedding in
  Python/PyTorch or other native hosts. Typechecking and contract checks still
  run; nothing is stripped.
- `runCommand(String, List<String>)` launches external processes without a
  syscall whitelist.
- Frottle has no `asm fn`/callback prohibition and no `ioctl` whitelist; the
  interpreter runs as a normal OS process and direct libc wrappers are used
  for mmap/mlock/madvise/mbind/affinity/O_DIRECT/socket options.

### 1.5 Blocked weight loading and 64 GiB tensor VMA crash

**Issue:** `mmap`/`mlock`/`madvise`/`O_DIRECT` banned; conflicting huge-page
flags exhaust Linux's VMA limit near 64 GiB.

**Frottle:**
- `mapFile(path)` provides read-only zero-copy `mmap`; `mappedLength`,
  `mappedSlice`, `mappedByteAt` access it without copying the whole file.
  `mlockMapped`/`munlockMapped` pin/unpin pages; `madviseMapped` exposes
  `madvise`; `numaBindMapped` exposes `mbind`; `readFileDirect` performs
  aligned `O_DIRECT` reads.
- The hybrid diff-based memory manager (runtime primitive in the stage-0 seed)
  manages occupied
  spaces with normal replacement or structural-diff updates, automatic
  compaction, free-list reuse, and generation-tagged stale-safe handles.
  Compaction prevents unbounded patch chains and slot reuse avoids
  fragmentation-style growth. It is explicitly hybrid: partial structural
  updates use diffs when cheaper, while scalar/whole-value replacements use
  normal storage.

### 1.6 Multi-socket, multiprocess, and zero-copy network blocks

**Issue:** `mbind`/`sched_setaffinity`/`fork`/`execve`/`shmget`/
`process_vm_readv` excluded; `MSG_ZEROCOPY`/`MSG_SOCK_DEVMEM` masked out;
`Relaxed` atomics inflated; fixed public HashMap seed (HashDoS).

**Frottle:**
- Networking builtins: `tcpListen`, `tcpListenOn`, `tcpLocalPort`,
  `tcpAccept`, `tcpConnect`, `tcpRead`, `tcpWrite`, `tcpClose`, and
  `tcpSetZeroCopy` (`SO_ZEROCOPY`). No `MSG_*` flags are masked.
- Process/topology builtins: `runCommand`, `availableParallelism`, `pinCpu`
  (`sched_setaffinity`), plus NUMA binding via `numaBindMapped`.
- The host Rust runtime uses `std::sync` atomics without forcing
  `Relaxed` to acquire/release, and `std::collections::HashMap` uses
  OS-randomized `RandomState` (not a fixed public seed).

### 1.7 Broken tensor type algebra, Rust porting traps, and enclave exclusions

**Issue:** No generic const arithmetic (`N - 1`); specialization fuel cliffs at
depth 120 / `--max-type-depth` 128 / `SIGTRAP`; ported `.rs` loses
`#[forbid(unsafe_code)]`, edition drop rules, and permits invisible Unicode
prompt injection; `SEV`/`TDX` and newer CPUID excluded.

**Frottle:**
- `const` declarations support arbitrary local arithmetic expressions
  (`const N: Int = 4; const MASK: Int = N - 1;`); there is no Rattle-style
  refusal of const arithmetic.
- There is no monomorphization fuel/table-space limit. Depth guards are
  generous (type inference 2000, call depth 6000, expression depth 8000),
  execute on a 256 MiB evaluation stack, and return normal `Error`s rather
  than aborting with `SIGTRAP`. Deep programs still get clean diagnostics
  (tested with 5000-term chains and infinite recursion).
- There is no `.rs` dialect. Frottle has no unsafe expression at all, so
  `#[forbid(unsafe_code)]` is trivially honored. The lexer rejects invisible
  and control Unicode characters (zero-width, bidi overrides, tag characters,
  BOM, etc.) everywhere in source, including comments and string literals.
- Frottle has no frozen hardware model or CPUID allowlist; it runs on the
  host Rust target, including confidential VMs (`SEV`/`TDX`) and newer CPUs.

## 2. Lineage and attribution audit

The lineage audit examined Rattle's 57,870 files and found ~70% open-source
ports, a handful of mismatched copyright headers, and the need for clear
attribution.

**Frottle provenance:**
- The Frottle implementation in `selfhost/`, `lib/prelude.fr`, `examples/`,
  and the package repositories is original code written for this project. The
  repository source tree is Frottle-only; the prebuilt stage-0 seed is
  documented in `bootstrap/README.md` (no vendored third-party libraries or
  generated upstream tables).
- `rattle/`, `antt/`, `x86-model/`, and `skills/` are the original Rattle
  artifacts kept unchanged for reference, with their original licenses and
  notices (`rattle/LICENSE`, `rattle/NOTICE`, `antt/LICENSE`,
  `antt/NOTICE.md`, etc.).
- The root project is licensed under AGPL-3.0-or-later; see `LICENSE` and
  `NOTICE`.
- Ideas and design inspiration, not copied code:
  - *Write You a Haskell* (Stephen Diehl) — structure of the HM type
    inference implementation.
  - DiffMem (<https://github.com/Growth-Kinetics/DiffMem>, MIT) and DiffKV
    (<https://arxiv.org/html/2412.03131v3>) — differential storage and
    compaction inspiration for the runtime diff-memory manager.
- No file in this repository claims copyright over upstream tables or ports
  that it did not author.

## 3. Design critique response

The design critique flagged contracts, attributes, purity, diff-memory
aliasing, missing arrays, currying, and bootstrap trust. These are addressed
without removing Frottle's quirks:

- **Contracts:** still runtime assertions by design (no external prover), now
  with static rejection of literal `false` clauses, elision of literal `true`
  clauses, and an explicit `#[contracts(off)]` opt-out. The README no longer
  implies they are static proofs.
- **Attributes:** `#[total]` now runs a conservative termination check (base
  case + decreasing recursive arguments), `#[never_panics]` rejects
  division/remainder and panic-prone builtins, and `#[unconfined]` is enforced
  by the typechecker for effectful functions.
- **Purity:** the core is pure by default; IO, spaces, global float flags,
  host queries, and other effects require `#[unconfined]`, and pure functions
  may not call `#[unconfined]` functions. `setFlushToZero`/`DAZ` are
  explicitly effectful.
- **Diff memory:** diff work is bounded (updates larger than the 4096-node
  budget fall back to normal storage), `spaceTryRead` returns `Option<T>` for
  stale handles instead of aborting, and depth/introspection builtins are
  documented as diagnostics rather than the semantic API. Spaces remain
  first-class because diff memory is a core Frottle differentiator.
- **Arrays:** contiguous `Array<T>` with `arrayNew`, `arrayGet`, `arraySet`,
  `arrayLength`, `arraySlice`, `arrayToList`, `arrayMap`, `arrayFold`,
  `u8DotI8Array`, and `dequantizeU8Array`; arrays are immutable and pure.
- **Currying:** documented printed types (`add(10) : Int -> Int`) and
  declaration syntax; qualified constructors are recommended.
- **Bootstrap trust:** `bootstrap/README.md` records the current seed
  SHA-256 and its stage-0 provenance. The baseline stage-0 source is in git
  history at `5428e06fd`; later language primitives were added to the seed
  binary, so the current seed is not reproducible from the repo tree alone
  (accepted risk).
- **Frackages:** the name stays (it is part of Frottle's identity); discoverability
  is handled through `frmanager list`/`search` and the org profile.

## 4. Verification

All audit-related features are exercised by the Frottle toolchain and
examples:

- `examples/webserver.fr` — HTTP server written in Frottle using TCP builtins
  and a diff-managed `State` space; `/stats` exposes `memoryStats(())`.
- `examples/benchmark.fr`, `examples/ml.fr` — list/map/filter, quantized dot
  product, diff vs normal memory updates, float math, and ML training.
- 27 frackages packages typecheck and pass the Frottle-written `frinter`
  linter; 34 Frottle source files lint clean.
- `frmanager` installs, updates, removes, and runs packages using Frottle
  builtins (no system commands).
