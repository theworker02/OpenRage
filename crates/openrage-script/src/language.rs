// Syntax is the only law consistently enforced in this town.
//! OpenScript, an internal source language for OpenRage-authored programs.
//!
//! The language is intentionally small and private to this repository. It compiles
//! to [`ScriptProgram`], and checks calls against the pinned native signature
//! registry. It is not a YSC parser, decompiler, or validator for retail scripts.

use crate::{Op, ScriptProgram, Value};
use openrage_natives::{NativeRegistry, NativeType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for CompileError {}

/// Compiles the internal OpenScript syntax into synthetic VM IR.
///
/// Supported instructions are `program <name>`, `push <type> <value>`,
/// `call <NATIVE_NAME>`, `wait <milliseconds>`, and `halt`. Lines may include
/// `#` comments. Calls are checked statically against `registry` using the types
/// of values pushed in the current straight-line block.
pub fn compile_openscript(
    source: &str,
    registry: &NativeRegistry,
) -> Result<ScriptProgram, CompileError> {
    let mut name = None;
    let mut code = Vec::new();
    let mut stack = Vec::new();

    for (index, raw_line) in source.lines().enumerate() {
        let line = index + 1;
        let text = raw_line.split('#').next().unwrap_or_default().trim();
        if text.is_empty() {
            continue;
        }
        let mut words = text.split_whitespace();
        let keyword = words.next().expect("non-empty text");
        match keyword {
            "program" => {
                if name.is_some() {
                    return Err(error(line, "program may only be declared once"));
                }
                let program_name = one(words, line, "program expects a name")?;
                name = Some(program_name.to_string());
            }
            "push" => {
                let kind = one(words.by_ref(), line, "push expects a type")?;
                let value_text = words.collect::<Vec<_>>().join(" ");
                let value =
                    parse_value(kind, &value_text).map_err(|message| error(line, message))?;
                stack.push(value.as_native_type());
                code.push(Op::Push { value });
            }
            "call" => {
                let native = one(words.by_ref(), line, "call expects a native name")?;
                if words.next().is_some() {
                    return Err(error(line, "call takes exactly one native name"));
                }
                let signature = registry.signature_by_name(native).ok_or_else(|| {
                    error(
                        line,
                        format!("native `{native}` is not in the pinned registry"),
                    )
                })?;
                if stack.len() < signature.params.len() {
                    return Err(error(
                        line,
                        format!(
                            "`{native}` needs {} argument(s), stack has {}",
                            signature.params.len(),
                            stack.len()
                        ),
                    ));
                }
                let args = stack.split_off(stack.len() - signature.params.len());
                signature
                    .check_call(&args)
                    .map_err(|e| error(line, e.to_string()))?;
                if signature.return_type != NativeType::Void {
                    stack.push(signature.return_type);
                }
                code.push(Op::Native {
                    name: native.to_string(),
                });
            }
            "wait" => {
                let ms = one(words.by_ref(), line, "wait expects milliseconds")?
                    .parse::<u32>()
                    .map_err(|_| error(line, "wait expects an unsigned integer"))?;
                if words.next().is_some() {
                    return Err(error(line, "wait takes one value"));
                }
                code.push(Op::Wait { ms: Some(ms) });
            }
            "halt" => {
                if words.next().is_some() {
                    return Err(error(line, "halt takes no arguments"));
                }
                code.push(Op::Halt);
            }
            _ => {
                return Err(error(
                    line,
                    format!("unknown OpenScript instruction `{keyword}`"),
                ));
            }
        }
    }

    let name = name.ok_or_else(|| error(1, "missing `program <name>` declaration"))?;
    if !matches!(code.last(), Some(Op::Halt)) {
        return Err(error(
            source.lines().count().max(1),
            "program must end with `halt`",
        ));
    }
    Ok(ScriptProgram {
        name,
        orkb_ids: vec!["sys.script-vm".into()],
        locals: 0,
        code,
    })
}

fn one<'a>(
    mut words: impl Iterator<Item = &'a str>,
    line: usize,
    message: &str,
) -> Result<&'a str, CompileError> {
    words.next().ok_or_else(|| error(line, message))
}

fn parse_value(kind: &str, value: &str) -> Result<Value, String> {
    match kind {
        "int" => value
            .parse()
            .map(Value::Int)
            .map_err(|_| "invalid int literal".into()),
        "float" => value
            .parse()
            .map(Value::Float)
            .map_err(|_| "invalid float literal".into()),
        "bool" => value
            .parse()
            .map(Value::Bool)
            .map_err(|_| "invalid bool literal".into()),
        "ped" => value
            .parse()
            .map(Value::Ped)
            .map_err(|_| "invalid ped handle".into()),
        "entity" => value
            .parse()
            .map(Value::Entity)
            .map_err(|_| "invalid entity handle".into()),
        "hash" => value
            .parse()
            .map(Value::Hash)
            .map_err(|_| "invalid hash literal".into()),
        "string" if !value.is_empty() => Ok(Value::String(value.to_string())),
        "string" => Err("string literal may not be empty".into()),
        _ => Err(format!("unknown value type `{kind}`")),
    }
}

fn error(line: usize, message: impl Into<String>) -> CompileError {
    CompileError {
        line,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> NativeRegistry {
        NativeRegistry::with_ped_anim_task_contracts().expect("snapshot")
    }

    #[test]
    fn compiles_and_type_checks_a_private_program() {
        let program = compile_openscript(
            "program pace\npush ped 1\npush float 1.0\ncall SET_PED_DESIRED_MOVE_BLEND_RATIO\nwait 50\nhalt\n",
            &registry(),
        ).expect("compile");
        assert_eq!(program.name, "pace");
        assert_eq!(program.code.len(), 5);
    }

    #[test]
    fn rejects_unknown_or_mistyped_native_calls() {
        let unknown = compile_openscript("program x\ncall NO_SUCH_NATIVE\nhalt", &registry())
            .expect_err("unknown");
        assert!(unknown.message.contains("not in the pinned registry"));
        let mistyped = compile_openscript(
            "program x\npush ped 1\npush int 1\ncall SET_PED_DESIRED_MOVE_BLEND_RATIO\nhalt",
            &registry(),
        )
        .expect_err("types");
        assert!(mistyped.message.contains("expects Float"));
    }
}
