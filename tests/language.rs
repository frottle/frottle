use frottle::eval::{format_value, Value};
use frottle::{check_source, eval_expression, run_source};

fn eval_str(src: &str) -> String {
    let (_, value) = eval_expression(src).unwrap_or_else(|e| panic!("{}: {}", src, e));
    format_value(&value, true)
}

fn run_int(src: &str) -> i64 {
    match run_source(src).unwrap_or_else(|e| panic!("{}", e)) {
        Value::Int(n) => n,
        other => panic!("expected Int, got {}", format_value(&other, true)),
    }
}

#[test]
fn arithmetic_and_precedence() {
    assert_eq!(eval_str("1 + 2 * 3"), "7");
    assert_eq!(eval_str("(1 + 2) * 3"), "9");
    assert_eq!(eval_str("10 - 3 - 2"), "5");
    assert_eq!(eval_str("10 / 3"), "3");
    assert_eq!(eval_str("10 % 3"), "1");
    assert_eq!(eval_str("-5 + 2"), "-3");
}

#[test]
fn booleans_and_comparisons() {
    assert_eq!(eval_str("1 < 2 && 3 >= 3"), "true");
    assert_eq!(eval_str("false || !false"), "true");
    assert_eq!(eval_str("1 == 1 && 1 != 2"), "true");
    assert_eq!(eval_str("\"a\" ++ \"b\""), "\"ab\"");
}

#[test]
fn lists_and_prelude() {
    assert_eq!(eval_str("[1, 2, 3]"), "[1, 2, 3]");
    assert_eq!(eval_str("length([1, 2, 3])"), "3");
    assert_eq!(eval_str("reverse([1, 2, 3])"), "[3, 2, 1]");
    assert_eq!(eval_str("map(|x: Int| x * 2, [1, 2, 3])"), "[2, 4, 6]");
    assert_eq!(eval_str("filter(|x: Int| x > 1, [1, 2, 3])"), "[2, 3]");
    assert_eq!(eval_str("sum(range(1, 5))"), "15");
    assert_eq!(eval_str("head([1, 2])"), "Some(1)");
    assert_eq!(eval_str("head([])"), "None");
}

#[test]
fn functions_recursion_and_closures() {
    let src = r#"
fn fact(n: Int) -> Int {
    if n <= 1 { 1 } else { n * fact(n - 1) }
}

fn main() -> Int {
    let double = |x: Int| x * 2;
    let add = |a: Int, b: Int| a + b;
    fact(5) + double(3) + add(1, 2)
}
"#;
    assert_eq!(run_int(src), 129);
}

#[test]
fn partial_application() {
    let src = r#"
fn add(a: Int, b: Int) -> Int { a + b }
fn main() -> Int {
    let inc = add(1);
    inc(41)
}
"#;
    assert_eq!(run_int(src), 42);
}

#[test]
fn let_polymorphism() {
    let src = r#"
fn main() -> Int {
    let id = |x| x;
    let a = id(10);
    let b = id(true);
    if b { a } else { 0 }
}
"#;
    assert_eq!(run_int(src), 10);
}

#[test]
fn enums_and_pattern_matching() {
    let src = r#"
enum Tree<T> {
    Leaf,
    Node(Tree<T>, T, Tree<T>),
}

fn size<T>(t: Tree<T>) -> Int {
    match t {
        Leaf => 0,
        Node(l, _, r) => 1 + size(l) + size(r),
    }
}

fn main() -> Int {
    let t = Node(Node(Leaf, 1, Leaf), 2, Leaf);
    size(t)
}
"#;
    assert_eq!(run_int(src), 2);
}

#[test]
fn structs_and_fields() {
    let src = r#"
struct Point {
    x: Int,
    y: Int,
}

fn norm2(p: Point) -> Int {
    p.x * p.x + p.y * p.y
}

fn main() -> Int {
    let p = Point { x: 3, y: 4 };
    norm2(p)
}
"#;
    assert_eq!(run_int(src), 25);
}

#[test]
fn tuples_and_field_access() {
    assert_eq!(eval_str("(1, true).0"), "1");
    assert_eq!(eval_str("(1, true).1"), "true");
}

#[test]
fn mutual_recursion() {
    let src = r#"
fn isEven(n: Int) -> Bool {
    if n == 0 { true } else { isOdd(n - 1) }
}

fn isOdd(n: Int) -> Bool {
    if n == 0 { false } else { isEven(n - 1) }
}

fn main() -> Int {
    if isEven(10) && isOdd(7) { 1 } else { 0 }
}
"#;
    assert_eq!(run_int(src), 1);
}

#[test]
fn contracts_runtime_checks() {
    let ok = r#"
fn safeDiv(a: Int, b: Int) -> Int
    requires { b != 0 }
    ensures { result * b == a || a / b == result }
{
    a / b
}

fn main() -> Int {
    safeDiv(10, 2)
}
"#;
    assert_eq!(run_int(ok), 5);

    let bad_req = r#"
fn f(n: Int) -> Int
    requires { n > 0 }
{
    n
}

fn main() -> Int {
    f(-1)
}
"#;
    let err = run_source(bad_req).unwrap_err();
    assert!(err.message.contains("requires"), "{}", err.message);

    let bad_ens = r#"
fn f(n: Int) -> Int
    ensures { result > n }
{
    n
}

fn main() -> Int {
    f(1)
}
"#;
    let err = run_source(bad_ens).unwrap_err();
    assert!(err.message.contains("ensures"), "{}", err.message);
}

#[test]
fn type_errors() {
    assert!(check_source("fn f(x: Int) -> Bool { x }").is_err());
    assert!(check_source("fn f(x: Int) -> Int { y }").is_err());
    assert!(check_source("fn f<T>(x: T) -> Int { x }").is_err());
    assert!(check_source("fn f(x: Missing) -> Int { 1 }").is_err());
    assert!(check_source("fn f(x: Int) -> Int { x + true }").is_err());
    assert!(check_source("fn f(x: Int) -> Int { [1, true] }").is_err());
    assert!(check_source("struct P { x: Int } fn f() -> P { P { y: 1 } }").is_err());
    assert!(check_source("struct P { x: Int } fn f() -> P { P {} }").is_err());
}

#[test]
fn annotations_and_generics() {
    assert_eq!(eval_str("(1 : Int) + 1"), "2");
    let src = r#"
fn identity<T>(x: T) -> T { x }

fn main() -> Int {
    identity(42)
}
"#;
    assert_eq!(run_int(src), 42);
}

#[test]
fn generic_constructors_are_polymorphic() {
    let src = r#"
fn main() -> Int {
    let a: Option<Int> = Some(1);
    let b: Option<Bool> = Some(true);
    match (a, b) {
        (Some(x), Some(y)) => if y { x } else { 0 },
        _ => 0,
    }
}
"#;
    assert_eq!(run_int(src), 1);
}

#[test]
fn let_destructuring() {
    let src = r#"
fn main() -> Int {
    let (a, b) = (2, 3);
    a * b
}
"#;
    assert_eq!(run_int(src), 6);
}

#[test]
fn local_recursion() {
    let src = r#"
fn main() -> Int {
    let rec fact = |n: Int| if n <= 1 { 1 } else { n * fact(n - 1) };
    fact(5)
}
"#;
    assert_eq!(run_int(src), 120);
}

#[test]
fn strings_and_show() {
    assert_eq!(eval_str("strLength(\"hello\")"), "5");
    assert_eq!(eval_str("strAt(\"hello\", 1)"), "\"e\"");
    assert_eq!(eval_str("strSlice(\"hello\", 1, 4)"), "\"ell\"");
    assert_eq!(eval_str("intToStr(123)"), "\"123\"");
    assert_eq!(eval_str("strToInt(\"123\")"), "123");
    assert_eq!(eval_str("show([1, 2])"), "\"[1, 2]\"");
}

#[test]
fn runtime_errors() {
    assert!(eval_expression("1 / 0").is_err());
    assert!(eval_expression("strAt(\"a\", 5)").is_err());
}
