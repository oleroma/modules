//! The shader as Rust: a trait whose required methods are what the app gives (its uniforms and
//! functions) and whose provided methods are the shader's functions, line for line. The vector types
//! and built-ins are in the engine's look/rt.rs.

use crate::ast::{Expr, Func, Item, Shader, Stmt, Ty, prec};
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

const KEYWORDS: [&str; 20] = [
    "as", "box", "crate", "dyn", "enum", "fn", "impl", "let", "loop", "match", "mod", "move",
    "mut", "ref", "self", "super", "trait", "type", "use", "where",
];

fn ty(t: Ty) -> &'static str {
    match t {
        Ty::F => "f32",
        Ty::F2 => "V2",
        Ty::F3 => "V3",
        Ty::F4 => "V4",
        Ty::I => "i32",
        Ty::B => "bool",
        Ty::Void => "()",
    }
}

fn name(n: &str) -> String {
    if KEYWORDS.contains(&n) {
        format!("r#{n}")
    } else {
        n.to_string()
    }
}

struct Gen<'a> {
    /// Uniforms, host functions and the shader's own functions: called on self.
    on_self: HashSet<&'a str>,
    swizzles: BTreeSet<String>,
}

pub fn rust(s: &Shader, trait_name: &str, source: &str) -> String {
    let mut g = Gen {
        on_self: HashSet::new(),
        swizzles: BTreeSet::new(),
    };
    for (_, n) in &s.host.uniforms {
        g.on_self.insert(n);
    }
    for f in &s.host.funcs {
        g.on_self.insert(&f.name);
    }
    for it in &s.items {
        if let Item::Func(f) = it {
            g.on_self.insert(&f.name);
        }
    }
    let mut body = String::new();
    let mut consts = String::new();
    for it in &s.items {
        match it {
            Item::Const(t, n, e) => {
                let _ = writeln!(consts, "pub const {}: {} = {};", n, ty(*t), g.expr(e, 0));
            }
            Item::Func(f) => g.func(f, &mut body),
        }
    }
    let mut o = String::new();
    let _ = writeln!(
        o,
        "// Made by engine/shader/gen from {source}: don't edit it, edit that and run the generator."
    );
    o.push_str(
        "#![allow(non_snake_case, unused_parens, unused_mut, unused_variables, unused_assignments, clippy::all, clippy::cognitive_complexity, clippy::too_many_lines)]\n\n\
         use super::rt::*;\n\n",
    );
    o.push_str(&consts);
    let _ = writeln!(
        o,
        "\n/// The shader's functions (provided), over what the app gives it (required)."
    );
    let _ = writeln!(o, "pub trait {trait_name} {{");
    for (t, n) in &s.host.uniforms {
        if s.host.optional.iter().any(|(_, o)| o == n) {
            let none = if *t == Ty::F { "0.0" } else { "Default::default()" };
            let _ = writeln!(o, "    fn {}(&self) -> {} {{ {none} }}", name(n), ty(*t));
        } else {
            let _ = writeln!(o, "    fn {}(&self) -> {};", name(n), ty(*t));
        }
    }
    for f in &s.host.funcs {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(t, n)| format!("{}: {}", name(n), ty(*t)))
            .collect();
        if s.host.optional_funcs.contains(&f.name) {
            let _ = writeln!(
                o,
                "    fn {}(&self, {}) -> {} {{ 0.0 }}",
                name(&f.name),
                ps.join(", "),
                ty(f.ret)
            );
        } else {
            let _ = writeln!(
                o,
                "    fn {}(&self, {}) -> {};",
                name(&f.name),
                ps.join(", "),
                ty(f.ret)
            );
        }
    }
    o.push_str(&body);
    o.push_str("}\n");
    // The swizzles the shader reads, on every vector long enough to have them.
    for (v, n) in [("V2", 2), ("V3", 3), ("V4", 4)] {
        let mine: Vec<&String> = g
            .swizzles
            .iter()
            .filter(|s| s.chars().all(|c| "xyzw"[..n].contains(c)))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let _ = writeln!(o, "\nimpl {v} {{");
        for s in mine {
            let out = ["", "", "V2", "V3", "V4"][s.len()];
            let parts: Vec<String> = s.chars().map(|c| format!("self.{c}")).collect();
            let _ = writeln!(
                o,
                "    #[inline]\n    pub fn {s}(self) -> {out} {{\n        {out}::new({})\n    }}",
                parts.join(", ")
            );
        }
        o.push_str("}\n");
    }
    o
}

fn xyzw(f: &str) -> String {
    f.chars()
        .map(|c| match c {
            'r' => 'x',
            'g' => 'y',
            'b' => 'z',
            'a' => 'w',
            c => c,
        })
        .collect()
}

impl Gen<'_> {
    fn func(&mut self, f: &Func, o: &mut String) {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(t, n)| format!("mut {}: {}", name(n), ty(*t)))
            .collect();
        let ret = if f.ret == Ty::Void {
            String::new()
        } else {
            format!(" -> {}", ty(f.ret))
        };
        let _ = writeln!(
            o,
            "\n    #[inline]\n    fn {}(&self, {}){} {{",
            name(&f.name),
            ps.join(", "),
            ret
        );
        self.stmts(&f.body, 2, o);
        o.push_str("    }\n");
    }

    fn stmts(&mut self, v: &[Stmt], ind: usize, o: &mut String) {
        for s in v {
            self.stmt(s, ind, o);
        }
    }

    fn stmt(&mut self, s: &Stmt, ind: usize, o: &mut String) {
        let pad = "    ".repeat(ind);
        match s {
            Stmt::Decl(t, v) => {
                for (n, e) in v {
                    let init = match e {
                        Some(e) => self.expr(e, 0),
                        None => format!("<{}>::default()", ty(*t)),
                    };
                    let _ = writeln!(o, "{pad}let mut {}: {} = {};", name(n), ty(*t), init);
                }
            }
            Stmt::Assign(l, op, r) => {
                let _ = writeln!(o, "{pad}{} {} {};", self.place(l), op, self.expr(r, 0));
            }
            Stmt::Expr(e) => {
                let _ = writeln!(o, "{pad}{};", self.expr(e, 0));
            }
            Stmt::If(c, a, b) => {
                let _ = writeln!(o, "{pad}if {} {{", self.expr(c, 0));
                self.stmts(a, ind + 1, o);
                let mut b = b;
                loop {
                    match b {
                        None => {
                            let _ = writeln!(o, "{pad}}}");
                            break;
                        }
                        Some(v) if v.len() == 1 && matches!(v[0], Stmt::If(..)) => {
                            let Stmt::If(c2, a2, b2) = &v[0] else {
                                unreachable!()
                            };
                            let _ = writeln!(o, "{pad}}} else if {} {{", self.expr(c2, 0));
                            self.stmts(a2, ind + 1, o);
                            b = b2;
                        }
                        Some(v) => {
                            let _ = writeln!(o, "{pad}}} else {{");
                            self.stmts(v, ind + 1, o);
                            let _ = writeln!(o, "{pad}}}");
                            break;
                        }
                    }
                }
            }
            Stmt::For {
                var,
                from,
                incl,
                to,
                body,
            } => {
                let r = if *incl { "..=" } else { ".." };
                let _ = writeln!(
                    o,
                    "{pad}for {} in {}{}{} {{",
                    name(var),
                    self.expr(from, 9),
                    r,
                    self.expr(to, 9)
                );
                self.stmts(body, ind + 1, o);
                let _ = writeln!(o, "{pad}}}");
            }
            Stmt::Return(e) => match e {
                Some(e) => {
                    let _ = writeln!(o, "{pad}return {};", self.expr(e, 0));
                }
                None => {
                    let _ = writeln!(o, "{pad}return;");
                }
            },
            Stmt::Break => {
                let _ = writeln!(o, "{pad}break;");
            }
            Stmt::Continue => {
                let _ = writeln!(o, "{pad}continue;");
            }
            Stmt::Block(v) => {
                let _ = writeln!(o, "{pad}{{");
                self.stmts(v, ind + 1, o);
                let _ = writeln!(o, "{pad}}}");
            }
        }
    }

    /// What an assignment writes to: a local, one of its components, or one by index.
    fn place(&mut self, e: &Expr) -> String {
        match e {
            Expr::Var(n) => name(n),
            Expr::Field(b, f) if f.len() == 1 => format!("{}.{}", self.place(b), xyzw(f)),
            Expr::Index(b, i) => format!("{}[({}) as usize]", self.place(b), self.expr(i, 0)),
            _ => panic!("can only assign to a local, one component of it, or one by index"),
        }
    }

    /// The expression, bracketed if it binds looser than [min] (0: anything goes; 9: a postfix's receiver).
    fn expr(&mut self, e: &Expr, min: u8) -> String {
        let (s, p) = match e {
            Expr::Num(n) => {
                let float = n.contains('.') || n.contains('e') || n.contains('E');
                let mut n = n.clone();
                if n.starts_with('.') {
                    n.insert(0, '0');
                }
                if n.ends_with('.') {
                    n.push('0');
                }
                (
                    if float {
                        format!("{n}f32")
                    } else {
                        format!("{n}i32")
                    },
                    10,
                )
            }
            Expr::Var(n) if n == "true" || n == "false" => (n.clone(), 10),
            Expr::Var(n) if self.on_self.contains(n.as_str()) => {
                (format!("self.{}()", name(n)), 10)
            }
            Expr::Var(n) => (name(n), 10),
            Expr::Call(f, args) => {
                let a: Vec<String> = args.iter().map(|a| self.expr(a, 0)).collect();
                let s = match f.as_str() {
                    f if self.on_self.contains(f) => format!("self.{}({})", name(f), a.join(", ")),
                    "float2" | "float3" | "float4" => {
                        let v = ["V2", "V3", "V4"][f.as_bytes()[5] as usize - b'2' as usize];
                        if a.len() == 1 {
                            format!("{v}::make({})", a[0])
                        } else {
                            format!("{v}::make(({}))", a.join(", "))
                        }
                    }
                    "float" => format!("to_f32({})", a[0]),
                    "atan" if a.len() == 2 => format!("atan2({})", a.join(", ")),
                    f => format!("{f}({})", a.join(", ")),
                };
                (s, 10)
            }
            Expr::Field(b, f) => {
                let f = xyzw(f);
                let b = self.expr(b, 9);
                if f.len() == 1 {
                    (format!("{b}.{f}"), 10)
                } else {
                    self.swizzles.insert(f.clone());
                    (format!("{b}.{f}()"), 10)
                }
            }
            Expr::Index(b, i) => (
                format!("{}[({}) as usize]", self.expr(b, 9), self.expr(i, 0)),
                10,
            ),
            Expr::Un(op, a) => (format!("{op}{}", self.expr(a, 8)), 8),
            Expr::Bin(op, a, b) => {
                let p = prec(op).unwrap();
                // Comparisons don't chain in Rust: bracket a comparison inside another.
                let lp = if p == 3 || p == 4 { p + 1 } else { p };
                (
                    format!("{} {op} {}", self.expr(a, lp), self.expr(b, p + 1)),
                    p,
                )
            }
            Expr::Tern(c, a, b) => (
                format!(
                    "if {} {{ {} }} else {{ {} }}",
                    self.expr(c, 0),
                    self.expr(a, 0),
                    self.expr(b, 0)
                ),
                0,
            ),
        };
        if p < min || (p == 0 && min > 0) {
            format!("({s})")
        } else {
            s
        }
    }
}
