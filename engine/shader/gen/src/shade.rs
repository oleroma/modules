//! AGSL and HLSL from the source's own tokens, comments and all: AGSL is the source itself; HLSL
//! differs only in a few words and in how a vector is made from one number.

use crate::lex::{Kind, Tok};

/// AGSL's declarations of the optional uniforms (an app that sets none of them leaves them 0); an
/// HLSL app defines them itself, as its other uniforms.
pub fn declare(uniforms: &[(crate::ast::Ty, String)], optional: &[String]) -> String {
    uniforms
        .iter()
        .filter(|(_, n)| optional.contains(n))
        .map(|(t, n)| format!("uniform {} {n};\n", t.glsl()))
        .collect()
}

/// AGSL's stand-ins for the optional functions, each giving 0 (an AGSL app takes the look as it
/// is); an HLSL app defines them itself, as its other functions. `funcs` as the host gives them.
pub fn stubs(funcs: &[crate::ast::Func], optional: &[String]) -> String {
    funcs
        .iter()
        .filter(|f| optional.contains(&f.name))
        .map(|f| {
            let ps: Vec<String> = f
                .params
                .iter()
                .map(|(t, n)| format!("{} {n}", t.glsl()))
                .collect();
            format!("float {}({}) {{ return 0.0; }}\n", f.name, ps.join(", "))
        })
        .collect()
}

pub fn agsl(toks: &[Tok]) -> String {
    toks.iter().map(|t| t.text.as_str()).collect()
}

pub fn hlsl(toks: &[Tok]) -> Result<String, String> {
    let mut out = String::new();
    let mut depth = 0i32;
    // For each "(" that opens a one-value vector constructor: its matching ")" closes the cast.
    let mut closes: Vec<bool> = Vec::new();
    let real: Vec<usize> = (0..toks.len()).filter(|&i| !toks[i].trivia()).collect();
    let next_real = |i: usize| real.iter().copied().find(|&j| j > i);
    let mut skip_paren = None;
    for (i, t) in toks.iter().enumerate() {
        if skip_paren == Some(i) {
            skip_paren = None;
            closes.push(true);
            continue;
        }
        match t.kind {
            Kind::Ident => {
                let open = next_real(i).filter(|&j| toks[j].is("("));
                let word = t.text.as_str();
                match word {
                    "const" if depth == 0 => out.push_str("static const"),
                    "mix" => out.push_str("lerp"),
                    "fract" => out.push_str("frac"),
                    "float2" | "float3" | "float4"
                        if open.is_some() && args(toks, open.unwrap()) == 1 =>
                    {
                        out.push_str(&format!("(({word})("));
                        skip_paren = open;
                    }
                    "atan" if open.is_some() && args(toks, open.unwrap()) == 2 => {
                        out.push_str("atan2")
                    }
                    _ => out.push_str(word),
                }
            }
            Kind::Punct => {
                match t.text.as_str() {
                    "{" => depth += 1,
                    "}" => depth -= 1,
                    "(" => closes.push(false),
                    ")" => {
                        let cast = closes
                            .pop()
                            .ok_or_else(|| format!("line {}: a ) without its (", t.line))?;
                        if cast {
                            out.push(')');
                        }
                    }
                    _ => {}
                }
                out.push_str(&t.text);
            }
            _ => out.push_str(&t.text),
        }
    }
    Ok(out)
}

/// How many values the call whose "(" is at `open` is given.
fn args(toks: &[Tok], open: usize) -> usize {
    let mut depth = 0;
    let mut n = 0;
    let mut any = false;
    for t in &toks[open..] {
        if t.trivia() {
            continue;
        }
        if t.is("(") || t.is("[") {
            depth += 1;
            if depth == 1 {
                continue;
            }
        } else if t.is(")") || t.is("]") {
            depth -= 1;
            if depth == 0 {
                break;
            }
        } else if depth == 1 && t.is(",") {
            n += 1;
            continue;
        }
        any = true;
    }
    if any { n + 1 } else { 0 }
}
