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

#[test]
fn prefix_expressions_as_operands() {
    assert_eq!(eval_str("1 + if true { 2 } else { 3 }"), "3");
    assert_eq!(eval_str("if true { 1 } else { 2 } + 3"), "4");
    assert_eq!(eval_str("1 + { 2 }"), "3");
    assert_eq!(eval_str("match 1 { 1 => 2, _ => 3 } + 4"), "6");
}

#[test]
fn trailing_commas() {
    assert_eq!(eval_str("[1, 2,]"), "[1, 2]");
    assert_eq!(eval_str("(1, 2,)"), "(1, 2)");
    assert!(check_source("fn f<T,>(x: List<T,>) -> Int { length(x) }").is_ok());
}

#[test]
fn let_rec_requires_function() {
    assert!(check_source("fn main() -> Int { let rec x = x; x }").is_err());
    assert!(check_source("fn main() -> Int { let rec x = if true { 1 } else { x }; x }").is_err());
}

#[test]
fn refutable_patterns_rejected() {
    assert!(check_source("fn main() -> Int { let Some(x) = None; 0 }").is_err());
    assert!(check_source("fn f(Some(x): Option<Int>) -> Int { x }").is_err());
    assert!(check_source("fn f() -> Int { let g = |Some(x): Option<Int>| x; 0 }").is_err());
    let src = "enum Box<T> { Box(T) } fn main() -> Int { let Box(x) = Box(41); x + 1 }";
    assert_eq!(run_int(src), 42);
}

#[test]
fn main_signature_validated() {
    assert!(check_source("fn main(x: Int) -> Int { x }").is_err());
    assert!(check_source("const main: Int = 5;").is_err());
    assert_eq!(run_int("fn main() -> Int { 42 }"), 42);
}

#[test]
fn bidirectional_field_access() {
    let src = r#"
struct P { x: Int }
fn apply(f: fn(P) -> Int, p: P) -> Int { f(p) }
fn main() -> Int {
    let f: fn(P) -> Int = |p| p.x;
    let g = (|p| p.x : fn(P) -> Int);
    let h = apply(|p| p.x, P { x: 1 });
    f(P { x: 10 }) + g(P { x: 20 }) + h
}
"#;
    assert_eq!(run_int(src), 31);
}

#[test]
fn duplicate_declarations_rejected() {
    assert!(check_source("fn f(x: Int) -> Int { x } fn f(x: Int) -> Int { x }").is_err());
    assert!(check_source("fn f(x: Int, x: Int) -> Int { x }").is_err());
    assert!(check_source("const x: Int = 1; fn x() -> Int { 2 }").is_err());
}

#[test]
fn negative_int_patterns() {
    let src = "fn main() -> Int { match -1 { -1 => 1, _ => 0 } }";
    assert_eq!(run_int(src), 1);
}

#[test]
fn recursion_guard_returns_error() {
    let src = "fn loop(n: Int) -> Int { loop(n + 1) } fn main() -> Int { loop(0) }";
    let err = run_source(src).unwrap_err();
    assert!(err.message.contains("recursion depth limit"), "{}", err.message);
    assert_eq!(eval_str("length(range(1, 500))"), "500");
}

#[test]
fn deep_expression_is_rejected_cleanly() {
    let expr = vec!["1"; 5000].join(" + ");
    let err = eval_expression(&expr).unwrap_err();
    assert!(err.message.contains("nesting limit"), "{}", err.message);
}

#[test]
fn session_redefinition_is_safe() {
    let mut session = frottle::Session::new().unwrap();
    session
        .add_declarations("fn f(x: Int) -> Int { x + 1 }")
        .unwrap();
    session
        .add_declarations("fn g(x: Int) -> Int { f(x) * 2 }")
        .unwrap();
    session
        .add_declarations("fn f(x: String) -> String { x ++ \"!\" }")
        .unwrap();
    let (_, value) = session.eval_expr("g(1)").unwrap();
    assert_eq!(format_value(&value, true), "4");
    assert!(session.add_declarations("const bad: Int = 1 / 0;").is_err());
    let (_, value) = session.eval_expr("g(2)").unwrap();
    assert_eq!(format_value(&value, true), "6");
}

#[test]
fn memory_space_basic_diff_and_normal() {
    let src = r#"
fn main() -> String {
    let t = spaceNew((1, 2, 3));
    spaceUpdate(t, (1, 9, 3));
    let afterDiff = spaceRead(t);
    let wasDiff = spaceIsDiff(t);
    let depth = spaceDiffDepth(t);

    let n = spaceNew(1);
    spaceUpdate(n, 2);
    let afterNormal = spaceRead(n);
    let isDiffAfterNormal = spaceIsDiff(n);

    show((afterDiff, wasDiff, depth, afterNormal, isDiffAfterNormal))
}
"#;
    assert_eq!(
        run_source(src).map(|v| format_value(&v, true)).unwrap(),
        "\"((1, 9, 3), true, 1, 2, false)\""
    );
}

#[test]
fn memory_space_compaction_and_stats() {
    let src = r#"
fn bump(s: Space<(Int, Int)>, n: Int) -> Unit {
    if n > 10 {
        ()
    } else {
        spaceUpdate(s, (1, n));
        bump(s, n + 1)
    }
}

fn main() -> String {
    let s = spaceNew((1, 0));
    bump(s, 1);
    let value = spaceRead(s);
    let depth = spaceDiffDepth(s);
    show((value, depth, memoryStats(())))
}
"#;
    let out = run_source(src).map(|v| format_value(&v, false)).unwrap();
    assert!(out.contains("(1, 10)"), "{}", out);
    assert!(out.contains("compactions=1"), "{}", out);
    assert!(out.contains("diffUpdates=10"), "{}", out);
}

#[test]
fn memory_space_free_and_stale_handles() {
    let stale = r#"
fn main() -> String {
    let a = spaceNew(1);
    spaceFree(a);
    spaceRead(a)
}
"#;
    assert!(run_source(stale).is_err());

    let ok = r#"
fn main() -> String {
    let a = spaceNew(1);
    spaceFree(a);
    let aliveA = spaceAlive(a);
    let b = spaceNew(2);
    show((aliveA, spaceAlive(b), spaceRead(b), memoryStats(())))
}
"#;
    let out = run_source(ok).map(|v| format_value(&v, false)).unwrap();
    assert!(out.contains("false"), "{}", out);
    assert!(out.contains("reuses=1"), "{}", out);
}

#[test]
fn memory_space_record_and_enum_diff() {
    let src = r#"
struct P { x: Int, y: Int }
enum Box { Box(Int, Int) }

fn main() -> String {
    let p = spaceNew(P { x: 1, y: 2 });
    spaceUpdate(p, P { x: 1, y: 9 });
    let q = spaceRead(p);
    let box = spaceNew(Box(1, 2));
    spaceUpdate(box, Box(1, 9));
    show((q, spaceDiffDepth(p), spaceRead(box), spaceDiffDepth(box)))
}
"#;
    let out = run_source(src).map(|v| format_value(&v, false)).unwrap();
    assert!(out.contains("P { x: 1, y: 9 }"), "{}", out);
    assert!(out.contains("Box(1, 9)"), "{}", out);
    assert!(out.ends_with(", 1)"), "{}", out);
}

#[test]
fn float_literals_arithmetic_and_conversions() {
    assert_eq!(eval_str("1.5 + 2.5"), "4.0");
    assert_eq!(eval_str("7.0 / 2.0"), "3.5");
    assert_eq!(eval_str("2.0 * 3.0 - 1.0"), "5.0");
    assert_eq!(eval_str("1.5 < 2.0"), "true");
    assert_eq!(eval_str("intToFloat(3) + 0.5"), "3.5");
    assert_eq!(eval_str("floatToInt(3.9)"), "3");
    assert_eq!(eval_str("strToFloat(\"2.5\") * 2.0"), "5.0");
    assert_eq!(eval_str("floatToStr(1.25)"), "\"1.25\"");
    assert_eq!(eval_str("floatSqrt(9.0)"), "3.0");
    assert_eq!(eval_str("floatPow(2.0, 10.0)"), "1024.0");
}

#[test]
fn low_precision_float_formats() {
    assert_eq!(eval_str("fromF16(toF16(1.5))"), "1.5");
    assert_eq!(eval_str("fromBF16(toBF16(2.25))"), "2.25");
    assert_eq!(eval_str("fromFP8(toFP8(0.5))"), "0.5");
    assert_eq!(eval_str("fromF16(15360)"), "1.0");
    assert_eq!(eval_str("fromBF16(16256)"), "1.0");
    assert_eq!(eval_str("fromFP8(56)"), "1.0");
    assert_eq!(eval_str("erf(0.0)"), "0.0");
    assert_eq!(eval_str("erf(1.0) > 0.84 && erf(1.0) < 0.845"), "true");
    assert_eq!(eval_str("erfc(1.0) > 0.15 && erfc(1.0) < 0.16"), "true");
}

#[test]
fn quantized_math_helpers() {
    assert_eq!(eval_str("u8DotI8([1, 2, 3], [4, -5, 6])"), "12");
    assert_eq!(
        eval_str("dequantizeI8([-2, 0, 2], 0.5)"),
        "[-1.0, 0.0, 1.0]"
    );
    assert_eq!(
        eval_str("dequantizeU8([0, 128, 255], 0.5, 128)"),
        "[-64.0, 0.0, 63.5]"
    );
}

#[test]
fn subnormal_float_controls() {
    let src = r#"
fn main() -> String {
    setDenormalsAreZero(false);
    setFlushToZero(false);
    let x = strToFloat("1e-320");
    let before = x + 0.0 == 0.0;
    setDenormalsAreZero(true);
    let afterDaz = x + 0.0 == 0.0;
    setDenormalsAreZero(false);
    setFlushToZero(true);
    let afterFtz = x * 1.0 == 0.0;
    show((before, afterDaz, afterFtz, floatControlState(())))
}
"#;
    let out = run_source(src).map(|v| format_value(&v, false)).unwrap();
    assert_eq!(out, "(false, true, true, (true, false))");
}

#[test]
fn memory_mapped_file_builtins() {
    let src = r#"
fn main() -> String {
    let m = mapFile("examples/smoke.fr");
    let n = mappedLength(m);
    let head = mappedSlice(m, 0, 10);
    let first = mappedByteAt(m, 0);
    show((n > 0, head, first))
}
"#;
    let out = run_source(src).map(|v| format_value(&v, false)).unwrap();
    assert!(out.contains("true"), "{}", out);
    assert!(out.contains("// A smoke"), "{}", out);
    assert!(out.contains("47"), "{}", out);
}

#[test]
fn invisible_unicode_rejected() {
    assert!(check_source("// comment\u{200B}zero width").is_err());
    assert!(check_source("fn main() -> Int { 0 } // \u{202E}evil").is_err());
    assert!(check_source("fn main() -> String { \"a\u{FEFF}b\" }").is_err());
    assert!(check_source("// normal unicode: naïve café").is_ok());
}

#[test]
fn exhaustive_match_checking() {
    assert!(check_source("fn f(b: Bool) -> Int { match b { true => 1 } }").is_err());
    assert!(check_source("fn f(o: Option<Int>) -> Int { match o { Some(x) => x } }").is_err());
    assert!(check_source("fn f(b: Bool) -> Int { match b { true => 1, false => 0 } }").is_ok());
    assert!(check_source("fn f(o: Option<Int>) -> Int { match o { None => 0, Some(x) => x } }")
        .is_ok());
    assert!(check_source(
        "fn f(p: (Bool, Bool)) -> Int { match p { (true, _) => 1, (false, true) => 2 } }"
    )
    .is_err());
    assert!(check_source(
        "fn f(p: (Bool, Bool)) -> Int { match p { (true, _) => 1, (false, true) => 2, (false, false) => 3 } }"
    )
    .is_ok());
    assert!(check_source("fn f(x: Int) -> Int { match x { 0 => 1, 1 => 2, _ => 3 } }").is_ok());
    assert!(check_source("fn f(x: Int) -> Int { match x { 0 => 1 } }").is_err());
    assert!(check_source("fn f(b: Bool) -> Int { match b { _ => 0, true => 1 } }").is_err());
    assert!(check_source("fn f(b: Bool) -> Int { match b { true => 0, true => 1, false => 2 } }")
        .is_err());
    assert!(check_source("fn f<T>(x: T) -> Int { match x { _ => 0 } }").is_ok());
}

#[test]
fn command_and_parallelism_builtins() {
    assert_eq!(eval_str("runCommand(\"echo\", [\"hello\"])"), "\"hello\\n\"");
    assert_eq!(eval_str("availableParallelism(()) > 0"), "true");
}

#[test]
fn tcp_connect_and_roundtrip() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4];
        stream.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"ping");
        stream.write_all(b"pong").unwrap();
    });
    let src = format!(
        r#"{{ let c = tcpConnect("127.0.0.1", {}); tcpWrite(c, "ping"); let reply = tcpRead(c, 4); tcpClose(c); reply }}"#,
        port
    );
    let (_, value) = eval_expression(&src).unwrap();
    assert_eq!(format_value(&value, true), "\"pong\"");
    server.join().unwrap();
}

#[test]
fn c_abi_eval_and_free() {
    use std::ffi::{CStr, CString};
    let src = CString::new("1 + 2").unwrap();
    let ptr = unsafe { frottle::frottle_eval(src.as_ptr()) };
    assert!(!ptr.is_null());
    let out = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
    unsafe { frottle::frottle_free_string(ptr) };
    assert_eq!(out, "3 : Int");
    let bad = CString::new("1 + true").unwrap();
    let ptr = unsafe { frottle::frottle_eval(bad.as_ptr()) };
    let out = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
    unsafe { frottle::frottle_free_string(ptr) };
    assert!(out.starts_with("error:"), "{}", out);
}
