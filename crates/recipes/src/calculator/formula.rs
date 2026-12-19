//! A calculator's formula: what it may say, read into a tree, and written twice,
//! as an expression of Tessera's no-eval engine and as Rust. Both are printed
//! from the one tree with the parentheses its precedence needs and no more, so
//! each language works the numbers out in the same order.

/// The most nodes a formula may have: Tessera holds an expression to 256 syntax
/// nodes and 128 steps, and a call of ours is more than one of its nodes.
const MOST_NODES: usize = 64;

/// How deep a formula may nest: Tessera's own limit.
const DEEPEST: usize = 16;

/// The most significant digits a number may have and be what `f64` holds.
const DIGITS: usize = 15;

/// The words a formula keeps for itself, which no input or output may be called.
pub(crate) const WORDS: [&str; 11] = [
    "if", "then", "else", "and", "or", "not", "pow", "min", "max", "round", "abs",
];

/// What a node is worth: a number, or whether something holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A number.
    Number,
    /// A comparison, or `and`, `or` and `not` of them.
    Flag,
}

/// An operator between two nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
    Less,
    AtMost,
    More,
    AtLeast,
    Equal,
    And,
    Or,
}

impl Op {
    /// How tightly it binds, the same in JavaScript and in Rust.
    fn precedence(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::Less | Self::AtMost | Self::More | Self::AtLeast | Self::Equal => 3,
            Self::Add | Self::Subtract => 4,
            Self::Multiply | Self::Divide => 5,
        }
    }

    /// Whether it compares two numbers.
    fn compares(self) -> bool {
        self.precedence() == 3
    }

    /// Its text in `to`.
    fn text(self, to: Language) -> &'static str {
        match (self, to) {
            (Self::Add, _) => "+",
            (Self::Subtract, _) => "-",
            (Self::Multiply, _) => "*",
            (Self::Divide, _) => "/",
            (Self::Less, _) => "<",
            (Self::AtMost, _) => "<=",
            (Self::More, _) => ">",
            (Self::AtLeast, _) => ">=",
            (Self::Equal, Language::Browser) => "===",
            (Self::Equal, Language::Rust) => "==",
            (Self::And, _) => "&&",
            (Self::Or, _) => "||",
        }
    }
}

/// A function a formula may call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Function {
    Pow,
    Min,
    Max,
    Round,
    Abs,
}

impl Function {
    /// The function a name calls, and how many arguments it takes.
    fn named(name: &str) -> Option<(Self, usize)> {
        match name {
            "pow" => Some((Self::Pow, 2)),
            "min" => Some((Self::Min, 2)),
            "max" => Some((Self::Max, 2)),
            "round" => Some((Self::Round, 1)),
            "abs" => Some((Self::Abs, 1)),
            _ => None,
        }
    }
}

/// The language a formula is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    /// An expression of Tessera's no-eval engine.
    Browser,
    /// Rust, over `f64`.
    Rust,
}

/// A formula read into a tree.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    /// A number, as it was written: digits, and a point and digits.
    Number(String),
    /// An input, or an output before this one.
    Name(String),
    /// Minus what follows.
    Negative(Box<Node>),
    /// The opposite of a flag.
    Not(Box<Node>),
    /// Two nodes and what is between them.
    Binary(Op, Box<Node>, Box<Node>),
    /// One number or another, as a flag holds.
    If(Box<Node>, Box<Node>, Box<Node>),
    /// A function of its arguments.
    Call(Function, Vec<Node>),
}

/// One piece of a formula's text.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(String),
    Word(String),
    Symbol(&'static str),
}

/// The symbols, the longest first.
const SYMBOLS: [&str; 11] = ["<=", ">=", "+", "-", "*", "/", "(", ")", ",", "<", ">"];

/// `text` as tokens, or why it cannot be.
fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        if first.is_ascii_digit() {
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(rest.len());
            let number = rest.get(..end).unwrap_or_default();
            if number.matches('.').count() > 1 || number.ends_with('.') {
                return Err(format!(
                    "`{number}` is no number: digits, and a point and digits"
                ));
            }
            if number.chars().filter(char::is_ascii_digit).count() > DIGITS {
                return Err(format!(
                    "`{number}` has more digits than a number here holds, {DIGITS}"
                ));
            }
            out.push(Token::Number(number.to_owned()));
            rest = rest.get(end..).unwrap_or_default();
        } else if first.is_ascii_lowercase() {
            let end = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
                .unwrap_or(rest.len());
            out.push(Token::Word(rest.get(..end).unwrap_or_default().to_owned()));
            rest = rest.get(end..).unwrap_or_default();
        } else if first == '=' {
            out.push(Token::Symbol("="));
            rest = rest.get(1..).unwrap_or_default();
        } else if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            out.push(Token::Symbol(symbol));
            rest = rest.get(symbol.len()..).unwrap_or_default();
        } else {
            return Err(format!("`{first}` is not in what a formula may say"));
        }
        rest = rest.trim_start();
    }
    Ok(out)
}

/// What reads a formula's tokens into a tree.
struct Reader {
    /// The tokens.
    tokens: Vec<Token>,
    /// The next one.
    at: usize,
    /// How deep it is now.
    depth: usize,
}

impl Reader {
    /// The next token, which it does not take.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    /// Takes the next token when it is `symbol`.
    fn symbol(&mut self, symbol: &str) -> bool {
        let is = self.peek() == Some(&Token::Symbol(symbol_of(symbol)));
        self.at += usize::from(is);
        is
    }

    /// Takes the next token when it is the word `word`.
    fn word(&mut self, word: &str) -> bool {
        let is = matches!(self.peek(), Some(Token::Word(one)) if one == word);
        self.at += usize::from(is);
        is
    }

    /// Takes the next token, which must be `what`.
    fn expect(&mut self, what: &str, taken: bool) -> Result<(), String> {
        if taken {
            Ok(())
        } else {
            Err(format!("`{what}` is wanted {}", self.here()))
        }
    }

    /// Where it is, for a message.
    fn here(&self) -> String {
        match self.peek() {
            None => "at the end".to_owned(),
            Some(Token::Number(text) | Token::Word(text)) => format!("before `{text}`"),
            Some(Token::Symbol(symbol)) => format!("before `{symbol}`"),
        }
    }

    /// A whole formula: an `if`, or what an `or` joins.
    fn formula(&mut self) -> Result<Node, String> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(format!("it nests deeper than {DEEPEST}"));
        }
        let node = if self.word("if") {
            let flag = self.formula()?;
            let taken = self.word("then");
            self.expect("then", taken)?;
            let yes = self.formula()?;
            let taken = self.word("else");
            self.expect("else", taken)?;
            let no = self.formula()?;
            Node::If(Box::new(flag), Box::new(yes), Box::new(no))
        } else {
            self.joined()?
        };
        self.depth -= 1;
        Ok(node)
    }

    /// What `or`, then `and`, join.
    fn joined(&mut self) -> Result<Node, String> {
        let mut node = self.all()?;
        while self.word("or") {
            node = Node::Binary(Op::Or, Box::new(node), Box::new(self.all()?));
        }
        Ok(node)
    }

    /// What `and` joins.
    fn all(&mut self) -> Result<Node, String> {
        let mut node = self.negated()?;
        while self.word("and") {
            node = Node::Binary(Op::And, Box::new(node), Box::new(self.negated()?));
        }
        Ok(node)
    }

    /// A comparison, or `not` one.
    fn negated(&mut self) -> Result<Node, String> {
        if self.word("not") {
            return Ok(Node::Not(Box::new(self.negated()?)));
        }
        let left = self.sum()?;
        let op = [
            ("<=", Op::AtMost),
            (">=", Op::AtLeast),
            ("<", Op::Less),
            (">", Op::More),
            ("=", Op::Equal),
        ]
        .into_iter()
        .find(|(symbol, _)| self.symbol(symbol));
        Ok(match op {
            Some((_, op)) => Node::Binary(op, Box::new(left), Box::new(self.sum()?)),
            None => left,
        })
    }

    /// What `+` and `-` join.
    fn sum(&mut self) -> Result<Node, String> {
        let mut node = self.product()?;
        loop {
            let op = if self.symbol("+") {
                Op::Add
            } else if self.symbol("-") {
                Op::Subtract
            } else {
                return Ok(node);
            };
            node = Node::Binary(op, Box::new(node), Box::new(self.product()?));
        }
    }

    /// What `*` and `/` join.
    fn product(&mut self) -> Result<Node, String> {
        let mut node = self.unary()?;
        loop {
            let op = if self.symbol("*") {
                Op::Multiply
            } else if self.symbol("/") {
                Op::Divide
            } else {
                return Ok(node);
            };
            node = Node::Binary(op, Box::new(node), Box::new(self.unary()?));
        }
    }

    /// Minus a number, or a number.
    fn unary(&mut self) -> Result<Node, String> {
        if self.symbol("-") {
            return Ok(Node::Negative(Box::new(self.unary()?)));
        }
        self.atom()
    }

    /// A number, a name, a call or a formula in parentheses.
    fn atom(&mut self) -> Result<Node, String> {
        let here = self.here();
        match self.tokens.get(self.at).cloned() {
            Some(Token::Number(text)) => {
                self.at += 1;
                Ok(Node::Number(text))
            }
            Some(Token::Word(name)) if Function::named(&name).is_some() => {
                self.at += 1;
                let (function, count) = Function::named(&name).unwrap_or((Function::Abs, 1));
                let taken = self.symbol("(");
                self.expect("(", taken)?;
                let mut arguments = vec![self.formula()?];
                while self.symbol(",") {
                    arguments.push(self.formula()?);
                }
                let taken = self.symbol(")");
                self.expect(")", taken)?;
                if arguments.len() == count {
                    Ok(Node::Call(function, arguments))
                } else {
                    Err(format!(
                        "`{name}` takes {count}, and is given {}",
                        arguments.len()
                    ))
                }
            }
            Some(Token::Word(name)) if WORDS.contains(&name.as_str()) => Err(format!(
                "`{name}` is a word of the formula's own, and stands {here} where a number is wanted"
            )),
            Some(Token::Word(name)) => {
                self.at += 1;
                Ok(Node::Name(name))
            }
            Some(Token::Symbol("(")) => {
                self.at += 1;
                let node = self.formula()?;
                let taken = self.symbol(")");
                self.expect(")", taken)?;
                Ok(node)
            }
            _ => Err(format!("a number is wanted {here}")),
        }
    }
}

/// The static text of `symbol`, as [`Token::Symbol`] holds it.
fn symbol_of(symbol: &str) -> &'static str {
    ["=", "<=", ">=", "+", "-", "*", "/", "(", ")", ",", "<", ">"]
        .into_iter()
        .find(|one| *one == symbol)
        .unwrap_or("")
}

impl Node {
    /// `text` read as a formula, or why it cannot be.
    pub(crate) fn read(text: &str) -> Result<Self, String> {
        let mut reader = Reader {
            tokens: tokens(text)?,
            at: 0,
            depth: 0,
        };
        if reader.tokens.is_empty() {
            return Err("it says nothing".to_owned());
        }
        let node = reader.formula()?;
        if reader.at < reader.tokens.len() {
            return Err(format!("it goes on {}, where it should end", reader.here()));
        }
        if node.count() > MOST_NODES {
            return Err(format!(
                "it has more than {MOST_NODES} parts; make two outputs of it"
            ));
        }
        Ok(node)
    }

    /// How many nodes it has.
    fn count(&self) -> usize {
        1 + match self {
            Self::Number(_) | Self::Name(_) => 0,
            Self::Negative(node) | Self::Not(node) => node.count(),
            Self::Binary(_, left, right) => left.count() + right.count(),
            Self::If(flag, yes, no) => flag.count() + yes.count() + no.count(),
            Self::Call(_, arguments) => arguments.iter().map(Self::count).sum(),
        }
    }

    /// The names it reads, each once, in the order it reads them.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.gather(&mut out);
        out
    }

    /// Adds the names it reads to `out`.
    fn gather(&self, out: &mut Vec<String>) {
        match self {
            Self::Number(_) => {}
            Self::Name(name) => {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            Self::Negative(node) | Self::Not(node) => node.gather(out),
            Self::Binary(_, left, right) => {
                left.gather(out);
                right.gather(out);
            }
            Self::If(flag, yes, no) => {
                flag.gather(out);
                yes.gather(out);
                no.gather(out);
            }
            Self::Call(_, arguments) => {
                for one in arguments {
                    one.gather(out);
                }
            }
        }
    }

    /// What it is worth, or why its parts do not fit.
    pub(crate) fn kind(&self) -> Result<Kind, String> {
        let number = |node: &Self, what: &str| match node.kind()? {
            Kind::Number => Ok(()),
            Kind::Flag => Err(format!("{what} is a comparison, where a number is wanted")),
        };
        let flag = |node: &Self, what: &str| match node.kind()? {
            Kind::Flag => Ok(()),
            Kind::Number => Err(format!("{what} is a number, where a comparison is wanted")),
        };
        match self {
            Self::Number(_) | Self::Name(_) => Ok(Kind::Number),
            Self::Negative(node) => number(node, "what `-` is before").map(|()| Kind::Number),
            Self::Not(node) => flag(node, "what `not` is before").map(|()| Kind::Flag),
            Self::Binary(op, left, right) => {
                let joins = matches!(op, Op::And | Op::Or);
                let check = if joins { flag } else { number };
                let what = format!("a side of `{}`", op.text(Language::Rust));
                check(left, &what)?;
                check(right, &what)?;
                Ok(if joins || op.compares() {
                    Kind::Flag
                } else {
                    Kind::Number
                })
            }
            Self::If(test, yes, no) => {
                flag(test, "what `if` asks")?;
                number(yes, "what `then` gives")?;
                number(no, "what `else` gives")?;
                Ok(Kind::Number)
            }
            Self::Call(_, arguments) => {
                for one in arguments {
                    number(one, "an argument")?;
                }
                Ok(Kind::Number)
            }
        }
    }

    /// It in `to`, each name written by `name`.
    pub(crate) fn written(&self, to: Language, name: &dyn Fn(&str) -> String) -> String {
        self.at(0, to, name)
    }

    /// It in `to`, in parentheses when it binds less tightly than `least`.
    fn at(&self, least: u8, to: Language, name: &dyn Fn(&str) -> String) -> String {
        let (binds, text) = match self {
            Self::Number(text) => (7, number(text, to)),
            Self::Name(one) => (7, name(one)),
            Self::Negative(node) | Self::Not(node) => {
                let sign = if matches!(self, Self::Negative(_)) {
                    "-"
                } else {
                    "!"
                };
                // `--x` is a decrement in JavaScript, so a sign before a sign is
                // in parentheses.
                let inner = if matches!(**node, Self::Negative(_) | Self::Not(_)) {
                    8
                } else {
                    6
                };
                (6, format!("{sign}{}", node.at(inner, to, name)))
            }
            Self::Binary(op, left, right) => {
                let binds = op.precedence();
                // Left to right: the right side of the same precedence is in
                // parentheses, and so is either side of a comparison.
                let left_least = if op.compares() { binds + 1 } else { binds };
                let text = format!(
                    "{} {} {}",
                    left.at(left_least, to, name),
                    op.text(to),
                    right.at(binds + 1, to, name)
                );
                (binds, text)
            }
            Self::If(holds, yes, no) => {
                let text = match to {
                    Language::Browser => format!(
                        "{} ? {} : {}",
                        holds.at(1, to, name),
                        yes.at(0, to, name),
                        no.at(0, to, name)
                    ),
                    // An `if` in the `else` is `else if`, as clippy has it.
                    Language::Rust if matches!(**no, Self::If(..)) => format!(
                        "if {} {{ {} }} else {}",
                        holds.at(0, to, name),
                        yes.at(0, to, name),
                        no.at(0, to, name)
                    ),
                    Language::Rust => format!(
                        "if {} {{ {} }} else {{ {} }}",
                        holds.at(0, to, name),
                        yes.at(0, to, name),
                        no.at(0, to, name)
                    ),
                };
                (0, text)
            }
            Self::Call(function, arguments) => {
                let texts: Vec<String> = arguments.iter().map(|one| one.at(0, to, name)).collect();
                call(*function, &texts, to)
            }
        };
        if binds < least {
            format!("({text})")
        } else {
            text
        }
    }
}

/// The number `text` in `to`: Rust's has a point.
fn number(text: &str, to: Language) -> String {
    match to {
        Language::Rust if !text.contains('.') => format!("{text}.0"),
        _ => text.to_owned(),
    }
}

/// A call of `function` on `arguments`, with how tightly it binds.
fn call(function: Function, arguments: &[String], to: Language) -> (u8, String) {
    let joined = arguments.join(", ");
    let first = arguments.first().cloned().unwrap_or_default();
    match (function, to) {
        (Function::Pow, Language::Browser) => (7, format!("Math.pow({joined})")),
        (Function::Min, Language::Browser) => (7, format!("Math.min({joined})")),
        (Function::Max, Language::Browser) => (7, format!("Math.max({joined})")),
        (Function::Abs, Language::Browser) => (7, format!("Math.abs({joined})")),
        // Half away from zero, as Rust's `round`: JavaScript's goes up.
        (Function::Round, Language::Browser) => (
            5,
            format!("Math.sign({first}) * Math.round(Math.abs({first}))"),
        ),
        (Function::Pow, Language::Rust) => (7, format!("f64::powf({joined})")),
        (Function::Min, Language::Rust) => (7, format!("f64::min({joined})")),
        (Function::Max, Language::Rust) => (7, format!("f64::max({joined})")),
        (Function::Abs, Language::Rust) => (7, format!("f64::abs({joined})")),
        (Function::Round, Language::Rust) => (7, format!("f64::round({joined})")),
    }
}
