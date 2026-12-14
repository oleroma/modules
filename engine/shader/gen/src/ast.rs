//! The shader as a tree: its constants and functions, and what the app gives it (the "@host" lines).
//! Parsing also checks every name is known, so a typo shows here, not on the phone or the PC.

use crate::lex::{Kind, Tok};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    F,
    F2,
    F3,
    F4,
    I,
    B,
    Void,
}

impl Ty {
    pub fn from(s: &str) -> Option<Ty> {
        Some(match s {
            "float" => Ty::F,
            "float2" => Ty::F2,
            "float3" => Ty::F3,
            "float4" => Ty::F4,
            "int" => Ty::I,
            "bool" => Ty::B,
            "void" => Ty::Void,
            _ => return None,
        })
    }

    /// Its name in the shader (AGSL and the look's source).
    pub fn glsl(self) -> &'static str {
        match self {
            Ty::F => "float",
            Ty::F2 => "float2",
            Ty::F3 => "float3",
            Ty::F4 => "float4",
            Ty::I => "int",
            Ty::B => "bool",
            Ty::Void => "void",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Expr {
    Num(String),
    Var(String),
    Call(String, Vec<Expr>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Un(String, Box<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
    Tern(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Decl(Ty, Vec<(String, Option<Expr>)>),
    Assign(Expr, String, Expr),
    Expr(Expr),
    If(Expr, Vec<Stmt>, Option<Vec<Stmt>>),
    /// for (int var = from; var < or <= to; var++)
    For {
        var: String,
        from: Expr,
        incl: bool,
        to: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Block(Vec<Stmt>),
}

#[derive(Clone, Debug)]
pub struct Func {
    pub ret: Ty,
    pub name: String,
    pub params: Vec<(Ty, String)>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub enum Item {
    Const(Ty, String, Expr),
    Func(Func),
}

#[derive(Clone, Debug, Default)]
pub struct Host {
    pub uniforms: Vec<(Ty, String)>,
    /// The uniforms an app may leave out ("@host optional uniform <float or vector> <name>"): 0
    /// there.
    pub optional: Vec<String>,
    pub funcs: Vec<Func>, // with empty bodies
    /// The functions an app may leave out ("@host optional float <name>(<params>)"): 0 there.
    pub optional_funcs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Shader {
    pub host: Host,
    pub items: Vec<Item>,
}

/// The built-in functions the shader may call: the same name in AGSL, and in HLSL and Rust as the
/// generator turns them.
pub const BUILTINS: [&str; 25] = [
    "abs",
    "min",
    "max",
    "clamp",
    "mix",
    "smoothstep",
    "step",
    "floor",
    "ceil",
    "fract",
    "sqrt",
    "exp",
    "log",
    "pow",
    "sin",
    "cos",
    "atan",
    "length",
    "dot",
    "normalize",
    "sign",
    "float",
    "float2",
    "float3",
    "float4",
];

/// Names a shader may not use: words HLSL, AGSL (SkSL, GLSL ES) reserve.
const RESERVED: [&str; 62] = [
    "linear",
    "point",
    "line",
    "triangle",
    "lineadj",
    "triangleadj",
    "sample",
    "texture",
    "vector",
    "matrix",
    "snorm",
    "unorm",
    "in",
    "out",
    "inout",
    "uniform",
    "register",
    "packoffset",
    "pass",
    "string",
    "shared",
    "groupshared",
    "precise",
    "nointerpolation",
    "noperspective",
    "centroid",
    "extern",
    "export",
    "static",
    "volatile",
    "inline",
    "interface",
    "class",
    "struct",
    "typedef",
    "half",
    "half2",
    "half3",
    "half4",
    "double",
    "dword",
    "asm",
    "compile",
    "technique",
    "sampler",
    "cbuffer",
    "tbuffer",
    "input",
    "output",
    "filter",
    "fixed",
    "common",
    "partition",
    "active",
    "smooth",
    "flat",
    "highp",
    "mediump",
    "lowp",
    "precision",
    "shader",
    "discard",
];

struct P<'a> {
    t: Vec<&'a Tok>,
    i: usize,
}

type R<T> = Result<T, String>;

impl<'a> P<'a> {
    fn peek(&self) -> Option<&'a Tok> {
        self.t.get(self.i).copied()
    }
    fn peek_at(&self, n: usize) -> Option<&'a Tok> {
        self.t.get(self.i + n).copied()
    }
    fn line(&self) -> usize {
        self.peek()
            .or(self.t.last().copied())
            .map(|t| t.line)
            .unwrap_or(0)
    }
    fn err<T>(&self, m: &str) -> R<T> {
        let near = self
            .peek()
            .map(|t| t.text.clone())
            .unwrap_or_else(|| "the end".into());
        Err(format!("line {}: {m} (at {near:?})", self.line()))
    }
    fn next(&mut self) -> R<&'a Tok> {
        match self.peek() {
            Some(t) => {
                self.i += 1;
                Ok(t)
            }
            None => self.err("unexpected end"),
        }
    }
    fn at(&self, s: &str) -> bool {
        self.peek().is_some_and(|t| t.is(s))
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.at(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn want(&mut self, s: &str) -> R<()> {
        if self.eat(s) {
            Ok(())
        } else {
            self.err(&format!("expected {s:?}"))
        }
    }
    fn ident(&mut self) -> R<String> {
        match self.peek() {
            Some(t) if t.kind == Kind::Ident => {
                self.i += 1;
                Ok(t.text.clone())
            }
            _ => self.err("expected a name"),
        }
    }
    fn ty(&mut self) -> R<Ty> {
        let line = self.line();
        let n = self.ident()?;
        Ty::from(&n).ok_or_else(|| {
            format!(
                "line {line}: {n:?} isn't a type the shader may use (float, float2..4, int, bool)"
            )
        })
    }
    fn at_type(&self) -> bool {
        self.peek()
            .is_some_and(|t| t.kind == Kind::Ident && Ty::from(&t.text).is_some())
            && self.peek_at(1).is_some_and(|t| t.kind == Kind::Ident)
    }

    fn item(&mut self) -> R<Item> {
        if self.eat("const") {
            let ty = self.ty()?;
            let name = self.ident()?;
            self.want("=")?;
            let e = self.expr()?;
            self.want(";")?;
            return Ok(Item::Const(ty, name, e));
        }
        let ret = self.ty()?;
        let name = self.ident()?;
        self.want("(")?;
        let mut params = Vec::new();
        while !self.eat(")") {
            if !params.is_empty() {
                self.want(",")?;
            }
            let ty = self.ty()?;
            params.push((ty, self.ident()?));
        }
        let body = self.block()?;
        Ok(Item::Func(Func {
            ret,
            name,
            params,
            body,
        }))
    }

    fn block(&mut self) -> R<Vec<Stmt>> {
        self.want("{")?;
        let mut v = Vec::new();
        while !self.eat("}") {
            v.push(self.stmt()?);
        }
        Ok(v)
    }

    fn body(&mut self) -> R<Vec<Stmt>> {
        if self.at("{") {
            self.block()
        } else {
            Ok(vec![self.stmt()?])
        }
    }

    fn stmt(&mut self) -> R<Stmt> {
        if self.at("{") {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.eat("if") {
            self.want("(")?;
            let c = self.expr()?;
            self.want(")")?;
            let a = self.body()?;
            let b = if self.eat("else") {
                Some(self.body()?)
            } else {
                None
            };
            return Ok(Stmt::If(c, a, b));
        }
        if self.eat("for") {
            self.want("(")?;
            if self.ty()? != Ty::I {
                return self.err("a loop counts with an int");
            }
            let var = self.ident()?;
            self.want("=")?;
            let from = self.expr()?;
            self.want(";")?;
            if self.ident()? != var {
                return self.err("a loop tests its own counter");
            }
            let incl = if self.eat("<=") {
                true
            } else if self.eat("<") {
                false
            } else {
                return self.err("a loop runs while its counter is < or <= its end");
            };
            let to = self.expr()?;
            self.want(";")?;
            if self.ident()? != var || !self.eat("++") {
                return self.err("a loop steps its counter with ++");
            }
            self.want(")")?;
            let body = self.body()?;
            return Ok(Stmt::For {
                var,
                from,
                incl,
                to,
                body,
            });
        }
        if self.eat("return") {
            if self.eat(";") {
                return Ok(Stmt::Return(None));
            }
            let e = self.expr()?;
            self.want(";")?;
            return Ok(Stmt::Return(Some(e)));
        }
        if self.eat("break") {
            self.want(";")?;
            return Ok(Stmt::Break);
        }
        if self.eat("continue") {
            self.want(";")?;
            return Ok(Stmt::Continue);
        }
        if self.eat("const") || self.at_type() {
            let ty = self.ty()?;
            let mut v = Vec::new();
            loop {
                let n = self.ident()?;
                let e = if self.eat("=") {
                    Some(self.expr()?)
                } else {
                    None
                };
                v.push((n, e));
                if !self.eat(",") {
                    break;
                }
            }
            self.want(";")?;
            return Ok(Stmt::Decl(ty, v));
        }
        let e = self.expr()?;
        for op in ["=", "+=", "-=", "*=", "/="] {
            if self.eat(op) {
                let r = self.expr()?;
                self.want(";")?;
                return Ok(Stmt::Assign(e, op.into(), r));
            }
        }
        self.want(";")?;
        Ok(Stmt::Expr(e))
    }

    fn expr(&mut self) -> R<Expr> {
        let c = self.bin(0)?;
        if self.eat("?") {
            let a = self.expr()?;
            self.want(":")?;
            let b = self.expr()?;
            return Ok(Expr::Tern(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }

    fn bin(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        while let Some(t) = self.peek() {
            let Some(p) = prec(&t.text).filter(|_| t.kind == Kind::Punct) else {
                break;
            };
            if p < min {
                break;
            }
            self.i += 1;
            let r = self.bin(p + 1)?;
            l = Expr::Bin(t.text.clone(), Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn unary(&mut self) -> R<Expr> {
        for op in ["-", "!", "+"] {
            if self.eat(op) {
                let e = self.unary()?;
                return Ok(if op == "+" {
                    e
                } else {
                    Expr::Un(op.into(), Box::new(e))
                });
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.eat(".") {
                e = Expr::Field(Box::new(e), self.ident()?);
            } else if self.eat("[") {
                let i = self.expr()?;
                self.want("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> R<Expr> {
        let t = self.next()?;
        match t.kind {
            Kind::Num => Ok(Expr::Num(t.text.clone())),
            Kind::Ident if self.at("(") => {
                self.i += 1;
                let mut args = Vec::new();
                while !self.eat(")") {
                    if !args.is_empty() {
                        self.want(",")?;
                    }
                    args.push(self.expr()?);
                }
                Ok(Expr::Call(t.text.clone(), args))
            }
            Kind::Ident => Ok(Expr::Var(t.text.clone())),
            _ if t.is("(") => {
                let e = self.expr()?;
                self.want(")")?;
                Ok(e)
            }
            _ => {
                self.i -= 1;
                self.err("expected a value")
            }
        }
    }
}

/// How tightly a binary operator binds (higher tighter), as in C and Rust alike.
pub fn prec(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" => 3,
        "<" | ">" | "<=" | ">=" => 4,
        "+" | "-" => 5,
        "*" | "/" => 6,
        _ => return None,
    })
}

/// The "@host" lines: `// @host uniform <type> <name> ...` and `// @host <type> <name>(<params>) ...`.
fn host_line(text: &str, line: usize, host: &mut Host) -> R<()> {
    let rest = text.trim_start_matches("//").trim_start();
    let Some(rest) = rest.strip_prefix("@host") else {
        return Ok(());
    };
    // The declaration, without the words after it.
    let rest = rest.trim_start();
    let optional = rest.starts_with("optional ");
    let rest = rest.strip_prefix("optional ").unwrap_or(rest).trim_start();
    let decl = if rest.starts_with("uniform") {
        rest.split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        rest.find(')')
            .map(|e| rest[..=e].to_string())
            .unwrap_or_else(|| rest.to_string())
    };
    let toks = crate::lex::lex(&decl)?;
    let toks: Vec<&Tok> = toks.iter().filter(|t| !t.trivia()).collect();
    let bad = || {
        format!(
            "line {line}: an @host line is `uniform <type> <name>` or `<type> <name>(<params>)`"
        )
    };
    let mut p = P { t: toks, i: 0 };
    if p.eat("uniform") {
        let ty = p.ty().map_err(|_| bad())?;
        let n = p.ident().map_err(|_| bad())?;
        if optional {
            if !matches!(ty, Ty::F | Ty::F2 | Ty::F3 | Ty::F4) {
                return Err(format!(
                    "line {line}: an optional uniform is a float or a vector"
                ));
            }
            host.optional.push(n.clone());
        }
        host.uniforms.push((ty, n));
        return Ok(());
    }
    let ret = p.ty().map_err(|_| bad())?;
    let name = p.ident().map_err(|_| bad())?;
    p.want("(").map_err(|_| bad())?;
    let mut params = Vec::new();
    while !p.eat(")") {
        if !params.is_empty() {
            p.want(",").map_err(|_| bad())?;
        }
        let ty = p.ty().map_err(|_| bad())?;
        params.push((ty, p.ident().map_err(|_| bad())?));
    }
    if optional {
        if ret != Ty::F {
            return Err(format!("line {line}: an optional function returns a float"));
        }
        host.optional_funcs.push(name.clone());
    }
    host.funcs.push(Func {
        ret,
        name,
        params,
        body: Vec::new(),
    });
    Ok(())
}

pub fn parse(toks: &[Tok]) -> R<Shader> {
    let mut host = Host::default();
    for t in toks.iter().filter(|t| t.kind == Kind::Comment) {
        host_line(&t.text, t.line, &mut host)?;
    }
    let mut p = P {
        t: toks.iter().filter(|t| !t.trivia()).collect(),
        i: 0,
    };
    let mut items = Vec::new();
    while p.peek().is_some() {
        items.push(p.item()?);
    }
    let s = Shader { host, items };
    check(&s)?;
    Ok(s)
}

/// Every name is known, none is taken twice, and none is a word a shader language reserves.
fn check(s: &Shader) -> R<()> {
    let mut globals: HashMap<String, &str> = HashMap::new();
    let mut add = |n: &str, what: &'static str| -> R<()> {
        if RESERVED.contains(&n) || BUILTINS.contains(&n) {
            return Err(format!(
                "{n:?} ({what}) is a word a shader language keeps for itself: pick another name"
            ));
        }
        if let Some(w) = globals.insert(n.to_string(), what) {
            return Err(format!("{n:?} is both a {w} and a {what}"));
        }
        Ok(())
    };
    for (_, n) in &s.host.uniforms {
        add(n, "uniform")?;
    }
    for f in &s.host.funcs {
        add(&f.name, "host function")?;
    }
    for it in &s.items {
        match it {
            Item::Const(_, n, _) => add(n, "constant")?,
            Item::Func(f) => add(&f.name, "function")?,
        }
    }
    let funcs: HashMap<&str, usize> = s
        .host
        .funcs
        .iter()
        .map(|f| (f.name.as_str(), f.params.len()))
        .chain(s.items.iter().filter_map(|i| match i {
            Item::Func(f) => Some((f.name.as_str(), f.params.len())),
            _ => None,
        }))
        .collect();
    let globals: HashSet<String> = globals.into_keys().collect();
    let c = Checker {
        globals: &globals,
        funcs: &funcs,
    };
    for it in &s.items {
        match it {
            Item::Const(_, n, e) => c.expr(e, &[]).map_err(|m| format!("constant {n}: {m}"))?,
            Item::Func(f) => {
                let mut scope = vec![HashSet::new()];
                for (_, p) in &f.params {
                    c.declare(&mut scope, p)?;
                }
                c.stmts(&f.body, &mut scope)
                    .map_err(|m| format!("function {}: {m}", f.name))?;
            }
        }
    }
    Ok(())
}

struct Checker<'a> {
    globals: &'a HashSet<String>,
    funcs: &'a HashMap<&'a str, usize>,
}

impl Checker<'_> {
    fn declare(&self, scope: &mut [HashSet<String>], n: &str) -> R<()> {
        if self.globals.contains(n) || BUILTINS.contains(&n) || RESERVED.contains(&n) {
            return Err(format!(
                "the local {n:?} takes a name already used for something else (the apps' HLSL may #define it)"
            ));
        }
        if scope.iter().any(|s| s.contains(n)) {
            return Err(format!("{n:?} is declared twice"));
        }
        scope.last_mut().unwrap().insert(n.to_string());
        Ok(())
    }
    fn stmts(&self, v: &[Stmt], scope: &mut Vec<HashSet<String>>) -> R<()> {
        scope.push(HashSet::new());
        for s in v {
            self.stmt(s, scope)?;
        }
        scope.pop();
        Ok(())
    }
    fn stmt(&self, s: &Stmt, scope: &mut Vec<HashSet<String>>) -> R<()> {
        match s {
            Stmt::Decl(_, v) => {
                for (n, e) in v {
                    if let Some(e) = e {
                        self.expr(e, scope)?;
                    }
                    self.declare(scope, n)?;
                }
            }
            Stmt::Assign(l, _, r) => {
                self.expr(l, scope)?;
                self.expr(r, scope)?;
            }
            Stmt::Expr(e) => self.expr(e, scope)?,
            Stmt::If(c, a, b) => {
                self.expr(c, scope)?;
                self.stmts(a, scope)?;
                if let Some(b) = b {
                    self.stmts(b, scope)?;
                }
            }
            Stmt::For {
                var,
                from,
                to,
                body,
                ..
            } => {
                self.expr(from, scope)?;
                scope.push(HashSet::new());
                self.declare(scope, var)?;
                self.expr(to, scope)?;
                self.stmts(body, scope)?;
                scope.pop();
            }
            Stmt::Return(e) => {
                if let Some(e) = e {
                    self.expr(e, scope)?;
                }
            }
            Stmt::Break | Stmt::Continue => {}
            Stmt::Block(v) => self.stmts(v, scope)?,
        }
        Ok(())
    }
    fn expr(&self, e: &Expr, scope: &[HashSet<String>]) -> R<()> {
        match e {
            Expr::Num(_) => {}
            Expr::Var(n) => {
                if !self.globals.contains(n)
                    && !scope.iter().any(|s| s.contains(n))
                    && n != "true"
                    && n != "false"
                {
                    return Err(format!(
                        "{n:?} isn't known (an @host uniform, a constant or a local)"
                    ));
                }
            }
            Expr::Call(n, args) => {
                match self.funcs.get(n.as_str()) {
                    Some(&k) if k != args.len() => {
                        return Err(format!("{n} takes {k} values, given {}", args.len()));
                    }
                    Some(_) => {}
                    None if BUILTINS.contains(&n.as_str()) => {}
                    None => {
                        return Err(format!(
                            "{n}() isn't known (a function here, an @host one or a built-in)"
                        ));
                    }
                }
                for a in args {
                    self.expr(a, scope)?;
                }
            }
            Expr::Field(e, f) => {
                if f.len() > 4
                    || !f.chars().all(|c| "xyzw".contains(c))
                        && !f.chars().all(|c| "rgba".contains(c))
                {
                    return Err(format!(".{f} isn't a swizzle (xyzw or rgba, up to four)"));
                }
                self.expr(e, scope)?;
            }
            Expr::Index(a, b) => {
                self.expr(a, scope)?;
                self.expr(b, scope)?;
            }
            Expr::Un(_, a) => self.expr(a, scope)?,
            Expr::Bin(_, a, b) => {
                self.expr(a, scope)?;
                self.expr(b, scope)?;
            }
            Expr::Tern(a, b, c) => {
                self.expr(a, scope)?;
                self.expr(b, scope)?;
                self.expr(c, scope)?;
            }
        }
        Ok(())
    }
}
