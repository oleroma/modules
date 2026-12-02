//! The look as WGSL, for WebGPU (the playground in the browser, later the apps' GPU sim): the
//! shader's tree written out in WGSL's words. WGSL is stricter than AGSL and HLSL: a built-in such
//! as `clamp` or `smoothstep` takes one type throughout (so a number given for a vector is made a
//! vector of it), `?:` is `select`, parameters can't be changed (each is copied into a local), and
//! the uniforms sit in one block, `U`, each a `vec4f` (see [`uniform_block`]).

use crate::ast::{Expr, Func, Item, Shader, Stmt, Ty, prec};
use std::collections::HashMap;
use std::fmt::Write;

/// Words WGSL keeps for itself (keywords and reserved words) that a name in the look could be.
const RESERVED: [&str; 74] = [
    "alias",
    "break",
    "case",
    "const",
    "const_assert",
    "continue",
    "continuing",
    "default",
    "diagnostic",
    "discard",
    "else",
    "enable",
    "false",
    "fn",
    "for",
    "if",
    "let",
    "loop",
    "override",
    "requires",
    "return",
    "struct",
    "switch",
    "true",
    "var",
    "while",
    "NULL",
    "Self",
    "abstract",
    "active",
    "alignas",
    "alignof",
    "as",
    "asm",
    "async",
    "attribute",
    "auto",
    "await",
    "become",
    "cast",
    "catch",
    "class",
    "co_await",
    "co_return",
    "co_yield",
    "coherent",
    "column_major",
    "common",
    "compile",
    "compile_fragment",
    "concept",
    "const_cast",
    "consteval",
    "constexpr",
    "constinit",
    "crate",
    "debugger",
    "decltype",
    "delete",
    "demote",
    "demote_to_helper",
    "do",
    "dynamic_cast",
    "enum",
    "explicit",
    "export",
    "extends",
    "extern",
    "external",
    "fallthrough",
    "filter",
    "final",
    "finally",
    "friend",
];
const RESERVED_MORE: [&str; 71] = [
    "from",
    "fxgroup",
    "get",
    "goto",
    "groupshared",
    "highp",
    "impl",
    "implements",
    "import",
    "inline",
    "instanceof",
    "interface",
    "layout",
    "lowp",
    "macro",
    "macro_rules",
    "match",
    "mediump",
    "meta",
    "mod",
    "module",
    "move",
    "mut",
    "mutable",
    "namespace",
    "new",
    "nil",
    "noexcept",
    "noinline",
    "nointerpolation",
    "non_coherent",
    "noncoherent",
    "noperspective",
    "null",
    "nullptr",
    "of",
    "operator",
    "package",
    "packoffset",
    "partition",
    "pass",
    "patch",
    "pixelfragment",
    "precise",
    "precision",
    "premerge",
    "priv",
    "protected",
    "pub",
    "public",
    "readonly",
    "ref",
    "regardless",
    "register",
    "reinterpret_cast",
    "require",
    "resource",
    "restrict",
    "self",
    "set",
    "shared",
    "sizeof",
    "smooth",
    "snorm",
    "static",
    "static_assert",
    "static_cast",
    "std",
    "subroutine",
    "super",
    "target",
];
const RESERVED_LAST: [&str; 22] = [
    "template",
    "this",
    "thread_local",
    "throw",
    "trait",
    "try",
    "type",
    "typedef",
    "typeid",
    "typename",
    "typeof",
    "union",
    "unless",
    "unorm",
    "unsafe",
    "unsized",
    "use",
    "using",
    "varying",
    "virtual",
    "volatile",
    "wgsl",
];

fn name(n: &str) -> String {
    if RESERVED.contains(&n) || RESERVED_MORE.contains(&n) || RESERVED_LAST.contains(&n) {
        format!("{n}_")
    } else {
        n.to_string()
    }
}

fn ty(t: Ty) -> &'static str {
    match t {
        Ty::F => "f32",
        Ty::F2 => "vec2f",
        Ty::F3 => "vec3f",
        Ty::F4 => "vec4f",
        Ty::I => "i32",
        Ty::B => "bool",
        Ty::Void => "",
    }
}

fn width(t: Ty) -> usize {
    match t {
        Ty::F2 => 2,
        Ty::F3 => 3,
        Ty::F4 => 4,
        _ => 1,
    }
}

fn vec_of(n: usize) -> Ty {
    match n {
        2 => Ty::F2,
        3 => Ty::F3,
        4 => Ty::F4,
        _ => Ty::F,
    }
}

/// The wider of two types: a vector over a number (as `vec * f32` gives a vector).
fn wider(a: Ty, b: Ty) -> Ty {
    if width(b) > width(a) { b } else { a }
}

/// The built-ins that work a component at a time, whose numbers are made vectors to match.
const PER_COMPONENT: [&str; 7] = ["min", "max", "clamp", "mix", "smoothstep", "step", "pow"];

/// The uniforms as the WGSL block lays them out, in the @host lines' order: each one `vec4f`, so
/// the app fills `4 * n` floats, each uniform's values first in its slot.
pub fn uniform_block(s: &Shader) -> String {
    let mut o = String::from("struct Goo {\n");
    for (t, n) in &s.host.uniforms {
        let _ = writeln!(o, "    {}: vec4f, // {}", name(n), t.glsl());
    }
    o.push_str("};\n@group(0) @binding(0) var<uniform> U: Goo;\n");
    o
}

struct Gen<'a> {
    uniforms: HashMap<&'a str, Ty>,
    funcs: HashMap<&'a str, Ty>,
    consts: HashMap<&'a str, Ty>,
    /// The locals in scope, innermost last.
    scope: Vec<HashMap<String, Ty>>,
}

pub fn wgsl(s: &Shader) -> String {
    let mut g = Gen {
        uniforms: s
            .host
            .uniforms
            .iter()
            .map(|(t, n)| (n.as_str(), *t))
            .collect(),
        funcs: HashMap::new(),
        consts: HashMap::new(),
        scope: Vec::new(),
    };
    for f in &s.host.funcs {
        g.funcs.insert(&f.name, f.ret);
    }
    for it in &s.items {
        match it {
            Item::Func(f) => {
                g.funcs.insert(&f.name, f.ret);
            }
            Item::Const(t, n, _) => {
                g.consts.insert(n, *t);
            }
        }
    }
    let mut o = uniform_block(s);
    // Stand-ins for the optional functions, each giving 0 (the playground leaves them out).
    for f in s
        .host
        .funcs
        .iter()
        .filter(|f| s.host.optional_funcs.contains(&f.name))
    {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(t, n)| format!("{}: {}", name(n), ty(*t)))
            .collect();
        let _ = writeln!(
            o,
            "fn {}({}) -> f32 {{ return 0.0; }}",
            name(&f.name),
            ps.join(", ")
        );
    }
    o.push('\n');
    for it in &s.items {
        match it {
            Item::Const(t, n, e) => {
                let v = g.expr_as(e, *t);
                let _ = writeln!(o, "const {}: {} = {};", name(n), ty(*t), v);
            }
            Item::Func(f) => g.func(f, &mut o),
        }
    }
    o
}

impl Gen<'_> {
    fn local(&self, n: &str) -> Option<Ty> {
        self.scope.iter().rev().find_map(|s| s.get(n).copied())
    }

    fn func(&mut self, f: &Func, o: &mut String) {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(t, n)| format!("{}_in: {}", name(n), ty(*t)))
            .collect();
        let ret = if f.ret == Ty::Void {
            String::new()
        } else {
            format!(" -> {}", ty(f.ret))
        };
        let _ = writeln!(o, "\nfn {}({}){} {{", name(&f.name), ps.join(", "), ret);
        let mut top = HashMap::new();
        for (t, n) in &f.params {
            let _ = writeln!(o, "    var {} = {}_in;", name(n), name(n));
            top.insert(n.clone(), *t);
        }
        self.scope.push(top);
        self.stmts(&f.body, 1, o);
        self.scope.pop();
        o.push_str("}\n");
    }

    fn stmts(&mut self, v: &[Stmt], ind: usize, o: &mut String) {
        for s in v {
            self.stmt(s, ind, o);
        }
    }

    fn block(&mut self, v: &[Stmt], ind: usize, o: &mut String) {
        self.scope.push(HashMap::new());
        self.stmts(v, ind, o);
        self.scope.pop();
    }

    fn stmt(&mut self, s: &Stmt, ind: usize, o: &mut String) {
        let pad = "    ".repeat(ind);
        match s {
            Stmt::Decl(t, v) => {
                for (n, e) in v {
                    match e {
                        Some(e) => {
                            let v = self.expr_as(e, *t);
                            let _ = writeln!(o, "{pad}var {}: {} = {};", name(n), ty(*t), v);
                        }
                        None => {
                            let _ = writeln!(o, "{pad}var {}: {};", name(n), ty(*t));
                        }
                    }
                    self.scope.last_mut().unwrap().insert(n.clone(), *t);
                }
            }
            Stmt::Assign(l, op, r) => {
                let lt = self.type_of(l);
                let lhs = self.expr(l, 0);
                // `v op= x` with x a number: WGSL takes vec op number for + - * /, so only `=` needs it splatted.
                let rhs = if op == "=" {
                    self.expr_as(r, lt)
                } else {
                    self.expr(r, 0)
                };
                let _ = writeln!(o, "{pad}{lhs} {op} {rhs};");
            }
            Stmt::Expr(e) => {
                let _ = writeln!(o, "{pad}{};", self.expr(e, 0));
            }
            Stmt::If(c, a, b) => {
                let _ = writeln!(o, "{pad}if ({}) {{", self.expr(c, 0));
                self.block(a, ind + 1, o);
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
                            let _ = writeln!(o, "{pad}}} else if ({}) {{", self.expr(c2, 0));
                            self.block(a2, ind + 1, o);
                            b = b2;
                        }
                        Some(v) => {
                            let _ = writeln!(o, "{pad}}} else {{");
                            self.block(v, ind + 1, o);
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
                let cmp = if *incl { "<=" } else { "<" };
                let (f, t) = (self.expr(from, 0), self.expr(to, 0));
                let v = name(var);
                let _ = writeln!(o, "{pad}for (var {v}: i32 = {f}; {v} {cmp} {t}; {v}++) {{");
                let mut s = HashMap::new();
                s.insert(var.clone(), Ty::I);
                self.scope.push(s);
                self.block(body, ind + 1, o);
                self.scope.pop();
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
                self.block(v, ind + 1, o);
                let _ = writeln!(o, "{pad}}}");
            }
        }
    }

    /// The type of `e`, as AGSL works it out.
    fn type_of(&self, e: &Expr) -> Ty {
        match e {
            Expr::Num(n) => {
                if n.contains('.') || n.contains('e') || n.contains('E') {
                    Ty::F
                } else {
                    Ty::I
                }
            }
            Expr::Var(n) if n == "true" || n == "false" => Ty::B,
            Expr::Var(n) => self
                .local(n)
                .or_else(|| self.consts.get(n.as_str()).copied())
                .or_else(|| self.uniforms.get(n.as_str()).copied())
                .unwrap_or_else(|| panic!("{n}: no type")),
            Expr::Call(f, args) => match f.as_str() {
                "float" => Ty::F,
                "float2" => Ty::F2,
                "float3" => Ty::F3,
                "float4" => Ty::F4,
                "length" | "dot" => Ty::F,
                "atan" => Ty::F,
                f if self.funcs.contains_key(f) => self.funcs[f],
                _ => args.iter().map(|a| self.type_of(a)).fold(Ty::F, wider),
            },
            Expr::Field(_, f) => vec_of(f.len()),
            Expr::Index(..) => Ty::F,
            Expr::Un(op, a) => {
                if op == "!" {
                    Ty::B
                } else {
                    self.type_of(a)
                }
            }
            Expr::Bin(op, a, b) => match op.as_str() {
                "<" | ">" | "<=" | ">=" | "==" | "!=" | "&&" | "||" => Ty::B,
                _ => {
                    let (ta, tb) = (self.type_of(a), self.type_of(b));
                    if ta == Ty::I && tb == Ty::I {
                        Ty::I
                    } else {
                        wider(ta, tb)
                    }
                }
            },
            Expr::Tern(_, a, b) => wider(self.type_of(a), self.type_of(b)),
        }
    }

    /// `e` as a value of type `want`: a number given for a vector is made one.
    fn expr_as(&mut self, e: &Expr, want: Ty) -> String {
        let t = self.type_of(e);
        if width(want) > 1 && width(t) == 1 && t != Ty::B {
            format!("{}({})", ty(want), self.expr(e, 0))
        } else {
            self.expr(e, 0)
        }
    }

    /// The expression, bracketed if it binds looser than [min] (0: anything goes; 9: a postfix's receiver).
    fn expr(&mut self, e: &Expr, min: u8) -> String {
        let (s, p) = match e {
            Expr::Num(n) => {
                let mut n = n.clone();
                if n.starts_with('.') {
                    n.insert(0, '0');
                }
                if n.ends_with('.') {
                    n.push('0');
                }
                (n, 10)
            }
            Expr::Var(n) if n == "true" || n == "false" => (n.clone(), 10),
            Expr::Var(n) if self.local(n).is_none() && self.uniforms.contains_key(n.as_str()) => {
                let sw = ["", ".x", ".xy", ".xyz", ""][width(self.uniforms[n.as_str()])];
                (format!("U.{}{sw}", name(n)), 10)
            }
            Expr::Var(n) => (name(n), 10),
            Expr::Call(f, args) => {
                let s = match f.as_str() {
                    "float2" | "float3" | "float4" => {
                        let a: Vec<String> = args.iter().map(|a| self.expr(a, 0)).collect();
                        format!(
                            "{}({})",
                            ty(vec_of(f.as_bytes()[5] as usize - b'0' as usize)),
                            a.join(", ")
                        )
                    }
                    "float" => format!("f32({})", self.expr(&args[0], 0)),
                    "atan" if args.len() == 2 => {
                        format!(
                            "atan2({}, {})",
                            self.expr(&args[0], 0),
                            self.expr(&args[1], 0)
                        )
                    }
                    b if PER_COMPONENT.contains(&b) => {
                        let t = args.iter().map(|a| self.type_of(a)).fold(Ty::F, wider);
                        let t = if args.iter().all(|a| self.type_of(a) == Ty::I) {
                            Ty::I
                        } else {
                            t
                        };
                        let a: Vec<String> = args.iter().map(|a| self.expr_as(a, t)).collect();
                        format!("{b}({})", a.join(", "))
                    }
                    f => {
                        let a: Vec<String> = args.iter().map(|a| self.expr(a, 0)).collect();
                        format!("{}({})", name(f), a.join(", "))
                    }
                };
                (s, 10)
            }
            Expr::Field(b, f) => (format!("{}.{f}", self.expr(b, 9)), 10),
            Expr::Index(b, i) => (format!("{}[{}]", self.expr(b, 9), self.expr(i, 0)), 10),
            Expr::Un(op, a) => (format!("{op}{}", self.expr(a, 8)), 8),
            Expr::Bin(op, a, b) => {
                let p = prec(op).unwrap();
                // WGSL doesn't chain comparisons, nor mix && and || unbracketed: bracket them.
                let lp = if p <= 4 { p + 1 } else { p };
                let (l, r) = (self.expr(a, lp), self.expr(b, p + 1));
                // A bare minus before a bracket's minus (`a - -b`) would read as a decrement.
                let r = if r.starts_with('-') {
                    format!("({r})")
                } else {
                    r
                };
                (format!("{l} {op} {r}"), p)
            }
            Expr::Tern(c, a, b) => {
                let t = wider(self.type_of(a), self.type_of(b));
                let (y, n) = (self.expr_as(a, t), self.expr_as(b, t));
                (format!("select({n}, {y}, {})", self.expr(c, 0)), 10)
            }
        };
        if p < min || (p == 0 && min > 0) {
            format!("({s})")
        } else {
            s
        }
    }
}
