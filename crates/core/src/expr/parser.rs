//! Tokeniser and Pratt parser for the formula language.
//!
//! The syntax is the arithmetic subset of Python that the old app accepted
//! through `eval`, plus pandas-query style comparisons and boolean operators
//! for row filters. Nothing here can name a builtin, import, or attribute.

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Name(String),
    /// A backtick-quoted column reference: `` `flow rate` ``.
    Column(String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    /// Chained comparison `a < b <= c`, evaluated pairwise and AND-ed.
    Compare(Box<Expr>, Vec<(CompareOp, Expr)>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Backtick(String),
    Op(&'static str),
    LParen,
    RParen,
    Comma,
}

const OPERATORS: &[&str] = &[
    "**", "//", "<=", ">=", "==", "!=", "+", "-", "*", "/", "%", "<", ">", "&", "|", "~",
];

pub fn isIdentStart(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

pub fn isIdentChar(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn tokenize(src: &str) -> Result<Vec<(Token, usize)>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let text: String = chars[start..i].iter().filter(|&&c| c != '_').collect();
            let value = text.parse::<f64>().map_err(|_| syntaxError(src, start))?;
            if i < chars.len() && isIdentStart(chars[i]) {
                return Err(syntaxError(src, i));
            }
            out.push((Token::Num(value), start));
            continue;
        }
        if isIdentStart(c) {
            while i < chars.len() && isIdentChar(chars[i]) {
                i += 1;
            }
            out.push((Token::Ident(chars[start..i].iter().collect()), start));
            continue;
        }
        if c == '`' {
            let close = chars[i + 1..]
                .iter()
                .position(|&c| c == '`')
                .ok_or_else(|| format!("Unclosed backtick at position {}", start + 1))?;
            let name: String = chars[i + 1..i + 1 + close].iter().collect();
            if name.is_empty() {
                return Err(syntaxError(src, start));
            }
            out.push((Token::Backtick(name), start));
            i += close + 2;
            continue;
        }
        match c {
            '(' => out.push((Token::LParen, start)),
            ')' => out.push((Token::RParen, start)),
            ',' => out.push((Token::Comma, start)),
            _ => {
                let rest: String = chars[i..chars.len().min(i + 2)].iter().collect();
                let op = OPERATORS
                    .iter()
                    .find(|op| rest.starts_with(*op))
                    .ok_or_else(|| syntaxError(src, start))?;
                out.push((Token::Op(op), start));
                i += op.chars().count();
                continue;
            }
        }
        i += 1;
    }
    Ok(out)
}

fn syntaxError(_src: &str, pos: usize) -> String {
    format!("invalid syntax at position {}", pos + 1)
}

pub fn parse(src: &str) -> Result<Expr, String> {
    let tokens = tokenize(src)?;
    if tokens.is_empty() {
        return Err("Expression is empty".into());
    }
    let mut p = Parser { tokens, pos: 0, src };
    let expr = p.orExpr()?;
    if p.pos < p.tokens.len() {
        return Err(syntaxError(src, p.tokens[p.pos].1));
    }
    Ok(expr)
}

struct Parser<'a> {
    tokens: Vec<(Token, usize)>,
    pos: usize,
    src: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos).map(|(t, _)| t)
    }

    fn error(&self) -> String {
        match self.tokens.get(self.pos) {
            Some((_, at)) => syntaxError(self.src, *at),
            None => "unexpected end of expression".into(),
        }
    }

    fn eatOp(&mut self, op: &str) -> bool {
        if matches!(self.peek(), Some(Token::Op(o)) if *o == op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eatKeyword(&mut self, kw: &str) -> bool {
        if matches!(self.peek(), Some(Token::Ident(i)) if i == kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    // pandas.eval gives `&`/`|` the precedence of `and`/`or`, which is what
    // lets a filter read naturally: `y > 0 & x < 5`.
    fn orExpr(&mut self) -> Result<Expr, String> {
        let mut lhs = self.andExpr()?;
        while self.eatKeyword("or") || self.eatOp("|") {
            let rhs = self.andExpr()?;
            lhs = Expr::Binary(BinaryOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn andExpr(&mut self) -> Result<Expr, String> {
        let mut lhs = self.notExpr()?;
        while self.eatKeyword("and") || self.eatOp("&") {
            let rhs = self.notExpr()?;
            lhs = Expr::Binary(BinaryOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn notExpr(&mut self) -> Result<Expr, String> {
        if self.eatKeyword("not") {
            return Ok(Expr::Unary(UnaryOp::Not, Box::new(self.notExpr()?)));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expr, String> {
        let first = self.arith()?;
        let mut rest = Vec::new();
        loop {
            let op = match self.peek() {
                Some(Token::Op("<")) => CompareOp::Lt,
                Some(Token::Op("<=")) => CompareOp::Le,
                Some(Token::Op(">")) => CompareOp::Gt,
                Some(Token::Op(">=")) => CompareOp::Ge,
                Some(Token::Op("==")) => CompareOp::Eq,
                Some(Token::Op("!=")) => CompareOp::Ne,
                _ => break,
            };
            self.pos += 1;
            rest.push((op, self.arith()?));
        }
        Ok(if rest.is_empty() { first } else { Expr::Compare(Box::new(first), rest) })
    }

    fn arith(&mut self) -> Result<Expr, String> {
        let mut lhs = self.term()?;
        loop {
            let op = if self.eatOp("+") {
                BinaryOp::Add
            } else if self.eatOp("-") {
                BinaryOp::Sub
            } else {
                break;
            };
            let rhs = self.term()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut lhs = self.unary()?;
        loop {
            let op = if self.eatOp("*") {
                BinaryOp::Mul
            } else if self.eatOp("//") {
                BinaryOp::FloorDiv
            } else if self.eatOp("/") {
                BinaryOp::Div
            } else if self.eatOp("%") {
                BinaryOp::Mod
            } else {
                break;
            };
            let rhs = self.unary()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    // Python: unary minus binds looser than `**` on its right, so -x**2 is
    // -(x**2), while the exponent itself may carry a sign (x**-2).
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eatOp("-") {
            return Ok(Expr::Unary(UnaryOp::Neg, Box::new(self.unary()?)));
        }
        if self.eatOp("+") {
            return Ok(Expr::Unary(UnaryOp::Pos, Box::new(self.unary()?)));
        }
        if self.eatOp("~") {
            return Ok(Expr::Unary(UnaryOp::Not, Box::new(self.unary()?)));
        }
        self.power()
    }

    fn power(&mut self) -> Result<Expr, String> {
        let base = self.primary()?;
        if self.eatOp("**") {
            let exponent = self.unary()?;
            return Ok(Expr::Binary(BinaryOp::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let (token, _) = self.tokens.get(self.pos).cloned().ok_or_else(|| self.error())?;
        match token {
            Token::Num(v) => {
                self.pos += 1;
                Ok(Expr::Num(v))
            }
            Token::Backtick(name) => {
                self.pos += 1;
                Ok(Expr::Column(name))
            }
            Token::Ident(name) => {
                if matches!(name.as_str(), "and" | "or" | "not" | "lambda" | "import" | "if" | "else" | "for" | "in" | "is") {
                    return Err(self.error());
                }
                self.pos += 1;
                if self.peek() == Some(&Token::LParen) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&Token::RParen) {
                        loop {
                            args.push(self.orExpr()?);
                            if self.peek() == Some(&Token::Comma) {
                                self.pos += 1;
                                continue;
                            }
                            break;
                        }
                    }
                    if self.peek() != Some(&Token::RParen) {
                        return Err(self.error());
                    }
                    self.pos += 1;
                    return Ok(Expr::Call(name, args));
                }
                Ok(match name.as_str() {
                    "True" => Expr::Num(1.0),
                    "False" => Expr::Num(0.0),
                    _ => Expr::Name(name),
                })
            }
            Token::LParen => {
                self.pos += 1;
                let inner = self.orExpr()?;
                if self.peek() != Some(&Token::RParen) {
                    return Err(self.error());
                }
                self.pos += 1;
                Ok(inner)
            }
            _ => Err(self.error()),
        }
    }
}

/// Every bare name and backtick column the expression mentions.
pub fn collectNames(expr: &Expr, names: &mut Vec<String>, columns: &mut Vec<String>) {
    match expr {
        Expr::Num(_) => {}
        Expr::Name(n) => names.push(n.clone()),
        Expr::Column(c) => columns.push(c.clone()),
        Expr::Unary(_, e) => collectNames(e, names, columns),
        Expr::Binary(_, a, b) => {
            collectNames(a, names, columns);
            collectNames(b, names, columns);
        }
        Expr::Compare(first, rest) => {
            collectNames(first, names, columns);
            for (_, e) in rest {
                collectNames(e, names, columns);
            }
        }
        Expr::Call(_, args) => {
            for a in args {
                collectNames(a, names, columns);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(v: f64) -> Box<Expr> {
        Box::new(Expr::Num(v))
    }

    #[test]
    fn powerIsRightAssociativeAndBindsTighterThanNegation() {
        assert_eq!(
            parse("-2**2").unwrap(),
            Expr::Unary(UnaryOp::Neg, Box::new(Expr::Binary(BinaryOp::Pow, num(2.0), num(2.0))))
        );
        assert_eq!(
            parse("2**3**2").unwrap(),
            Expr::Binary(BinaryOp::Pow, num(2.0), Box::new(Expr::Binary(BinaryOp::Pow, num(3.0), num(2.0))))
        );
        assert!(parse("x**-2").is_ok());
    }

    #[test]
    fn backticksAndCalls() {
        assert_eq!(
            parse("sin(`flow rate`, 2)").unwrap(),
            Expr::Call("sin".into(), vec![Expr::Column("flow rate".into()), Expr::Num(2.0)])
        );
    }

    #[test]
    fn chainedComparison() {
        assert!(matches!(parse("0 < x <= 5").unwrap(), Expr::Compare(_, rest) if rest.len() == 2));
    }

    #[test]
    fn syntaxErrors() {
        for bad in ["", "1 +", "(1", "a b", "1 2", "`x", "``", "x.y", "__import__('os')(", "3abc", "lambda: 1", "a = 1"] {
            assert!(parse(bad).is_err(), "{bad} should not parse");
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(parse("1e-3").unwrap(), Expr::Num(0.001));
        assert_eq!(parse(".5").unwrap(), Expr::Num(0.5));
        assert_eq!(parse("1_000").unwrap(), Expr::Num(1000.0));
    }
}
