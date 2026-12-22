# Rorn Compact Formatting Contract (`tooling/fmt_lsp/`)

This specification defines the canonical source layout for `.ror` files so code remains readable in editors while preserving Rorn's ultra-compact byte footprint.

## Core Layout Rules

1. **Line endings & encoding:** UTF-8 without BOM, LF (`\n`) line endings only, and exactly one trailing newline at EOF.
2. **Indentation:** 2 ASCII spaces per block nesting level (`{` ... `}`). Never mix tabs and spaces.
3. **Braces:** Opening `{` stays on the header line preceded by a single space; closing `}` sits on its own line aligned with the enclosing statement.
4. **Semicolons:** Every `v` declaration, `r` statement, and expression statement ends with `;` with no leading space (`r 0;`, not `r 0 ;`).
5. **Spacing around punctuation & operators:**
   - One space on both sides of `=` and binary operators (`+`, `-`, `*`, `/`).
   - No space before `:`; one space after `:` in type annotations (`x: i`, `f main(): i`).
   - No space before `,`; one space after `,` in parameter and argument lists (`add(a: i, b: i)`).
   - No space between a function name and `(`.
   - Unary minus attaches tightly to its operand (`-1`, `-(a + b)`).
6. **Minimal byte footprint:** Avoid redundant parentheses, trailing whitespace, consecutive blank lines (max 1 blank line between top-level functions), and verbose banners in production `.ror` files. Comments use `// ` and are stripped from `.rir` compilation automatically.

## Canonical Example

```text
f add(a: i, b: i): i {
  v sum: i = a + b;
  r sum;
}

f main(): i {
  v msg: s = "ok";
  print(msg);
  r add(1, 2);
}
```

## Formatter & LSP Edge Cases

- **Reserved single-letter keywords:** `f`, `v`, and `r` are always lexed as keywords; formatters and rename providers MUST reject renaming any symbol to `f`, `v`, or `r`.
- **String literal escapes:** Preserve `\"`, `\\`, `\n`, `\r`, and `\t` verbatim. Do not wrap lines inside string literals (raw newlines are lex errors in Phase 0/1).
- **Comments:** Preserve leading and inline `//` comments verbatim; emit a diagnostic rather than silently dropping comments attached to declarations.
- **Line/column coordinates:** `lexer.rs` and `parser.rs` report **1-based** `line` and `col` counted by Unicode scalar value (`char`). LSP adapters expecting 0-based UTF-16 code units MUST explicitly convert `(line - 1, utf16_col)`.
- **Error recovery:** On parse errors, an LSP server should stop at the first fatal syntax error cleanly or isolate recovery per top-level `f` block without cascading false diagnostics.
