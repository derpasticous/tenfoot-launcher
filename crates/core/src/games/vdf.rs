//! Valve's text format (`.vdf`, `.acf`): quoted keys, each with a quoted value
//! or a block in braces. Reads as much as Steam's library files use.

/// How deep blocks may go: a damaged file must not use up the stack.
const DEEPEST: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Block(Block),
}

/// The pairs in the order of the file; a key may stand there more than once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block(Vec<(String, Value)>);

impl Block {
    /// The first value with this key, upper and lower case alike (as Steam does).
    fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            Value::Block(_) => None,
        }
    }

    pub fn block(&self, key: &str) -> Option<&Block> {
        match self.get(key)? {
            Value::Block(block) => Some(block),
            Value::Text(_) => None,
        }
    }

    pub fn pairs(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Open,
    Close,
}

/// `None` when the file is damaged or cut off (Steam may be writing it).
pub fn parse(text: &str) -> Option<Block> {
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut tokens = std::iter::from_fn(move || next_token(&mut chars));
    block(&mut tokens, 0)
}

fn block(tokens: &mut impl Iterator<Item = Option<Token>>, depth: usize) -> Option<Block> {
    if depth > DEEPEST {
        return None;
    }
    let mut pairs = Vec::new();
    loop {
        let key = match tokens.next() {
            None => return (depth == 0).then_some(Block(pairs)),
            Some(Some(Token::Close)) if depth > 0 => return Some(Block(pairs)),
            Some(Some(Token::Text(key))) => key,
            Some(_) => return None,
        };
        let value = match tokens.next()?? {
            Token::Text(text) => Value::Text(text),
            Token::Open => Value::Block(block(tokens, depth + 1)?),
            Token::Close => return None,
        };
        pairs.push((key, value));
    }
}

/// The next token; `Some(None)` for a text that does not end.
fn next_token(chars: &mut std::iter::Peekable<impl Iterator<Item = char>>) -> Option<Option<Token>> {
    loop {
        match chars.next()? {
            c if c.is_whitespace() => {}
            '/' if chars.peek() == Some(&'/') => while chars.next().is_some_and(|c| c != '\n') {},
            '{' => return Some(Some(Token::Open)),
            '}' => return Some(Some(Token::Close)),
            '"' => return Some(quoted(chars).map(Token::Text)),
            first => {
                let mut word = String::from(first);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !matches!(c, '"' | '{' | '}')) {
                    word.push(c);
                }
                return Some(Some(Token::Text(word)));
            }
        }
    }
}

fn quoted(chars: &mut impl Iterator<Item = char>) -> Option<String> {
    let mut text = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(text),
            '\\' => match chars.next()? {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                c @ ('\\' | '"') => text.push(c),
                c => text.extend(['\\', c]),
            },
            c => text.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_values_comments_and_escapes_are_read() {
        let file = parse(
            "\u{feff}// made by Steam\n\"AppState\"\n{\n\t\"name\"\t\t\"The \\\"Best\\\" Game\"\n\t\"path\" \"C:\\\\Games\"\n\tbare 4\n\t\"in\" { \"a\" \"1\" }\n}\n",
        )
        .expect("it reads");
        let state = file.block("appstate").expect("the case does not matter");
        assert_eq!(state.text("name"), Some("The \"Best\" Game"));
        assert_eq!(state.text("path"), Some(r"C:\Games"));
        assert_eq!(state.text("BARE"), Some("4"));
        assert_eq!(state.block("in").and_then(|b| b.text("a")), Some("1"));
        assert_eq!(state.text("in"), None);
    }

    #[test]
    fn a_damaged_or_cut_off_file_is_none() {
        for text in ["\"a\" {", "\"a\"", "\"a", "}", "{ }", "\"a\" { \"b\" } }", "\"a\" \"b\\"] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(parse(""), Some(Block::default()));
        assert_eq!(parse(&"\"a\" {".repeat(10_000)), None, "no stack overflow");
    }

    proptest::proptest! {
        #[test]
        fn any_text_is_read_or_refused(text in "[\"{}/\\\\ab \n]{0,60}") {
            let _ = parse(&text);
        }
    }
}
