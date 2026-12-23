use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    pub offset: usize,
    pub message: String,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "format error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for FormatError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    String,
    Comment,
    Symbol,
}

#[derive(Debug, Clone)]
struct Lexeme {
    text: String,
    kind: Kind,
    line: usize,
}

fn lex(source: &str) -> Result<Vec<Lexeme>, FormatError> {
    let chars = source.char_indices().collect::<Vec<_>>();
    let line_breaks = source
        .bytes()
        .enumerate()
        .filter_map(|(offset, byte)| (byte == b'\n').then_some(offset))
        .collect::<Vec<_>>();
    let line_at = |offset: usize| {
        line_breaks.partition_point(|line_break| *line_break < offset) + 1
    };
    let mut result = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let (offset, ch) = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch == '/' && chars.get(index + 1).map(|item| item.1) == Some('/') {
            let start = index;
            index += 2;
            while index < chars.len() && chars[index].1 != '\n' {
                index += 1;
            }
            let end = chars.get(index).map_or(source.len(), |item| item.0);
            result.push(Lexeme {
                text: source[chars[start].0..end].to_string(),
                kind: Kind::Comment,
                line: line_at(chars[start].0),
            });
            continue;
        }
        if ch == '/' && chars.get(index + 1).map(|item| item.1) == Some('*') {
            let start = index;
            index += 2;
            let mut nesting = 1usize;
            while nesting > 0 {
                if index + 1 >= chars.len() {
                    break;
                }
                if chars[index].1 == '/' && chars[index + 1].1 == '*' {
                    nesting += 1;
                    index += 2;
                } else if chars[index].1 == '*' && chars[index + 1].1 == '/' {
                    nesting -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            if nesting != 0 {
                return Err(FormatError {
                    offset,
                    message: "unterminated block comment".to_string(),
                });
            }
            let end = chars[index - 1].0 + chars[index - 1].1.len_utf8();
            result.push(Lexeme {
                text: source[chars[start].0..end].to_string(),
                kind: Kind::Comment,
                line: line_at(chars[start].0),
            });
            continue;
        }
        if ch == '"' {
            let start = index;
            index += 1;
            let mut escaped = false;
            let mut closed = false;
            while index < chars.len() {
                let current = chars[index].1;
                if current == '\n' {
                    break;
                }
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == '"' {
                    index += 1;
                    closed = true;
                    break;
                }
                index += 1;
            }
            if !closed {
                return Err(FormatError {
                    offset,
                    message: "unterminated string literal".to_string(),
                });
            }
            let end = chars[index - 1].0 + chars[index - 1].1.len_utf8();
            result.push(Lexeme {
                text: source[chars[start].0..end].to_string(),
                kind: Kind::String,
                line: line_at(chars[start].0),
            });
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].1.is_alphanumeric() || chars[index].1 == '_')
            {
                index += 1;
            }
            let end = chars.get(index).map_or(source.len(), |item| item.0);
            result.push(Lexeme {
                text: source[chars[start].0..end].to_string(),
                kind: Kind::Word,
                line: line_at(chars[start].0),
            });
            continue;
        }
        let remaining = &source[offset..];
        let symbol = ["..=", "=>", "::", "..", "==", "!=", "<=", ">=", "&&", "||"]
            .iter()
            .find(|candidate| remaining.starts_with(**candidate))
            .copied()
            .unwrap_or_else(|| {
                let end = offset + ch.len_utf8();
                &source[offset..end]
            });
        result.push(Lexeme {
            text: symbol.to_string(),
            kind: Kind::Symbol,
            line: line_at(offset),
        });
        index += symbol.chars().count();
    }
    Ok(result)
}

fn line_has_content(output: &str) -> bool {
    output.rsplit('\n').next().is_some_and(|line| !line.is_empty())
}

fn trim_line_end(output: &mut String) {
    while output.ends_with(' ') || output.ends_with('\t') {
        output.pop();
    }
}

fn newline(output: &mut String) {
    trim_line_end(output);
    if !output.ends_with('\n') {
        output.push('\n');
    }
}

fn indent(output: &mut String, depth: usize) {
    if !line_has_content(output) {
        output.push_str(&"  ".repeat(depth));
    }
}

pub fn format(source: &str) -> Result<String, FormatError> {
    let tokens = lex(source)?;
    let mut output = String::new();
    let mut depth = 0usize;
    let mut previous: Option<Lexeme> = None;
    let mut pending_space = false;
    let mut index = 0;

    while index < tokens.len() {
        let token = &tokens[index];
        if token.kind == Kind::Comment {
            indent(&mut output, depth);
            if line_has_content(&output)
                && !output.chars().last().is_some_and(char::is_whitespace)
            {
                output.push(' ');
            }
            output.push_str(&token.text);
            let force_newline = previous.as_ref().is_some_and(|prev| {
                prev.line == token.line && matches!(prev.text.as_str(), ";" | "{" | "}")
            });
            previous = Some(token.clone());
            if token.text.starts_with("//") {
                newline(&mut output);
                pending_space = false;
            } else if force_newline {
                newline(&mut output);
                pending_space = false;
            } else {
                pending_space = true;
            }
            index += 1;
            continue;
        }

        match token.text.as_str() {
            "{" => {
                indent(&mut output, depth);
                if line_has_content(&output)
                    && !output.chars().last().is_some_and(char::is_whitespace)
                {
                    output.push(' ');
                }
                output.push('{');
                depth += 1;
                if tokens
                    .get(index + 1)
                    .is_some_and(|next| next.kind == Kind::Comment && next.line == token.line)
                {
                    output.push(' ');
                } else {
                    output.push('\n');
                }
                pending_space = false;
            }
            "}" => {
                newline(&mut output);
                depth = depth.saturating_sub(1);
                indent(&mut output, depth);
                output.push('}');
                match tokens.get(index + 1).map(|next| next.text.as_str()) {
                    Some("else") => output.push(' '),
                    Some(";") => {
                        output.push_str(";\n");
                        index += 1;
                        if depth == 0
                            && tokens
                                .get(index + 1)
                                .is_some_and(|next| next.text == "f")
                        {
                            output.push('\n');
                        }
                    }
                    Some(",") => output.push_str(", "),
                    Some(")") | Some("]") => {}
                    _ if tokens
                        .get(index + 1)
                        .is_some_and(|next| next.kind == Kind::Comment && next.line == token.line) =>
                    {
                        output.push(' ');
                    }
                    _ => {
                        output.push('\n');
                        if depth == 0
                            && tokens
                                .get(index + 1)
                                .is_some_and(|next| next.text == "f")
                        {
                            output.push('\n');
                        }
                    }
                }
                pending_space = false;
            }
            ";" => {
                trim_line_end(&mut output);
                if tokens
                    .get(index + 1)
                    .is_some_and(|next| next.kind == Kind::Comment && next.line == token.line)
                {
                    output.push_str("; ");
                } else {
                    output.push_str(";\n");
                }
                pending_space = false;
            }
            "," => {
                trim_line_end(&mut output);
                output.push_str(", ");
                pending_space = false;
            }
            "(" => {
                indent(&mut output, depth);
                if pending_space {
                    output.push(' ');
                }
                output.push('(');
                pending_space = false;
            }
            ")" => {
                trim_line_end(&mut output);
                output.push(')');
                pending_space = false;
            }
            ":" => {
                trim_line_end(&mut output);
                output.push_str(": ");
                pending_space = false;
            }
            "::" => {
                trim_line_end(&mut output);
                output.push_str("::");
                pending_space = false;
            }
            "?" => {
                trim_line_end(&mut output);
                output.push('?');
                pending_space = false;
            }
            "=" | "=>" | "+" | "*" | "/" | "==" | "!=" | "<" | ">" | "<=" | ">="
            | "&&" | "||" | ".." | "..=" => {
                trim_line_end(&mut output);
                if line_has_content(&output) {
                    output.push(' ');
                } else {
                    indent(&mut output, depth);
                }
                output.push_str(&token.text);
                output.push(' ');
                pending_space = false;
            }
            "-" => {
                trim_line_end(&mut output);
                let unary = previous.as_ref().map_or(true, |prev| {
                    matches!(
                        prev.text.as_str(),
                        "=" | "(" | "," | ":" | "+" | "-" | "*" | "/" | "=>" | "return"
                    )
                });
                if !unary && line_has_content(&output) {
                    output.push(' ');
                }
                indent(&mut output, depth);
                output.push('-');
                if !unary {
                    output.push(' ');
                }
                pending_space = false;
            }
            _ => {
                indent(&mut output, depth);
                if pending_space
                    || previous.as_ref().is_some_and(|prev| {
                        prev.kind == Kind::Word && token.kind == Kind::Word
                    })
                {
                    if line_has_content(&output)
                        && !output.chars().last().is_some_and(char::is_whitespace)
                    {
                        output.push(' ');
                    }
                }
                output.push_str(&token.text);
                pending_space = false;
            }
        }
        previous = Some(token.clone());
        index += 1;
    }

    trim_line_end(&mut output);
    while output.ends_with('\n') {
        output.pop();
    }
    output.push('\n');
    Ok(output)
}

pub fn diff(original: &str, formatted: &str) -> String {
    let old_lines = original.lines().collect::<Vec<_>>();
    let new_lines = formatted.lines().collect::<Vec<_>>();
    let mut output = String::from("--- input\n+++ formatted\n");
    let mut prefix = 0;
    while prefix < old_lines.len().min(new_lines.len())
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_lines.len().saturating_sub(prefix).min(new_lines.len().saturating_sub(prefix))
        && old_lines[old_lines.len() - suffix - 1] == new_lines[new_lines.len() - suffix - 1]
    {
        suffix += 1;
    }
    let old_count = old_lines.len() - prefix - suffix;
    let new_count = new_lines.len() - prefix - suffix;
    output.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        prefix + 1,
        old_count,
        prefix + 1,
        new_count
    ));
    for line in &old_lines[prefix..prefix + old_count] {
        output.push_str(&format!("-{}\n", line));
    }
    for line in &new_lines[prefix..prefix + new_count] {
        output.push_str(&format!("+{}\n", line));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_is_idempotent_and_preserves_comments_and_escapes() {
        let input = "f main(){// keep\nv text:s=\"a\\n\\\"b\"; // inline keep\n/* doc */r 0;}";
        let once = format(input).expect("input should format");
        let twice = format(&once).expect("formatted input should format");
        assert_eq!(once, twice);
        assert!(once.contains("// keep"));
        assert!(once.contains("; // inline keep"));
        assert!(once.contains("/* doc */"));
        assert!(once.contains("\"a\\n\\\"b\""));
        assert!(once.ends_with('\n'));
    }

    #[test]
    fn emits_contract_spacing_and_indentation() {
        let output = format("f add(a:i,b:i):i{v x:i=a+b;r x;}").unwrap();
        assert_eq!(output, "f add(a: i, b: i): i {\n  v x: i = a + b;\n  r x;\n}\n");
    }
}