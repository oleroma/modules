//! Splits the shader source into tokens, keeping its comments and spaces so the shader languages
//! come out as written.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ident,
    Num,
    Punct,
    Comment,
    Space,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

impl Tok {
    pub fn trivia(&self) -> bool {
        matches!(self.kind, Kind::Comment | Kind::Space)
    }
    pub fn is(&self, s: &str) -> bool {
        matches!(self.kind, Kind::Punct | Kind::Ident) && self.text == s
    }
}

const PUNCT2: [&str; 12] = [
    "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/=", "++", "--",
];

pub fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = src.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < b.len() {
        let c = b[i];
        let start = i;
        let kind;
        if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            kind = Kind::Comment;
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            if i + 1 >= b.len() {
                return Err(format!("line {line}: a /* comment never ends"));
            }
            i += 2;
            kind = Kind::Comment;
        } else if c.is_whitespace() {
            while i < b.len() && b[i].is_whitespace() {
                i += 1;
            }
            kind = Kind::Space;
        } else if c.is_ascii_alphabetic() || c == '_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '_') {
                i += 1;
            }
            kind = Kind::Ident;
        } else if c.is_ascii_digit()
            || (c == '.' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && !after_value(&out))
        {
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                let mut j = i + 1;
                if j < b.len() && (b[j] == '+' || b[j] == '-') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            if i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == '_') {
                return Err(format!(
                    "line {line}: a number with a suffix ({}): write plain numbers",
                    src_slice(&b, start, i + 1)
                ));
            }
            kind = Kind::Num;
        } else {
            let two: String = b[i..(i + 2).min(b.len())].iter().collect();
            if PUNCT2.contains(&two.as_str()) {
                i += 2;
            } else if "+-*/<>=!?:;,.(){}[]%".contains(c) {
                i += 1;
            } else {
                return Err(format!("line {line}: unexpected character {c:?}"));
            }
            kind = Kind::Punct;
        }
        let text = src_slice(&b, start, i);
        let nl = text.matches('\n').count();
        out.push(Tok { kind, text, line });
        line += nl;
    }
    Ok(out)
}

fn src_slice(b: &[char], s: usize, e: usize) -> String {
    b[s..e.min(b.len())].iter().collect()
}

/// Whether the last real token ends a value (so a following `.` is a field, not a number).
fn after_value(out: &[Tok]) -> bool {
    match out.iter().rev().find(|t| !t.trivia()) {
        Some(t) => t.kind == Kind::Ident || t.kind == Kind::Num || t.is(")") || t.is("]"),
        None => false,
    }
}
