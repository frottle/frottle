use std::io::{self, BufRead, Write};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::eval::{format_value, Builtin, BuiltinFn, EnvNode, Value};
use crate::memory::{SpaceRef, UpdateMode};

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
}
