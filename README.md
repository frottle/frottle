# Frottle

**Rattle, but functional.** Programming in Frottle is called **frotting**.

Frottle is a working statically typed functional programming language with
Rattle's surface feel, a pure functional core, and its own identity:

- COBOL-like natural-language surface syntax — `IDENTIFICATION DIVISION`,
  `DATA DIVISION`, `PROCEDURE DIVISION`, `DEFINE FUNCTION ... TAKING ... GIVING`,
  `DEFINE TYPE ... IS ONE OF`, `DEFINE RECORD ... WITH`, `LET ... BE`,
  `IF ... THEN ... OTHERWISE`, `CONSIDER ... WHEN`, `GIVE`, `PERFORM`,
  `REQUIRES THAT`/`ENSURES THAT` contracts, and attributes written as
  `DEFINE TOTAL FUNCTION`, `DEFINE UNCONFINED FUNCTION`, etc.;
- immutable bindings and expression-oriented blocks;
- algebraic data types and exhaustive, redundancy-checked pattern matching;
- first-class functions, closures, and partial application;
- Hindley–Milner type inference with explicit generic signatures;
- recursive functions, local recursive bindings, and mutual recursion;
- runtime-checked `REQUIRES THAT`/`ENSURES THAT` contracts with
  `DEFINE NO CONTRACTS FUNCTION` opt-out, static rejection of false clauses,
  and `DEFINE TOTAL FUNCTION` / `DEFINE NEVER PANICS FUNCTION` attribute checks;
- purity by default with effect tracking: IO, mutable spaces, global float
  flags, and host primitives require an explicit `DEFINE UNCONFINED FUNCTION`
  declaration checked by the typechecker;
- a prelude with `List`, `Option`, `Result`, and common higher-order functions;
- contiguous `Array<T>` values with `arrayNew`, `arrayGet`, `arraySet`,
  `arrayLength`, `arraySlice`, `arrayToList`, `arrayMap`, `arrayFold`,
  `u8DotI8Array`, and `dequantizeU8Array`;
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
start the self-hosted interpreter; its SHA-256 and stage-0 provenance are
documented in `bootstrap/README.md` (the baseline stage-0 source is in git
history at `5428e06fd`; later runtime primitives were added to the seed
binary, so the current seed is not reproducible from the repo tree alone).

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

# Install Frottle + frmanager + frackages (non-root installs to ~/.local)
curl -fsSL https://raw.githubusercontent.com/frottle/frmanager/main/install | sh
export PATH="$HOME/.local/bin:$PATH"
frmanager list
```

## A tour of Frottle

### Functions and recursion

```frottle
IDENTIFICATION DIVISION.
PROGRAM-ID. demo.

PROCEDURE DIVISION.

DEFINE TOTAL FUNCTION fact TAKING n AS Int GIVING Int.
    REQUIRES THAT n IS AT LEAST 0.
    ENSURES THAT result IS AT LEAST 1.
    IF n IS AT MOST 1 THEN
        GIVE 1.
    OTHERWISE
        GIVE n TIMES fact(n MINUS 1).
    END IF.
END FUNCTION.
```

`REQUIRES THAT` and `ENSURES THAT` are checked when a function is called.
Arguments are in scope in both clauses, and `result` is in scope in
`ENSURES THAT`. Operators read naturally: `IS EQUAL TO`, `IS NOT EQUAL TO`,
`IS LESS THAN`, `IS AT MOST`, `IS GREATER THAN`, `IS AT LEAST`, `AND`, `OR`,
`NOT`, `PLUS`, `MINUS`, `TIMES`, `DIVIDED BY`, `MODULO`, and `JOINED WITH`.

### Algebraic data types and pattern matching

```frottle
DATA DIVISION.
WORKING-STORAGE SECTION.

DEFINE TYPE Tree<T> IS ONE OF
    Leaf
    OR Node OF Tree<T> AND T AND Tree<T>
END TYPE.

PROCEDURE DIVISION.

DEFINE FUNCTION size<T> TAKING t AS Tree<T> GIVING Int.
    CONSIDER t
        WHEN Leaf
            GIVE 0.
        WHEN Node(left, ANY, right)
            GIVE 1 PLUS size(left) PLUS size(right).
    END CONSIDER.
END FUNCTION.
```

Constructors can be written unqualified when their short name is unique
(`Leaf`, `Node(...)`), or qualified (`Tree::Leaf`). Matches are checked for
exhaustiveness and redundant/unreachable arms. Match arms support guards with
`WHERE`:

```frottle
CONSIDER n
    WHEN x WHERE x IS LESS THAN 0
        GIVE "negative".
    WHEN 0
        GIVE "zero".
    WHEN x WHERE x MODULO 2 IS EQUAL TO 0
        GIVE "even".
    WHEN ANY
        GIVE "odd".
END CONSIDER.
```

### Structs and records

```frottle
DEFINE RECORD Point WITH
    x AS Int,
    y AS Int
END RECORD.

DEFINE FUNCTION normSquared TAKING p AS Point GIVING Int.
    GIVE x OF p TIMES x OF p PLUS y OF p TIMES y OF p.
END FUNCTION.

DEFINE FUNCTION origin GIVING Point.
    GIVE Point WITH x AS 0, y AS 0 END WITH.
END FUNCTION.
```

### Closures, partial application, and generics

```frottle
DEFINE FUNCTION map<T, U> TAKING f AS FUNCTION TAKING T GIVING U AND xs AS List<T> GIVING List<U>.
    CONSIDER xs
        WHEN []
            GIVE [].
        WHEN Cons(x, rest)
            GIVE Cons(f(x), map(f, rest)).
    END CONSIDER.
END FUNCTION.

DEFINE FUNCTION add TAKING a AS Int AND b AS Int GIVING Int.
    GIVE a PLUS b.
END FUNCTION.

// `map(add(10), ...)` works because multi-argument functions are curried.
```

Type parameters are declared explicitly (`DEFINE FUNCTION map<T, U> ...`), and
calls instantiate them automatically. Type inference fills in local bindings,
closures, and expressions. Multi-argument functions are curried: `add(10)` has
type `Int -> Int` (printed by `frottle eval 'add(10)'`), and
`FUNCTION TAKING A AND B GIVING C` is the declaration syntax for function
values. Closures are written `WITH x AS Int GIVE x TIMES 2`; zero-argument
closures use `WITH NOTHING GIVE ...`. Prefer qualified constructors
(`Tree::Leaf`) in large programs; unique short names are accepted as a
convenience.

### Floats and quantized math

```frottle
DEFINE FUNCTION dequantize TAKING xs AS List<Int> AND scale AS Float GIVING List<Float>.
    GIVE dequantizeU8(xs, scale, 128).
END FUNCTION.

DEFINE FUNCTION dot TAKING a AS List<Int> AND b AS List<Int> GIVING Int.
    GIVE u8DotI8(a, b).
END FUNCTION.
```

- `Float` literals and operators: `1.5 + 2.5`, `1e-3`, comparisons.
- Conversions: `intToFloat`, `floatToInt`, `strToFloat`, `floatToStr`.
- Integer bitwise primitives: `intBitAnd`, `intBitOr`, `intBitXor`,
  `intShiftLeft`, `intShiftRight` (delegated to by the `bits` package).
- Low-precision formats: `toF16`/`fromF16`, `toBF16`/`fromBF16`,
  `toFP8`/`fromFP8` (E4M3FN).
- Math: `floatSqrt`, `floatExp`, `floatLog`, `floatPow`, `floatTanh`,
  `floatSin`, `floatCos`, `erf`, `erfc`.
- Subnormal control: `setFlushToZero(Bool)`, `setDenormalsAreZero(Bool)`,
  `floatControlState(())`.
- Quantized helpers: `dequantizeU8`, `dequantizeI8`, `u8DotI8`.

### Purity and effects

Frottle's core is pure by default. Functions that use IO, mutable spaces,
host queries, global float flags, or other effectful primitives must be
declared with `DEFINE UNCONFINED FUNCTION`; the typechecker rejects effectful
calls from pure functions. A pure function cannot call an `UNCONFINED`
function. This keeps referential transparency of the pure subset explicit and
auditable:

```frottle
DEFINE UNCONFINED FUNCTION main GIVING Unit.
    PERFORM println("effects are explicit").
END FUNCTION.
```

### Contracts, attributes, and totality

`REQUIRES THAT`/`ENSURES THAT` are runtime assertions (Eiffel-style), not a
static proof oracle. Literal `FALSE` clauses are rejected at compile time,
literal `TRUE` clauses are elided, and `DEFINE NO CONTRACTS FUNCTION ...`
explicitly disables runtime contract evaluation for a function while still
typechecking the clauses.

Attributes have real semantics:

- `DEFINE TOTAL FUNCTION ...` requires a base case (`IF`/`CONSIDER`) and every
  recursive self-call to decrease an argument (`n MINUS 1` or a variable bound
  inside a matched constructor/tuple pattern).
- `DEFINE NEVER PANICS FUNCTION ...` rejects division/remainder and
  panic-prone builtins in the function body.
- `DEFINE UNCONFINED FUNCTION ...` permits effects; without it a function must
  be pure.

### Diff-based memory management

Frottle values are normally managed as immutable values. On top of that, the
runtime exposes **spaces** that can be updated normally or differentially:

```frottle
DEFINE RECORD State WITH
    requests AS Int,
    rootHits AS Int
END RECORD.

DEFINE UNCONFINED FUNCTION main GIVING Unit.
    LET state BE spaceNew(State WITH requests AS 0, rootHits AS 0 END WITH).
    // diff: only requests changed
    PERFORM spaceUpdate(state, State WITH requests AS 1, rootHits AS 0 END WITH).
    LET s BE spaceRead(state).
    LET patches BE spaceDiffDepth(state).
    LET isDiff BE spaceIsDiff(state).
    LET stats BE memoryStats(()).
    PERFORM println(show(s)).
END FUNCTION.
```

The hybrid policy chooses a structural diff when it is cheaper than replacing
the whole value and the patch chain has room; otherwise it performs a normal
replacement. Diff work is bounded: updates whose combined value size exceeds
the diff budget (4096 nodes) fall back to normal replacement, so the hot path
is bounded. Chains are compacted automatically (`spaceCompact` forces it).
`spaceFree` returns a slot to the free list, and generation-tagged handles
reject stale reads after free/reuse. `spaceTryRead` returns `Option<T>` so
callers can handle a dead handle without a runtime abort.

Builtins: `spaceNew`, `spaceRead`, `spaceTryRead`, `spaceUpdate`,
`spaceUpdateNormal`, `spaceUpdateDiff`, `spaceCompact`, `spaceFree`,
`spaceAlive`, `spaceDiffDepth`, `spaceIsDiff`, `memoryStats`,
`memoryResetStats`. `spaceDiffDepth`, `spaceIsDiff`, and `spaceCompact` are
diagnostic/maintenance helpers; the semantic API is `spaceNew`/`spaceRead`/
`spaceTryRead`/`spaceUpdate`/`spaceFree`.

### Contiguous arrays

`Array<T>` values are contiguous and indexed in O(1), unlike cons lists:

```frottle
DEFINE UNCONFINED FUNCTION main GIVING Unit.
    LET a BE arrayNew([1, 2, 3]).
    // immutable update, O(n) copy
    LET b BE arraySet(a, 1, 9).
    LET n BE arrayLength(a).
    LET d BE u8DotI8Array(a, arrayNew([4, NEGATIVE 5, 6])).
    PERFORM println(show(d)).
END FUNCTION.
```

`arrayMap`, `arrayFold`, `arraySlice`, `arrayToList`, `dequantizeU8Array`
round out the array API. Arrays are immutable values, so they are pure and do
not require `UNCONFINED`.

### Memory mapping, sockets, processes, and system access

- `mapFile(path)`, `mappedLength`, `mappedSlice`, `mappedByteAt`,
  `mlockMapped`, `munlockMapped`, `madviseMapped`, `numaBindMapped`,
  `readFileDirect`.
- `tcpListen(port)`, `tcpListenOn(host, port)`, `tcpLocalPort(fd)`,
  `tcpAccept(fd)`, `tcpConnect(host, port)`, `tcpRead(fd, maxBytes)`,
  `tcpReadBytes(fd, maxBytes)`, `tcpWrite(fd, data)`, `tcpWriteBytes(fd, bytes)`,
  `tcpClose(fd)`, `tcpSetZeroCopy(fd, enabled)`.
- `runCommand(cmd, args)`, `envVar(name)`, `argCount(())`, `argAt(i)`,
  `availableParallelism(())`, `pinCpu(cpu)`, `nowNanos(())`, `fileModifiedNanos(path)`.
- `httpRequestUrl(method, url, body)` and
  `httpRequestRaw(method, url, headers, body)` (raw response bytes with custom
  HTTP headers; TLS via OpenSSL).

### Contracts and attributes

Frottle writes Rattle-style attributes as natural-language `DEFINE` modifiers
(`TOTAL`, `NEVER PANICS`, `UNCONFINED`, `NO CONTRACTS`) and contract clauses
as `REQUIRES THAT` / `ENSURES THAT` sentences. Contracts are enforced
dynamically at run time; there is no external proof oracle or `--unproved`
mode. The seed also retains the canonical core syntax (`fn`, `enum`, `struct`,
`match`) as a compatibility fallback; the natural COBOL-like syntax is the
language used throughout this repository and all packages.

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

## Full-stack example site (Frottle Notes)

`frottle/frackages` includes `site`, a complete notes app built entirely in
Frottle on top of `flask`, `postgres`, and `json`: server-rendered HTML pages
with forms plus a JSON CRUD API, persisted through the postgres package.

```sh
# Run directly from a checkout:
FROTTLE_PATH=.repos/frackages/packages \
  ./bootstrap/frottle-seed run .repos/frackages/packages/site/site.fr

# Or install and run through frmanager:
frmanager install-package site
FROTTLE_PORT=8080 frmanager run site
```

Open <http://127.0.0.1:8080/>. Environment: `FROTTLE_PORT` (default `8080`),
`SITE_DB` (default `frottle-notes.db.json`). Routes:

- HTML: `GET /`, `GET /notes/:id`, `POST /notes`, `POST /notes/:id`,
  `POST /notes/:id/toggle`, `POST /notes/:id/delete`
- JSON API: `GET/POST /api/notes`, `GET/PUT/PATCH/DELETE /api/notes/:id`,
  `GET /api/tags`, `GET /api/export`, `POST /api/import`, `GET /api/health`,
  `GET /api/stats` (supports `?q=`, `?tag=`, `?filter=`, `?limit=`, `?offset=`)

## Packages

- [`frottle/frmanager`](https://github.com/frottle/frmanager) — separate repo:
  package manager written in Frottle; installs Frottle system-wide or into
  `~/.local`, and builds packages on device. It is not vendored in this
  checkout; install it with the one-liner above.
- [`frottle/frackages`](https://github.com/frottle/frackages) — Frottle
  packages: `frinter`, base packages, Python-inspired rewrites, `podman`,
  `maps`, `ml`, `surf` (HTTPS-capable text browser), `wasm` (Frottle-to-WASM
  compiler), `postgres` (relational DB with JSON persistence), `site`
  (full-stack Frottle Notes app on `flask` + `postgres`), `csv`,
  `statistics`, `regex`, `diffbank`, and `diffkv` (original diff-memory
  showcase packages).

## Imports

Frottle files compose with `IMPORT "path".` (resolved relative to the
importing file, `FROTTLE_PATH`, `FRACKAGES_DIR/packages`, or sibling package
directories):

```frottle
IMPORT "requests".
IMPORT "beautifulsoup4".

DEFINE UNCONFINED FUNCTION main GIVING Unit.
    LET body BE responseBody(get("https://example.com")).
    PERFORM println(pageTitle(body)).
END FUNCTION.
```

## License

Frottle is licensed under the
[GNU Affero General Public License v3.0 or later](LICENSE). See
[`NOTICE`](NOTICE) for notices covering work from others. The original
Rattle, AnTT, and x86-model artifacts remain in their respective folders with
their original licenses and notices.
