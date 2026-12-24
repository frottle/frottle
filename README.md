# Frottle

**Rattle, but functional.** Programming in Frottle is called **frotting**.

Frottle is a working statically typed functional programming language with
Rattle's surface feel, a pure functional core, and its own identity:

- Rust-like surface syntax — `fn`, `enum`, `struct`, `match`, generics,
  attributes, and `requires`/`ensures` contracts;
- immutable bindings and expression-oriented blocks;
- algebraic data types and exhaustive, redundancy-checked pattern matching;
- first-class functions, closures, and partial application;
- Hindley–Milner type inference with explicit generic signatures;
- recursive functions, local recursive bindings, and mutual recursion;
- runtime-checked `requires` and `ensures` contracts;
- a prelude with `List`, `Option`, `Result`, and common higher-order functions;
- `Float` arithmetic, `f16`/`bf16`/`fp8` conversions, FTZ/DAZ subnormal
  control, `erf`/`erfc`, and quantized dequantization/dot-product helpers;
- a hybrid diff-based memory manager (spaces, structural diffs, compaction,
  stale-safe handles) on top of normal allocation;
- memory mapping, direct I/O, TCP sockets, process spawning, CPU pinning, and
  CLI arguments;
- a self-hosted interpreter written in Frottle (`selfhost/frottle.fr`), a
  prelude in Frottle (`lib/prelude.fr`), a package manager written in Frottle
  ([`frottle/frmanager`](https://github.com/frottle/frmanager)), and packages
  in [`frottle/frackages`](https://github.com/frottle/frackages).

All toolchain source in this repository is Frottle. There is no Rust source
here. `bootstrap/frottle-seed` is a prebuilt stage-0 seed binary used only to
start the self-hosted interpreter; see `bootstrap/README.md`.

See [`AUDIT_RESPONSE.md`](AUDIT_RESPONSE.md) for how Frottle addresses the
ML/architecture audit and the lineage/attribution audit.

## Quick start

```sh
# Run a program with the self-hosted Frottle interpreter
./bootstrap/frottle-seed run selfhost/frottle.fr examples/smoke.fr

# Run the webserver demo
./bootstrap/frottle-seed run selfhost/frottle.fr examples/webserver.fr

# Run the benchmark
./bootstrap/frottle-seed run selfhost/frottle.fr examples/benchmark.fr

# Install Frottle system-wide with the Frottle-written package manager
./bootstrap/frottle-seed run frmanager/frmanager.fr install
```

## A tour of Frottle

### Functions and recursion

```frottle
#[total]
pub fn fact(n: Int) -> Int
    requires { n >= 0 }
    ensures { result >= 1 }
{
    if n <= 1 { 1 } else { n * fact(n - 1) }
}
```

`requires` and `ensures` are checked when a function is called. Arguments are
in scope in both clauses, and `result` is in scope in `ensures`.

### Algebraic data types and pattern matching

```frottle
enum Tree<T> {
    Leaf,
    Node(Tree<T>, T, Tree<T>),
}

pub fn size<T>(t: Tree<T>) -> Int {
    match t {
        Leaf => 0,
        Node(left, _, right) => 1 + size(left) + size(right),
    }
}
```

Constructors can be written unqualified when their short name is unique
(`Leaf`, `Node(...)`), or qualified (`Tree::Leaf`). Matches are checked for
exhaustiveness and redundant/unreachable arms.

### Structs and records

```frottle
struct Point {
    x: Int,
    y: Int,
}

pub fn normSquared(p: Point) -> Int {
    p.x * p.x + p.y * p.y
}

pub fn origin() -> Point {
    Point { x: 0, y: 0 }
}
```

### Closures, partial application, and generics

```frottle
pub fn map<T, U>(f: fn(T) -> U, xs: List<T>) -> List<U> {
    match xs {
        Nil => Nil,
        Cons(x, rest) => Cons(f(x), map(f, rest)),
    }
}

fn add(a: Int, b: Int) -> Int { a + b }

// `map(add(10), ...)` works because multi-argument functions are curried.
```

Type parameters are declared explicitly (`fn map<T, U>(...)`), and calls
instantiate them automatically. Type inference fills in local bindings,
closures, and expressions.

### Floats and quantized math

```frottle
fn dequantize(xs: List<Int>, scale: Float) -> List<Float> {
    dequantizeU8(xs, scale, 128)
}

fn dot(a: List<Int>, b: List<Int>) -> Int {
    u8DotI8(a, b)
}
```

- `Float` literals and operators: `1.5 + 2.5`, `1e-3`, comparisons.
- Conversions: `intToFloat`, `floatToInt`, `strToFloat`, `floatToStr`.
- Low-precision formats: `toF16`/`fromF16`, `toBF16`/`fromBF16`,
  `toFP8`/`fromFP8` (E4M3FN).
- Math: `floatSqrt`, `floatExp`, `floatLog`, `floatPow`, `floatTanh`,
  `floatSin`, `floatCos`, `erf`, `erfc`.
- Subnormal control: `setFlushToZero(Bool)`, `setDenormalsAreZero(Bool)`,
  `floatControlState(())`.
- Quantized helpers: `dequantizeU8`, `dequantizeI8`, `u8DotI8`.

### Diff-based memory management

Frottle values are normally managed as immutable values. On top of that, the
runtime exposes **spaces** that can be updated normally or differentially:

```frottle
struct State {
    requests: Int,
    rootHits: Int,
}

let state = spaceNew(State { requests: 0, rootHits: 0 });
spaceUpdate(state, State { requests: 1, rootHits: 0 }); // diff: only requests changed
let s = spaceRead(state);
let patches = spaceDiffDepth(state);   // 1
let isDiff = spaceIsDiff(state);       // true
let stats = memoryStats(());           // hybrid manager counters
```

The hybrid policy chooses a structural diff when it is cheaper than replacing
the whole value and the patch chain has room; otherwise it performs a normal
replacement. Chains are compacted automatically (`spaceCompact` forces it).
`spaceFree` returns a slot to the free list, and generation-tagged handles
reject stale reads after free/reuse.

Builtins: `spaceNew`, `spaceRead`, `spaceUpdate`, `spaceUpdateNormal`,
`spaceUpdateDiff`, `spaceCompact`, `spaceFree`, `spaceAlive`, `spaceDiffDepth`,
`spaceIsDiff`, `memoryStats`, `memoryResetStats`.

### Memory mapping, sockets, processes, and system access

- `mapFile(path)`, `mappedLength`, `mappedSlice`, `mappedByteAt`,
  `mlockMapped`, `munlockMapped`, `madviseMapped`, `numaBindMapped`,
  `readFileDirect`.
- `tcpListen(port)`, `tcpListenOn(host, port)`, `tcpLocalPort(fd)`,
  `tcpAccept(fd)`, `tcpConnect(host, port)`, `tcpRead(fd, maxBytes)`,
  `tcpWrite(fd, data)`, `tcpClose(fd)`, `tcpSetZeroCopy(fd, enabled)`.
- `runCommand(cmd, args)`, `envVar(name)`, `argCount(())`, `argAt(i)`,
  `availableParallelism(())`, `pinCpu(cpu)`, `nowNanos(())`.

### Contracts and attributes

Frottle parses Rattle-style attributes (`#[total]`, `#[never_panics]`,
`#[unconfined]`, `#[derive(...)]`) and contract clauses. Contracts are
enforced dynamically at run time; there is no external proof oracle or
`--unproved` mode.

## Webserver demo

`examples/webserver.fr` is an HTTP server written in Frottle using the TCP
builtins. Request statistics live in a diff-managed `State` space, so each
request stores only the changed fields, and `/stats` reports the hybrid memory
manager counters.

```sh
./bootstrap/frottle-seed run selfhost/frottle.fr examples/webserver.fr
# or choose a port:
FROTTLE_PORT=18080 ./bootstrap/frottle-seed run selfhost/frottle.fr examples/webserver.fr

curl http://127.0.0.1:8080/
curl http://127.0.0.1:8080/stats
curl http://127.0.0.1:8080/health
```

Routes: `/`, `/stats`, `/health`, and 404 for anything else.

## Benchmark

`examples/benchmark.fr` measures list operations, quantized dot products,
diff vs normal memory updates, and float math:

```sh
./bootstrap/frottle-seed run selfhost/frottle.fr examples/benchmark.fr
```

## Packages

- [`frottle/frmanager`](https://github.com/frottle/frmanager) — package manager
  written in Frottle; installs Frottle system-wide and builds packages on
  device.
- [`frottle/frackages`](https://github.com/frottle/frackages) — Frottle
  packages, starting with the radical `frinter` linter.

## License

Frottle is licensed under the
[GNU Affero General Public License v3.0 or later](LICENSE). See
[`NOTICE`](NOTICE) for notices covering work from others. The original
Rattle, AnTT, and x86-model artifacts remain in their respective folders with
their original licenses and notices.
