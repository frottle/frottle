use std::io::{self, BufRead, Write};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::eval::{format_value, Builtin, BuiltinFn, EnvNode, Value};
use crate::memory::{SpaceRef, UpdateMode};
use crate::span::Span;

fn define(env: &Arc<EnvNode>, name: &str, arity: usize, func: BuiltinFn) {
    let builtin = Arc::new(Builtin {
        name: name.to_string(),
        arity,
        args: Vec::new(),
        func,
        ctor_name: None,
    });
    env.define(name.to_string(), Value::Builtin(builtin));
}

fn space_arg(value: &Value) -> Result<SpaceRef> {
    match value {
        Value::Space(handle) => Ok(*handle),
        other => Err(Error::new(format!(
            "expected Space, found {}",
            other.type_name()
        ))),
    }
}

fn float_arg(value: &Value) -> Result<f64> {
    match value {
        Value::Float(f) => Ok(*f),
        other => Err(Error::new(format!(
            "expected Float, found {}",
            other.type_name()
        ))),
    }
}

fn int_arg(value: &Value) -> Result<i64> {
    match value {
        Value::Int(n) => Ok(*n),
        other => Err(Error::new(format!(
            "expected Int, found {}",
            other.type_name()
        ))),
    }
}

fn string_arg(value: &Value) -> Result<&str> {
    match value {
        Value::String(s) => Ok(s.as_str()),
        other => Err(Error::new(format!(
            "expected String, found {}",
            other.type_name()
        ))),
    }
}

fn bool_arg(value: &Value) -> Result<bool> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(Error::new(format!(
            "expected Bool, found {}",
            other.type_name()
        ))),
    }
}

fn mapped_arg(value: &Value) -> Result<Arc<crate::sys::MappedFile>> {
    match value {
        Value::Mapped(m) => Ok(m.clone()),
        other => Err(Error::new(format!(
            "expected Mapped, found {}",
            other.type_name()
        ))),
    }
}

fn list_values(value: &Value) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut current = value;
    loop {
        match current {
            Value::Data(name, fields) if name == "List::Nil" && fields.is_empty() => {
                return Ok(out)
            }
            Value::Data(name, fields) if name == "List::Cons" && fields.len() == 2 => {
                out.push(fields[0].clone());
                current = &fields[1];
            }
            other => {
                return Err(Error::new(format!(
                    "expected List, found {}",
                    other.type_name()
                )))
            }
        }
    }
}

fn list_from_values(values: Vec<Value>) -> Value {
    let mut acc = Value::Data("List::Nil".to_string(), Arc::new(Vec::new()));
    for value in values.into_iter().rev() {
        acc = Value::Data("List::Cons".to_string(), Arc::new(vec![value, acc]));
    }
    acc
}

fn unary_float(
    ev: &mut crate::eval::Evaluator,
    args: Vec<Value>,
    f: impl FnOnce(f64) -> f64,
) -> Result<Value> {
    let x = ev.float_control.input(float_arg(&args[0])?);
    Ok(Value::Float(ev.float_control.output(f(x))))
}

pub fn install_builtins(env: &Arc<EnvNode>) {
    define(env, "print", 1, |_ev, args| {
        let s = format_value(&args[0], false);
        print!("{}", s);
        io::stdout()
            .flush()
            .map_err(|e| Error::new(format!("failed to write output: {}", e)))?;
        Ok(Value::Unit)
    });

    define(env, "println", 1, |_ev, args| {
        let s = format_value(&args[0], false);
        println!("{}", s);
        io::stdout()
            .flush()
            .map_err(|e| Error::new(format!("failed to write output: {}", e)))?;
        Ok(Value::Unit)
    });

    define(env, "show", 1, |_ev, args| {
        Ok(Value::String(format_value(&args[0], true)))
    });

    define(env, "not", 1, |_ev, args| match &args[0] {
        Value::Bool(b) => Ok(Value::Bool(!b)),
        other => Err(Error::new(format!(
            "not expects Bool, found {}",
            other.type_name()
        ))),
    });

    define(env, "strLength", 1, |_ev, args| match &args[0] {
        Value::String(s) => Ok(Value::Int(s.chars().count() as i64)),
        other => Err(Error::new(format!(
            "strLength expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "strConcat", 2, |_ev, args| match (&args[0], &args[1]) {
        (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
        _ => Err(Error::new("strConcat expects two Strings")),
    });

    define(env, "strAt", 2, |_ev, args| match (&args[0], &args[1]) {
        (Value::String(s), Value::Int(i)) => {
            if *i < 0 {
                return Err(Error::new("strAt index must not be negative"));
            }
            match s.chars().nth(*i as usize) {
                Some(c) => Ok(Value::String(c.to_string())),
                None => Err(Error::new(format!(
                    "strAt index {} is out of bounds for string of length {}",
                    i,
                    s.chars().count()
                ))),
            }
        }
        _ => Err(Error::new("strAt expects a String and an Int")),
    });

    define(env, "strSlice", 3, |_ev, args| match (&args[0], &args[1], &args[2]) {
        (Value::String(s), Value::Int(start), Value::Int(end)) => {
            let chars: Vec<char> = s.chars().collect();
            if *start < 0 || *end < *start || *end as usize > chars.len() {
                return Err(Error::new(format!(
                    "strSlice range {}..{} is out of bounds for string of length {}",
                    start,
                    end,
                    chars.len()
                )));
            }
            let out: String = chars[*start as usize..*end as usize].iter().collect();
            Ok(Value::String(out))
        }
        _ => Err(Error::new("strSlice expects a String and two Ints")),
    });

    define(env, "intToStr", 1, |_ev, args| match &args[0] {
        Value::Int(n) => Ok(Value::String(n.to_string())),
        other => Err(Error::new(format!(
            "intToStr expects Int, found {}",
            other.type_name()
        ))),
    });

    define(env, "strToInt", 1, |_ev, args| match &args[0] {
        Value::String(s) => s
            .trim()
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| Error::new(format!("strToInt cannot parse {:?}", s))),
        other => Err(Error::new(format!(
            "strToInt expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "error", 1, |_ev, args| match &args[0] {
        Value::String(s) => Err(Error::new(s.clone())),
        other => Err(Error::new(format!(
            "error expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "readLine", 1, |_ev, args| match &args[0] {
        Value::Unit => {
            let stdin = io::stdin();
            let mut line = String::new();
            let n = stdin
                .lock()
                .read_line(&mut line)
                .map_err(|e| Error::new(format!("failed to read input: {}", e)))?;
            if n == 0 {
                Ok(Value::String(String::new()))
            } else {
                while line.ends_with('\n') || line.ends_with('\r') {
                    line.pop();
                }
                Ok(Value::String(line))
            }
        }
        other => Err(Error::new(format!(
            "readLine expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "readFile", 1, |_ev, args| match &args[0] {
        Value::String(path) => std::fs::read_to_string(path)
            .map(Value::String)
            .map_err(|e| Error::new(format!("failed to read {}: {}", path, e))),
        other => Err(Error::new(format!(
            "readFile expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "writeFile", 2, |_ev, args| match (&args[0], &args[1]) {
        (Value::String(path), Value::String(contents)) => std::fs::write(path, contents)
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("failed to write {}: {}", path, e))),
        _ => Err(Error::new("writeFile expects two Strings")),
    });

    // --- Diff-based memory management builtins -----------------------------

    define(env, "spaceNew", 1, |ev, args| {
        Ok(Value::Space(ev.memory.alloc(args[0].clone())))
    });

    define(env, "spaceRead", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory.read(handle)
    });

    define(env, "spaceUpdate", 2, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory
            .update(handle, args[1].clone(), UpdateMode::Auto)?;
        Ok(Value::Unit)
    });

    define(env, "spaceUpdateNormal", 2, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory
            .update(handle, args[1].clone(), UpdateMode::ForceNormal)?;
        Ok(Value::Unit)
    });

    define(env, "spaceUpdateDiff", 2, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory
            .update(handle, args[1].clone(), UpdateMode::ForceDiff)?;
        Ok(Value::Unit)
    });

    define(env, "spaceCompact", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory.compact(handle)?;
        Ok(Value::Unit)
    });

    define(env, "spaceFree", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        ev.memory.free(handle)?;
        Ok(Value::Unit)
    });

    define(env, "spaceAlive", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        Ok(Value::Bool(ev.memory.alive(handle)))
    });

    define(env, "spaceDiffDepth", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        Ok(Value::Int(ev.memory.diff_depth(handle)? as i64))
    });

    define(env, "spaceIsDiff", 1, |ev, args| {
        let handle = space_arg(&args[0])?;
        Ok(Value::Bool(ev.memory.is_diff(handle)?))
    });

    define(env, "memoryStats", 1, |ev, args| match &args[0] {
        Value::Unit => Ok(Value::String(ev.memory.stats_summary())),
        other => Err(Error::new(format!(
            "memoryStats expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "memoryResetStats", 1, |ev, args| match &args[0] {
        Value::Unit => {
            ev.memory.reset_stats();
            Ok(Value::Unit)
        }
        other => Err(Error::new(format!(
            "memoryResetStats expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "forever", 1, |ev, args| {
        let f = args[0].clone();
        if !f.is_function() {
            return Err(Error::new(format!(
                "forever expects a function, found {}",
                f.type_name()
            )));
        }
        loop {
            ev.apply(f.clone(), Value::Unit, Span::default())?;
        }
    });

    define(env, "whileLoop", 2, |ev, args| {
        let cond = args[0].clone();
        let body = args[1].clone();
        if !cond.is_function() || !body.is_function() {
            return Err(Error::new("whileLoop expects two functions"));
        }
        loop {
            match ev.apply(cond.clone(), Value::Unit, Span::default())? {
                Value::Bool(true) => {
                    ev.apply(body.clone(), Value::Unit, Span::default())?;
                }
                Value::Bool(false) => return Ok(Value::Unit),
                other => {
                    return Err(Error::new(format!(
                        "whileLoop condition must be Bool, found {}",
                        other.type_name()
                    )))
                }
            }
        }
    });

    define(env, "strChars", 1, |_ev, args| {
        let s = string_arg(&args[0])?;
        let chars: Vec<Value> = s.chars().map(|c| Value::String(c.to_string())).collect();
        Ok(list_from_values(chars))
    });

    define(env, "splitLines", 1, |_ev, args| {
        let s = string_arg(&args[0])?;
        let lines: Vec<Value> = s.lines().map(|l| Value::String(l.to_string())).collect();
        Ok(list_from_values(lines))
    });

    define(env, "strContains", 2, |_ev, args| match (&args[0], &args[1]) {
        (Value::String(haystack), Value::String(needle)) => {
            Ok(Value::Bool(haystack.contains(needle.as_str())))
        }
        _ => Err(Error::new("strContains expects two Strings")),
    });

    define(env, "strStartsWith", 2, |_ev, args| match (&args[0], &args[1]) {
        (Value::String(s), Value::String(prefix)) => {
            Ok(Value::Bool(s.starts_with(prefix.as_str())))
        }
        _ => Err(Error::new("strStartsWith expects two Strings")),
    });

    define(env, "charCode", 1, |_ev, args| {
        let s = string_arg(&args[0])?;
        s.chars()
            .next()
            .map(|c| Value::Int(c as i64))
            .ok_or_else(|| Error::new("charCode expects a non-empty string"))
    });

    // --- Float, low-precision formats, subnormal control, quantized math ---

    define(env, "floatToStr", 1, |_ev, args| {
        let x = float_arg(&args[0])?;
        Ok(Value::String(format!("{:?}", x)))
    });

    define(env, "strToFloat", 1, |_ev, args| {
        let s = string_arg(&args[0])?;
        s.trim()
            .parse::<f64>()
            .map(Value::Float)
            .map_err(|_| Error::new(format!("strToFloat cannot parse {:?}", s)))
    });

    define(env, "intToFloat", 1, |_ev, args| {
        Ok(Value::Float(int_arg(&args[0])? as f64))
    });

    define(env, "floatToInt", 1, |_ev, args| {
        let f = float_arg(&args[0])?;
        let t = f.trunc();
        if !t.is_finite()
            || !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&t)
        {
            return Err(Error::new("floatToInt value is out of Int range"));
        }
        Ok(Value::Int(t as i64))
    });

    define(env, "setFlushToZero", 1, |ev, args| {
        ev.float_control.ftz = bool_arg(&args[0])?;
        Ok(Value::Unit)
    });

    define(env, "setDenormalsAreZero", 1, |ev, args| {
        ev.float_control.daz = bool_arg(&args[0])?;
        Ok(Value::Unit)
    });

    define(env, "floatControlState", 1, |ev, args| match &args[0] {
        Value::Unit => Ok(Value::Tuple(vec![
            Value::Bool(ev.float_control.ftz),
            Value::Bool(ev.float_control.daz),
        ])),
        other => Err(Error::new(format!(
            "floatControlState expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "floatSqrt", 1, |ev, args| {
        unary_float(ev, args, f64::sqrt)
    });
    define(env, "floatExp", 1, |ev, args| {
        unary_float(ev, args, f64::exp)
    });
    define(env, "floatLog", 1, |ev, args| {
        unary_float(ev, args, f64::ln)
    });
    define(env, "floatTanh", 1, |ev, args| {
        unary_float(ev, args, f64::tanh)
    });
    define(env, "floatSin", 1, |ev, args| {
        unary_float(ev, args, f64::sin)
    });
    define(env, "floatCos", 1, |ev, args| {
        unary_float(ev, args, f64::cos)
    });
    define(env, "erf", 1, |ev, args| {
        unary_float(ev, args, crate::numeric::erf)
    });
    define(env, "erfc", 1, |ev, args| {
        unary_float(ev, args, crate::numeric::erfc)
    });
    define(env, "floatPow", 2, |ev, args| {
        let a = ev.float_control.input(float_arg(&args[0])?);
        let b = ev.float_control.input(float_arg(&args[1])?);
        Ok(Value::Float(ev.float_control.output(a.powf(b))))
    });

    define(env, "toF16", 1, |_ev, args| {
        Ok(Value::Int(
            crate::numeric::f32_to_f16_bits(float_arg(&args[0])? as f32) as i64,
        ))
    });
    define(env, "fromF16", 1, |_ev, args| {
        let bits = int_arg(&args[0])?;
        if !(0..=0xFFFF).contains(&bits) {
            return Err(Error::new("fromF16 expects a 16-bit unsigned bit pattern"));
        }
        Ok(Value::Float(crate::numeric::f16_to_f32(bits as u16) as f64))
    });
    define(env, "toBF16", 1, |_ev, args| {
        Ok(Value::Int(
            crate::numeric::f32_to_bf16_bits(float_arg(&args[0])? as f32) as i64,
        ))
    });
    define(env, "fromBF16", 1, |_ev, args| {
        let bits = int_arg(&args[0])?;
        if !(0..=0xFFFF).contains(&bits) {
            return Err(Error::new("fromBF16 expects a 16-bit unsigned bit pattern"));
        }
        Ok(Value::Float(crate::numeric::bf16_to_f32(bits as u16) as f64))
    });
    define(env, "toFP8", 1, |_ev, args| {
        Ok(Value::Int(
            crate::numeric::f32_to_fp8_bits(float_arg(&args[0])? as f32) as i64,
        ))
    });
    define(env, "fromFP8", 1, |_ev, args| {
        let bits = int_arg(&args[0])?;
        if !(0..=0xFF).contains(&bits) {
            return Err(Error::new("fromFP8 expects an 8-bit unsigned bit pattern"));
        }
        Ok(Value::Float(crate::numeric::fp8_to_f32(bits as u8) as f64))
    });

    define(env, "dequantizeU8", 3, |_ev, args| {
        let xs = list_values(&args[0])?;
        let scale = float_arg(&args[1])?;
        let zero = int_arg(&args[2])?;
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            let q = int_arg(&x)?;
            if !(0..=255).contains(&q) {
                return Err(Error::new(format!(
                    "dequantizeU8 expects bytes 0..=255, found {}",
                    q
                )));
            }
            out.push(Value::Float(((q - zero) as f64) * scale));
        }
        Ok(list_from_values(out))
    });

    define(env, "dequantizeI8", 2, |_ev, args| {
        let xs = list_values(&args[0])?;
        let scale = float_arg(&args[1])?;
        let mut out = Vec::with_capacity(xs.len());
        for x in xs {
            let q = int_arg(&x)?;
            if !(-128..=127).contains(&q) {
                return Err(Error::new(format!(
                    "dequantizeI8 expects signed bytes -128..=127, found {}",
                    q
                )));
            }
            out.push(Value::Float((q as f64) * scale));
        }
        Ok(list_from_values(out))
    });

    define(env, "u8DotI8", 2, |_ev, args| {
        let xs = list_values(&args[0])?;
        let ys = list_values(&args[1])?;
        if xs.len() != ys.len() {
            return Err(Error::new(format!(
                "u8DotI8 expects equal-length lists, found {} and {}",
                xs.len(),
                ys.len()
            )));
        }
        let mut acc: i32 = 0;
        for (x, y) in xs.iter().zip(ys.iter()) {
            let a = int_arg(x)?;
            let b = int_arg(y)?;
            if !(0..=255).contains(&a) {
                return Err(Error::new(format!(
                    "u8DotI8 expects unsigned bytes 0..=255, found {}",
                    a
                )));
            }
            if !(-128..=127).contains(&b) {
                return Err(Error::new(format!(
                    "u8DotI8 expects signed bytes -128..=127, found {}",
                    b
                )));
            }
            let ua = (a as u8) as i32;
            let sb = (b as i8) as i32;
            acc = acc.wrapping_add(ua.wrapping_mul(sb));
        }
        Ok(Value::Int(acc as i64))
    });

    // --- Memory mapping, sockets, processes, and CPU topology --------------

    define(env, "mapFile", 1, |_ev, args| {
        let path = string_arg(&args[0])?;
        crate::sys::MappedFile::open(path)
            .map(Value::Mapped)
            .map_err(|e| Error::new(format!("mapFile {} failed: {}", path, e)))
    });

    define(env, "mappedLength", 1, |_ev, args| {
        Ok(Value::Int(mapped_arg(&args[0])?.len() as i64))
    });

    define(env, "mappedSlice", 3, |_ev, args| {
        let m = mapped_arg(&args[0])?;
        let start = int_arg(&args[1])?;
        let end = int_arg(&args[2])?;
        if start < 0 || end < start || end as usize > m.len() {
            return Err(Error::new(format!(
                "mappedSlice range {}..{} is out of bounds for mapping of length {}",
                start,
                end,
                m.len()
            )));
        }
        let bytes = &m.bytes()[start as usize..end as usize];
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::new("mappedSlice range is not valid UTF-8"))?;
        Ok(Value::String(text.to_string()))
    });

    define(env, "mappedByteAt", 2, |_ev, args| {
        let m = mapped_arg(&args[0])?;
        let idx = int_arg(&args[1])?;
        if idx < 0 {
            return Err(Error::new("mappedByteAt index must not be negative"));
        }
        m.byte_at(idx as usize)
            .map(|b| Value::Int(b as i64))
            .ok_or_else(|| {
                Error::new(format!(
                    "mappedByteAt index {} is out of bounds for mapping of length {}",
                    idx,
                    m.len()
                ))
            })
    });

    define(env, "mlockMapped", 1, |_ev, args| {
        mapped_arg(&args[0])?
            .lock()
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("mlockMapped failed: {}", e)))
    });

    define(env, "munlockMapped", 1, |_ev, args| {
        mapped_arg(&args[0])?
            .unlock()
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("munlockMapped failed: {}", e)))
    });

    define(env, "madviseMapped", 2, |_ev, args| {
        let m = mapped_arg(&args[0])?;
        let advice = int_arg(&args[1])?;
        m.advise(advice as i32)
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("madviseMapped failed: {}", e)))
    });

    define(env, "numaBindMapped", 2, |_ev, args| {
        let m = mapped_arg(&args[0])?;
        let node = int_arg(&args[1])?;
        if node < 0 {
            return Err(Error::new("numaBindMapped expects a non-negative node"));
        }
        m.bind_node(node as usize)
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("numaBindMapped failed: {}", e)))
    });

    define(env, "readFileDirect", 1, |_ev, args| {
        let path = string_arg(&args[0])?;
        crate::sys::read_file_direct(path)
            .map(|bytes| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
            .map_err(|e| Error::new(format!("readFileDirect {} failed: {}", path, e)))
    });

    define(env, "tcpListen", 1, |ev, args| {
        let port = int_arg(&args[0])?;
        let id = ev
            .net
            .listen_on("127.0.0.1", port)
            .map_err(Error::new)?;
        Ok(Value::Int(id))
    });

    define(env, "tcpListenOn", 2, |ev, args| {
        let host = string_arg(&args[0])?.to_string();
        let port = int_arg(&args[1])?;
        let id = ev.net.listen_on(&host, port).map_err(Error::new)?;
        Ok(Value::Int(id))
    });

    define(env, "tcpLocalPort", 1, |ev, args| {
        let id = int_arg(&args[0])?;
        let port = ev.net.local_port(id).map_err(Error::new)?;
        Ok(Value::Int(port))
    });

    define(env, "tcpAccept", 1, |ev, args| {
        let id = int_arg(&args[0])?;
        let client = ev.net.accept(id).map_err(Error::new)?;
        Ok(Value::Int(client))
    });

    define(env, "tcpConnect", 2, |ev, args| {
        let host = string_arg(&args[0])?.to_string();
        let port = int_arg(&args[1])?;
        let id = ev.net.connect(&host, port).map_err(Error::new)?;
        Ok(Value::Int(id))
    });

    define(env, "tcpRead", 2, |ev, args| {
        let id = int_arg(&args[0])?;
        let max_bytes = int_arg(&args[1])?;
        ev.net.read(id, max_bytes).map(Value::String).map_err(Error::new)
    });

    define(env, "tcpWrite", 2, |ev, args| {
        let id = int_arg(&args[0])?;
        let data = string_arg(&args[1])?.to_string();
        ev.net.write(id, &data).map(|_| Value::Unit).map_err(Error::new)
    });

    define(env, "tcpClose", 1, |ev, args| {
        let id = int_arg(&args[0])?;
        ev.net.close(id).map(|_| Value::Unit).map_err(Error::new)
    });

    define(env, "tcpSetZeroCopy", 2, |ev, args| {
        let id = int_arg(&args[0])?;
        let enable = bool_arg(&args[1])?;
        ev.net
            .set_zero_copy(id, enable)
            .map(|_| Value::Unit)
            .map_err(Error::new)
    });

    define(env, "envVar", 1, |_ev, args| {
        let name = string_arg(&args[0])?;
        Ok(Value::String(std::env::var(name).unwrap_or_default()))
    });

    define(env, "argCount", 1, |ev, args| match &args[0] {
        Value::Unit => Ok(Value::Int(ev.args.len() as i64)),
        other => Err(Error::new(format!(
            "argCount expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "argAt", 1, |ev, args| {
        let i = int_arg(&args[0])?;
        if i < 0 || i as usize >= ev.args.len() {
            return Err(Error::new(format!("argAt index {} is out of range", i)));
        }
        Ok(Value::String(ev.args[i as usize].clone()))
    });

    define(env, "runCommand", 2, |_ev, args| {
        let cmd = string_arg(&args[0])?;
        let items = list_values(&args[1])?;
        let mut argv = Vec::with_capacity(items.len());
        for item in &items {
            argv.push(string_arg(item)?.to_string());
        }
        let output = std::process::Command::new(cmd)
            .args(&argv)
            .output()
            .map_err(|e| Error::new(format!("runCommand `{}` failed to start: {}", cmd, e)))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::new(format!(
                "runCommand `{}` exited with {}: {}",
                cmd,
                output.status,
                stderr.trim()
            )));
        }
        Ok(Value::String(
            String::from_utf8_lossy(&output.stdout).into_owned(),
        ))
    });

    define(env, "nowNanos", 1, |_ev, args| match &args[0] {
        Value::Unit => {
            let ns = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(0);
            Ok(Value::Int(ns))
        }
        other => Err(Error::new(format!(
            "nowNanos expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "availableParallelism", 1, |_ev, args| match &args[0] {
        Value::Unit => {
            let n = std::thread::available_parallelism()
                .map(|n| n.get() as i64)
                .unwrap_or(1);
            Ok(Value::Int(n))
        }
        other => Err(Error::new(format!(
            "availableParallelism expects Unit, found {}",
            other.type_name()
        ))),
    });

    define(env, "pinCpu", 1, |_ev, args| {
        let cpu = int_arg(&args[0])?;
        if cpu < 0 {
            return Err(Error::new("pinCpu expects a non-negative CPU index"));
        }
        crate::sys::pin_cpu(cpu as usize)
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("pinCpu {} failed: {}", cpu, e)))
    });
}
