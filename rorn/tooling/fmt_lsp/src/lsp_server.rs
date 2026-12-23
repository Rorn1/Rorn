use crate::diagnostics::{json_escape, Diagnostic};
use rorn_compiler::{borrowck, concurrency, lexer, typecheck};
use rorn_compiler::parser::Parser;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, Read, Write};

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(object) => object.get(key),
            _ => None,
        }
    }

    fn string(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    fn stringify(&self) -> String {
        match self {
            Self::Null => "null".to_string(),
            Self::Bool(value) => value.to_string(),
            Self::Number(value) => value.clone(),
            Self::String(value) => format!("\"{}\"", json_escape(value)),
            Self::Array(items) => format!(
                "[{}]",
                items.iter().map(Self::stringify).collect::<Vec<_>>().join(",")
            ),
            Self::Object(object) => format!(
                "{{{}}}",
                object
                    .iter()
                    .map(|(key, value)| {
                        format!("\"{}\":{}", json_escape(key), value.stringify())
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}

struct JsonParser<'a> {
    input: &'a [u8],
    offset: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn parse(input: &'a [u8]) -> Result<Json, String> {
        let mut parser = Self {
            input,
            offset: 0,
            depth: 0,
        };
        let value = parser.value()?;
        parser.whitespace();
        if parser.offset != input.len() {
            return Err("trailing bytes after JSON value".to_string());
        }
        Ok(value)
    }

    fn whitespace(&mut self) {
        while self
            .input
            .get(self.offset)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.offset += 1;
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.whitespace();
        self.depth += 1;
        if self.depth > 128 {
            return Err("JSON nesting exceeds 128 levels".to_string());
        }
        let value = match self.input.get(self.offset).copied() {
            Some(b'n') => {
                self.literal(b"null")?;
                Json::Null
            }
            Some(b't') => {
                self.literal(b"true")?;
                Json::Bool(true)
            }
            Some(b'f') => {
                self.literal(b"false")?;
                Json::Bool(false)
            }
            Some(b'"') => Json::String(self.string()?),
            Some(b'[') => self.array()?,
            Some(b'{') => self.object()?,
            Some(b'-' | b'0'..=b'9') => self.number()?,
            _ => return Err(format!("invalid JSON value at byte {}", self.offset)),
        };
        self.depth -= 1;
        Ok(value)
    }

    fn literal(&mut self, literal: &[u8]) -> Result<(), String> {
        if self.input.get(self.offset..self.offset + literal.len()) == Some(literal) {
            self.offset += literal.len();
            Ok(())
        } else {
            Err(format!("invalid JSON literal at byte {}", self.offset))
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.offset += 1;
        let mut output = String::new();
        while let Some(byte) = self.input.get(self.offset).copied() {
            match byte {
                b'"' => {
                    self.offset += 1;
                    return Ok(output);
                }
                b'\\' => {
                    self.offset += 1;
                    let escaped = *self
                        .input
                        .get(self.offset)
                        .ok_or_else(|| "incomplete JSON escape".to_string())?;
                    self.offset += 1;
                    match escaped {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            let first = self.hex_quad()?;
                            let scalar = if (0xd800..=0xdbff).contains(&first) {
                                if self.input.get(self.offset..self.offset + 2) != Some(b"\\u") {
                                    return Err("high surrogate lacks low surrogate".to_string());
                                }
                                self.offset += 2;
                                let second = self.hex_quad()?;
                                if !(0xdc00..=0xdfff).contains(&second) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                0x10000 + (((first as u32 - 0xd800) << 10) | (second as u32 - 0xdc00))
                            } else if (0xdc00..=0xdfff).contains(&first) {
                                return Err("unpaired low surrogate".to_string());
                            } else {
                                first as u32
                            };
                            output.push(
                                char::from_u32(scalar)
                                    .ok_or_else(|| "invalid Unicode scalar".to_string())?,
                            );
                        }
                        _ => return Err("invalid JSON escape".to_string()),
                    }
                }
                0..=0x1f => return Err("control character in JSON string".to_string()),
                _ => {
                    let rest = std::str::from_utf8(&self.input[self.offset..])
                        .map_err(|error| error.to_string())?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| "unexpected end of JSON string".to_string())?;
                    output.push(ch);
                    self.offset += ch.len_utf8();
                }
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn hex_quad(&mut self) -> Result<u16, String> {
        let bytes = self
            .input
            .get(self.offset..self.offset + 4)
            .ok_or_else(|| "incomplete Unicode escape".to_string())?;
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let value = u16::from_str_radix(text, 16)
            .map_err(|_| "invalid Unicode escape".to_string())?;
        self.offset += 4;
        Ok(value)
    }

    fn array(&mut self) -> Result<Json, String> {
        self.offset += 1;
        let mut items = Vec::new();
        self.whitespace();
        if self.input.get(self.offset) == Some(&b']') {
            self.offset += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.whitespace();
            match self.input.get(self.offset) {
                Some(b',') => self.offset += 1,
                Some(b']') => {
                    self.offset += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.offset)),
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.offset += 1;
        let mut object = BTreeMap::new();
        self.whitespace();
        if self.input.get(self.offset) == Some(&b'}') {
            self.offset += 1;
            return Ok(Json::Object(object));
        }
        loop {
            self.whitespace();
            if self.input.get(self.offset) != Some(&b'"') {
                return Err(format!("expected object key at byte {}", self.offset));
            }
            let key = self.string()?;
            self.whitespace();
            if self.input.get(self.offset) != Some(&b':') {
                return Err(format!("expected ':' at byte {}", self.offset));
            }
            self.offset += 1;
            let value = self.value()?;
            if object.insert(key, value).is_some() {
                return Err("duplicate JSON object key".to_string());
            }
            self.whitespace();
            match self.input.get(self.offset) {
                Some(b',') => self.offset += 1,
                Some(b'}') => {
                    self.offset += 1;
                    return Ok(Json::Object(object));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.offset)),
            }
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.offset;
        if self.input.get(self.offset) == Some(&b'-') {
            self.offset += 1;
        }
        match self.input.get(self.offset) {
            Some(b'0') => self.offset += 1,
            Some(b'1'..=b'9') => {
                self.offset += 1;
                while self.input.get(self.offset).is_some_and(u8::is_ascii_digit) {
                    self.offset += 1;
                }
            }
            _ => return Err("invalid JSON number".to_string()),
        }
        if self.input.get(self.offset) == Some(&b'.') {
            self.offset += 1;
            let before = self.offset;
            while self.input.get(self.offset).is_some_and(u8::is_ascii_digit) {
                self.offset += 1;
            }
            if self.offset == before {
                return Err("invalid JSON fraction".to_string());
            }
        }
        if self.input.get(self.offset).is_some_and(|byte| matches!(byte, b'e' | b'E')) {
            self.offset += 1;
            if self.input.get(self.offset).is_some_and(|byte| matches!(byte, b'+' | b'-')) {
                self.offset += 1;
            }
            let before = self.offset;
            while self.input.get(self.offset).is_some_and(u8::is_ascii_digit) {
                self.offset += 1;
            }
            if self.offset == before {
                return Err("invalid JSON exponent".to_string());
            }
        }
        let number = std::str::from_utf8(&self.input[start..self.offset])
            .map_err(|error| error.to_string())?;
        Ok(Json::Number(number.to_string()))
    }
}

fn object(entries: impl IntoIterator<Item = (String, Json)>) -> Json {
    Json::Object(entries.into_iter().collect())
}

fn string(value: impl Into<String>) -> Json {
    Json::String(value.into())
}

fn number(value: usize) -> Json {
    Json::Number(value.to_string())
}

fn member<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

fn method(message: &Json) -> Option<&str> {
    member(message, "method").and_then(Json::string)
}

fn request_id(message: &Json) -> Option<&Json> {
    member(message, "id")
}

fn position(message: &Json) -> Option<(usize, usize)> {
    let position = member(member(message, "params")?, "position")?;
    let Json::Number(line) = member(position, "line")? else {
        return None;
    };
    let Json::Number(character) = member(position, "character")? else {
        return None;
    };
    Some((line.parse().ok()?, character.parse().ok()?))
}

fn document_uri(message: &Json) -> Option<&str> {
    member(
        member(member(message, "params")?, "textDocument")?,
        "uri",
    )
    .and_then(Json::string)
}

fn text_at_position(source: &str, line_index: usize, character: usize) -> Option<String> {
    let line = source.lines().nth(line_index)?;
    let mut consumed = 0usize;
    let mut offset = 0usize;
    for (byte, ch) in line.char_indices() {
        let width = ch.len_utf16();
        if consumed + width > character {
            offset = byte;
            break;
        }
        consumed += width;
        offset = byte + ch.len_utf8();
    }
    let mut left = offset;
    while left > 0 {
        let previous = line[..left].char_indices().last()?.0;
        let ch = line[previous..left].chars().next()?;
        if !(ch.is_alphanumeric() || ch == '_') {
            break;
        }
        left = previous;
    }
    let mut right = offset;
    while right < line.len() {
        let ch = line[right..].chars().next()?;
        if !(ch.is_alphanumeric() || ch == '_') {
            break;
        }
        right += ch.len_utf8();
    }
    let word = &line[left..right];
    (!word.is_empty()).then(|| word.to_string())
}

fn utf16_column(source: &str, line: usize, one_based_col: usize) -> usize {
    source
        .lines()
        .nth(line.saturating_sub(1))
        .map(|line_text| {
            line_text
                .chars()
                .take(one_based_col.saturating_sub(1))
                .map(char::len_utf16)
                .sum()
        })
        .unwrap_or(0)
}

fn diagnostics_for(uri: &str, source: &str) -> Vec<Json> {
    let diagnostics = match lexer::tokenize(source) {
        Ok(tokens) => {
            let (program, errors) = Parser::new(tokens).parse_program_recovering();
            let mut diagnostics = errors
                .into_iter()
                .map(|error| {
                    Diagnostic::error(
                        uri,
                        error.line,
                        error.col,
                        "RORN-PARSE-001",
                        error.message,
                        "parser",
                    )
                })
                .collect::<Vec<_>>();
            if diagnostics.is_empty() {
                if let Err(errors) = typecheck::check_program(&program) {
                    diagnostics.extend(errors.into_iter().map(|error| {
                        Diagnostic::error(
                            uri,
                            error.line,
                            error.col,
                            "RORN-TYPE-001",
                            error.message,
                            "typecheck",
                        )
                    }));
                } else {
                    if let Err(errors) = borrowck::check_program(&program) {
                        diagnostics.extend(errors.into_iter().map(|error| {
                            Diagnostic::error(
                                uri,
                                error.line,
                                error.col,
                                "RORN-BORROW-001",
                                error.message,
                                "borrowck",
                            )
                        }));
                    }
                    if let Err(errors) = concurrency::check_program(&program) {
                        diagnostics.extend(errors.into_iter().map(|error| {
                            Diagnostic::error(
                                uri,
                                error.line,
                                error.col,
                                "RORN-CONCURRENCY-001",
                                error.message,
                                "concurrency",
                            )
                        }));
                    }
                }
            }
            diagnostics
        }
        Err(error) => vec![Diagnostic::error(
            uri,
            error.line,
            error.col,
            "RORN-LEX-001",
            error.message,
            "lexer",
        )],
    };
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            let start_line = diagnostic.span.line.saturating_sub(1);
            let start_col = utf16_column(source, diagnostic.span.line, diagnostic.span.col);
            let end_line = diagnostic.span.end_line.saturating_sub(1);
            let end_col = utf16_column(
                source,
                diagnostic.span.end_line,
                diagnostic.span.end_col,
            );
            object([
                (
                    "range".to_string(),
                    object([
                        (
                            "start".to_string(),
                            object([
                                ("line".to_string(), number(start_line)),
                                ("character".to_string(), number(start_col)),
                            ]),
                        ),
                        (
                            "end".to_string(),
                            object([
                                ("line".to_string(), number(end_line)),
                                ("character".to_string(), number(end_col)),
                            ]),
                        ),
                    ]),
                ),
                ("severity".to_string(), number(1)),
                ("code".to_string(), string(diagnostic.code)),
                ("source".to_string(), string(diagnostic.source)),
                ("message".to_string(), string(diagnostic.message)),
            ])
        })
        .collect()
}

fn word_at(source: &str, message: &Json) -> Option<(String, usize, usize)> {
    let (line, character) = position(message)?;
    let word = text_at_position(source, line, character)?;
    Some((word, line, character))
}

fn line_character_for_word(source: &str, word: &str) -> Option<(usize, usize)> {
    for (line_index, line) in source.lines().enumerate() {
        let mut search_from = 0;
        while let Some(found) = line[search_from..].find(word) {
            let byte = search_from + found;
            let before_ok = line[..byte]
                .chars()
                .next_back()
                .map_or(true, |ch| !(ch.is_alphanumeric() || ch == '_'));
            let end = byte + word.len();
            let after_ok = line[end..]
                .chars()
                .next()
                .map_or(true, |ch| !(ch.is_alphanumeric() || ch == '_'));
            if before_ok && after_ok {
                let prefix = &line[..byte];
                let character = prefix.chars().map(char::len_utf16).sum();
                let is_definition = ["f ", "v ", "struct ", "enum ", "trait "]
                    .iter()
                    .any(|marker| {
                        let before = prefix.trim_start();
                        before.ends_with(marker.trim_end())
                            || before.ends_with(&format!("{} ", marker.trim()))
                    });
                if is_definition {
                    return Some((line_index, character));
                }
            }
            search_from = end;
            if search_from >= line.len() {
                break;
            }
        }
    }
    None
}

fn completion_items(source: &str) -> Vec<Json> {
    let mut words = [
        "f", "v", "r", "if", "else", "match", "loop", "while", "for", "break",
        "continue", "true", "false",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<BTreeSet<_>>();
    for token in source.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
        if !token.is_empty() {
            words.insert(token.to_string());
        }
    }
    words
        .into_iter()
        .map(|label| {
            object([
                ("label".to_string(), string(label)),
                ("kind".to_string(), number(6)),
            ])
        })
        .collect()
}

fn response(id: &Json, result: Json) -> Json {
    object([
        ("jsonrpc".to_string(), string("2.0")),
        ("id".to_string(), id.clone()),
        ("result".to_string(), result),
    ])
}

fn error_response(id: &Json, code: i64, message: &str) -> Json {
    object([
        ("jsonrpc".to_string(), string("2.0")),
        ("id".to_string(), id.clone()),
        (
            "error".to_string(),
            object([
                ("code".to_string(), Json::Number(code.to_string())),
                ("message".to_string(), string(message)),
            ]),
        ),
    ])
}

fn notification(method_name: &str, params: Json) -> Json {
    object([
        ("jsonrpc".to_string(), string("2.0")),
        ("method".to_string(), string(method_name)),
        ("params".to_string(), params),
    ])
}

fn publish(uri: &str, diagnostics: Vec<Json>) -> Json {
    notification(
        "textDocument/publishDiagnostics",
        object([
            ("uri".to_string(), string(uri)),
            ("diagnostics".to_string(), Json::Array(diagnostics)),
        ]),
    )
}

fn process_message(
    message: Json,
    documents: &mut HashMap<String, String>,
) -> (Vec<Json>, bool) {
    let mut output = Vec::new();
    let Some(method_name) = method(&message) else {
        if let Some(id) = request_id(&message) {
            output.push(error_response(id, -32600, "invalid request: method is missing"));
        }
        return (output, false);
    };
    match method_name {
        "initialize" => {
            if let Some(id) = request_id(&message) {
                output.push(response(
                    id,
                    object([(
                        "capabilities".to_string(),
                        object([
                            ("textDocumentSync".to_string(), number(1)),
                            ("hoverProvider".to_string(), Json::Bool(true)),
                            ("definitionProvider".to_string(), Json::Bool(true)),
                            (
                                "completionProvider".to_string(),
                                object([(
                                    "triggerCharacters".to_string(),
                                    Json::Array(vec![string(".")]),
                                )]),
                            ),
                        ]),
                    ), (
                        "serverInfo".to_string(),
                        object([
                            ("name".to_string(), string("rorc-lsp")),
                            ("version".to_string(), string(env!("CARGO_PKG_VERSION"))),
                        ]),
                    )]),
                ));
            }
        }
        "initialized" => {}
        "textDocument/didOpen" => {
            if let (Some(uri), Some(text)) = (
                document_uri(&message),
                member(
                    member(member(&message, "params").unwrap_or(&Json::Null), "textDocument")
                        .unwrap_or(&Json::Null),
                    "text",
                )
                .and_then(Json::string),
            ) {
                documents.insert(uri.to_string(), text.to_string());
                output.push(publish(uri, diagnostics_for(uri, text)));
            }
        }
        "textDocument/didChange" => {
            if let Some(uri) = document_uri(&message) {
                let changes = member(
                    member(&message, "params").unwrap_or(&Json::Null),
                    "contentChanges",
                );
                let text = changes.and_then(|value| match value {
                    Json::Array(items) => items.last()?.get("text")?.string(),
                    _ => None,
                });
                if let Some(text) = text {
                    documents.insert(uri.to_string(), text.to_string());
                    output.push(publish(uri, diagnostics_for(uri, text)));
                }
            }
        }
        "textDocument/hover" => {
            if let Some(id) = request_id(&message) {
                let result = document_uri(&message)
                    .and_then(|uri| documents.get(uri))
                    .and_then(|source| word_at(source, &message).map(|(word, _, _)| word))
                    .map(|word| {
                        object([(
                            "contents".to_string(),
                            object([
                                ("kind".to_string(), string("markdown")),
                                (
                                    "value".to_string(),
                                    string(format!("`{}` — Rorn symbol", word)),
                                ),
                            ]),
                        )])
                    })
                    .unwrap_or(Json::Null);
                output.push(response(id, result));
            }
        }
        "textDocument/definition" => {
            if let Some(id) = request_id(&message) {
                let result = document_uri(&message)
                    .and_then(|uri| {
                        documents.get(uri).map(|source| (uri, source.as_str()))
                    })
                    .and_then(|(uri, source)| {
                        word_at(source, &message).and_then(|(word, _, _)| {
                            line_character_for_word(source, &word).map(|(line, character)| {
                                Json::Array(vec![object([
                                    ("uri".to_string(), string(uri)),
                                    (
                                        "range".to_string(),
                                        object([
                                            (
                                                "start".to_string(),
                                                object([
                                                    ("line".to_string(), number(line)),
                                                    ("character".to_string(), number(character)),
                                                ]),
                                            ),
                                            (
                                                "end".to_string(),
                                                object([
                                                    ("line".to_string(), number(line)),
                                                    (
                                                        "character".to_string(),
                                                        number(
                                                            character
                                                                + word.encode_utf16().count(),
                                                        ),
                                                    ),
                                                ]),
                                            ),
                                        ]),
                                    ),
                                ])])
                            })
                        })
                    })
                    .unwrap_or(Json::Null);
                output.push(response(id, result));
            }
        }
        "textDocument/completion" => {
            if let Some(id) = request_id(&message) {
                let items = document_uri(&message)
                    .and_then(|uri| documents.get(uri))
                    .map(|source| completion_items(source))
                    .unwrap_or_default();
                output.push(response(
                    id,
                    object([
                        ("isIncomplete".to_string(), Json::Bool(false)),
                        ("items".to_string(), Json::Array(items)),
                    ]),
                ));
            }
        }
        "shutdown" => {
            if let Some(id) = request_id(&message) {
                output.push(response(id, Json::Null));
            }
        }
        "exit" => return (output, true),
        _ => {
            if let Some(id) = request_id(&message) {
                output.push(error_response(id, -32601, "method not found"));
            }
        }
    }
    (output, false)
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<Vec<u8>>, String> {
    let mut content_length = None;
    let mut saw_header = false;
    loop {
        let mut line = String::new();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|error| format!("failed reading JSON-RPC header: {}", error))?;
        if bytes == 0 {
            return if saw_header {
                Err("unexpected EOF in JSON-RPC headers".to_string())
            } else {
                Ok(None)
            };
        }
        saw_header = true;
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.trim_end_matches(['\r', '\n']).split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                let length = value.trim().parse::<usize>().map_err(|error| {
                    format!("invalid JSON-RPC Content-Length: {}", error)
                })?;
                if length > 16 * 1024 * 1024 {
                    return Err("JSON-RPC message exceeds 16 MiB limit".to_string());
                }
                content_length = Some(length);
            }
        }
    }
    let length = content_length.ok_or_else(|| "missing JSON-RPC Content-Length".to_string())?;
    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| format!("incomplete JSON-RPC message body: {}", error))?;
    Ok(Some(body))
}

fn write_message<W: Write>(writer: &mut W, value: &Json) -> Result<(), String> {
    let body = value.stringify();
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)
        .map_err(|error| format!("failed writing JSON-RPC response: {}", error))?;
    writer
        .flush()
        .map_err(|error| format!("failed flushing JSON-RPC response: {}", error))
}

pub fn serve<R: Read, W: Write>(input: R, mut output: W) -> Result<(), String> {
    let mut reader = std::io::BufReader::new(input);
    let mut documents = HashMap::new();
    while let Some(body) = read_message(&mut reader)? {
        let message = JsonParser::parse(&body)?;
        let (responses, should_exit) = process_message(message, &mut documents);
        for response in responses {
            write_message(&mut output, &response)?;
        }
        if should_exit {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn stdio_server_frames_responses_and_publishes_recovered_diagnostics() {
        let messages = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///main.ror","text":"f main(): i {\n v x = ;\n v y = ;\n r 0;\n}"}}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}"#,
            r#"{"jsonrpc":"2.0","method":"exit"}"#,
        ];
        let input = messages
            .iter()
            .map(|message| format!("Content-Length: {}\r\n\r\n{}", message.len(), message))
            .collect::<String>();
        let mut output = Vec::new();
        serve(Cursor::new(input.into_bytes()), &mut output).expect("server should handle frames");
        let output = String::from_utf8(output).expect("responses should be UTF-8");
        assert!(output.contains("textDocument/publishDiagnostics"));
        assert!(output.contains("RORN-PARSE-001"));
        assert!(output.contains("\"hoverProvider\":true"));
    }
}