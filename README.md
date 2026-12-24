# Frottle

**Rattle, but functional.**

Frottle is a statically typed functional programming language with Rattle's
surface feel and verification-oriented design. Programming in Frottle is
called **frotting**. It keeps Rattle's Rust-like syntax — `fn`, `enum`,
`struct`, `match`, generics, attributes, and `requires`/`ensures` contracts —
and makes the core purely functional:

- immutable bindings and expression-oriented blocks;
- algebraic data types and exhaustive-style pattern matching;
- first-class functions, closures, and partial application;
- Hindley–Milner type inference with explicit generic signatures;
- recursive functions, local recursive bindings, and mutual recursion;
- runtime-checked `requires` and `ensures` contracts;
- a prelude with `List`, `Option`, `Result`, and common higher-order functions.

Frottle is implemented in Rust. It was guided by Stephen Diehl's
[*Write You a Haskell*](https://sdiehl.github.io/write-you-a-haskell/) and
starts from the ideas of Rattle: a small, fast, correctness-focused language.
The original Rattle, AnTT, and x86-model sources remain in `rattle/`, `antt/`,
and `x86-model/` for reference.

## Quick start

```sh
cargo build --release
cargo run --release -- run examples/smoke.fr
cargo run --release -- repl
```

You can also evaluate a single expression with the prelude loaded:

```sh
cargo run --release -- eval 'map(|x: Int| x * 2, [1, 2, 3])'
# [2, 4, 6] : List Int
```

Typecheck a file without running it:

```sh
cargo run --release -- check examples/smoke.fr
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
(`Leaf`, `Node(...)`), or qualified (`Tree::Leaf`).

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

### Lists

List literals and list patterns are shorthand for `List::Nil` and
`List::Cons`:

```frottle
let xs = [1, 2, 3];
let ys = match xs {
    [] => 0,
    [x] => x,
    [x, y] => x + y,
    _ => -1,
};
```

### Contracts and attributes

Frottle parses Rattle-style attributes (`#[total]`, `#[never_panics]`,
`#[unconfined]`, `#[derive(...)]`) and contract clauses. Contracts are
currently enforced dynamically at run time; static proof obligations in the
style of Rattle are on the roadmap.

## CLI

```
frottle run <file.fr>        Typecheck and run a Frottle program
frottle check <file.fr>      Typecheck a Frottle program
frottle eval <expression>    Evaluate an expression with the prelude
frottle repl                 Start an interactive session
frottle version              Print the version
frottle help                 Show help
```

## Status

Implemented:

- lexer, parser, AST, and source spans;
- Hindley–Milner inference with let-polymorphism and explicit generic
  signatures checked parametrically;
- enums with tuple fields, structs with records and field access, tuples,
  lists, closures, curried calls, partial application;
- pattern matching, blocks, `let`/`let rec`, recursion and mutual recursion;
- runtime-checked `requires`/`ensures` contracts;
- prelude, REPL, and `run`/`check`/`eval` commands.

Not yet implemented:

- static contract proofs / AnTT integration;
- exhaustiveness and redundancy checking for `match`;
- modules, traits, and `impl` blocks;
- tail-call optimization and native code generation;
- a formatter and package manager.

## Testing

```sh
cargo test
```

## License

Frottle is licensed under the
[GNU Affero General Public License v3.0 or later](LICENSE). See
[`NOTICE`](NOTICE) for notices covering work from others. The original
Rattle, AnTT, and x86-model artifacts remain in their respective folders with
their original licenses and notices.
