use std::io::{self, BufRead, Write};
use std::rc::Rc;

use crate::error::Error;
use crate::eval::{format_value, Builtin, BuiltinFn, EnvNode, Value};

fn define(env: &Rc<EnvNode>, name: &str, arity: usize, func: BuiltinFn) {
    let builtin = Rc::new(Builtin {
        name: name.to_string(),
        arity,
        args: Vec::new(),
        func,
        ctor_name: None,
    });
    env.define(name.to_string(), Value::Builtin(builtin));
}

pub fn install_builtins(env: &Rc<EnvNode>) {
    define(env, "print", 1, |args| {
        let s = format_value(&args[0], false);
        print!("{}", s);
        io::stdout()
            .flush()
            .map_err(|e| Error::new(format!("failed to write output: {}", e)))?;
        Ok(Value::Unit)
    });

    define(env, "println", 1, |args| {
        let s = format_value(&args[0], false);
        println!("{}", s);
        io::stdout()
            .flush()
            .map_err(|e| Error::new(format!("failed to write output: {}", e)))?;
        Ok(Value::Unit)
    });

    define(env, "show", 1, |args| {
        Ok(Value::String(format_value(&args[0], true)))
    });

    define(env, "not", 1, |args| match &args[0] {
        Value::Bool(b) => Ok(Value::Bool(!b)),
        other => Err(Error::new(format!(
            "not expects Bool, found {}",
            other.type_name()
        ))),
    });

    define(env, "strLength", 1, |args| match &args[0] {
        Value::String(s) => Ok(Value::Int(s.chars().count() as i64)),
        other => Err(Error::new(format!(
            "strLength expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "strConcat", 2, |args| match (&args[0], &args[1]) {
        (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
        _ => Err(Error::new("strConcat expects two Strings")),
    });

    define(env, "strAt", 2, |args| match (&args[0], &args[1]) {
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

    define(env, "strSlice", 3, |args| match (&args[0], &args[1], &args[2]) {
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

    define(env, "intToStr", 1, |args| match &args[0] {
        Value::Int(n) => Ok(Value::String(n.to_string())),
        other => Err(Error::new(format!(
            "intToStr expects Int, found {}",
            other.type_name()
        ))),
    });

    define(env, "strToInt", 1, |args| match &args[0] {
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

    define(env, "error", 1, |args| match &args[0] {
        Value::String(s) => Err(Error::new(s.clone())),
        other => Err(Error::new(format!(
            "error expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "readLine", 1, |args| match &args[0] {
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

    define(env, "readFile", 1, |args| match &args[0] {
        Value::String(path) => std::fs::read_to_string(path)
            .map(Value::String)
            .map_err(|e| Error::new(format!("failed to read {}: {}", path, e))),
        other => Err(Error::new(format!(
            "readFile expects String, found {}",
            other.type_name()
        ))),
    });

    define(env, "writeFile", 2, |args| match (&args[0], &args[1]) {
        (Value::String(path), Value::String(contents)) => std::fs::write(path, contents)
            .map(|_| Value::Unit)
            .map_err(|e| Error::new(format!("failed to write {}: {}", path, e))),
        _ => Err(Error::new("writeFile expects two Strings")),
    });
}
