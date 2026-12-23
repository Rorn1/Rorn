#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedSpan {
    pub span: Span,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub severity: &'static str,
    pub code: String,
    pub message: String,
    pub source: &'static str,
    pub hint: Option<String>,
    pub related: Vec<RelatedSpan>,
}

impl Diagnostic {
    pub fn error(
        file: impl Into<String>,
        line: usize,
        col: usize,
        code: impl Into<String>,
        message: impl Into<String>,
        source: &'static str,
    ) -> Self {
        Self {
            span: Span {
                file: file.into(),
                line: line.max(1),
                col: col.max(1),
                end_line: line.max(1),
                end_col: col.max(1).saturating_add(1),
            },
            severity: "error",
            code: code.into(),
            message: message.into(),
            source,
            hint: None,
            related: Vec::new(),
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn with_related(mut self, span: Span, message: impl Into<String>) -> Self {
        self.related.push(RelatedSpan {
            span,
            message: message.into(),
        });
        self
    }

    pub fn to_json(&self) -> String {
        let mut fields = vec![
            format!("\"file\":\"{}\"", json_escape(&self.span.file)),
            format!("\"line\":{}", self.span.line),
            format!("\"col\":{}", self.span.col),
            format!("\"severity\":\"{}\"", self.severity),
            format!("\"code\":\"{}\"", json_escape(&self.code)),
            format!("\"message\":\"{}\"", json_escape(&self.message)),
            format!("\"source\":\"{}\"", self.source),
            format!("\"end_line\":{}", self.span.end_line),
            format!("\"end_col\":{}", self.span.end_col),
        ];
        if let Some(hint) = &self.hint {
            fields.push(format!("\"hint\":\"{}\"", json_escape(hint)));
        }
        if !self.related.is_empty() {
            let related = self
                .related
                .iter()
                .map(|item| {
                    format!(
                        "{{\"file\":\"{}\",\"line\":{},\"col\":{},\"end_line\":{},\"end_col\":{},\"message\":\"{}\"}}",
                        json_escape(&item.span.file),
                        item.span.line,
                        item.span.col,
                        item.span.end_line,
                        item.span.end_col,
                        json_escape(&item.message)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            fields.push(format!("\"related\":[{}]", related));
        }
        format!("{{{}}}", fields.join(","))
    }

    pub fn render_plain(&self) -> String {
        format!(
            "{}:{}:{}: {}[{}]: {}",
            self.span.file, self.span.line, self.span.col, self.severity, self.code, self.message
        )
    }

    pub fn render_ansi(&self) -> String {
        format!(
            "\u{1b}[1;31m{}:{}:{}: error[{}]\u{1b}[0m: {}",
            self.span.file, self.span.line, self.span.col, self.code, self.message
        )
    }
}

pub fn diagnostics_json(diagnostics: &[Diagnostic]) -> String {
    format!(
        "[{}]",
        diagnostics
            .iter()
            .map(Diagnostic::to_json)
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub fn json_escape(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            ch if ch < ' ' => result.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => result.push(ch),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_schema_shaped_json_and_related_spans() {
        let diagnostic = Diagnostic::error("main.ror", 2, 3, "RORN-PARSE-001", "unexpected token", "parser")
            .with_hint("add an expression")
            .with_related(
                Span {
                    file: "lib.ror".to_string(),
                    line: 1,
                    col: 1,
                    end_line: 1,
                    end_col: 2,
                },
                "related location",
            );
        let json = diagnostics_json(&[diagnostic]);
        assert!(json.contains("\"code\":\"RORN-PARSE-001\""));
        assert!(json.contains("\"related\":["));
        assert!(json.contains("\"hint\":\"add an expression\""));
    }
}