# Control Flow, Closures, and Patterns

Phase 34 extends the existing `f`/`v`/`r` syntax without changing the eight-byte
`RORI` header or the version-1 symbol-table layout.

## Syntax and checking

- `match value { pattern [if guard] => expression, ... }` is an expression.
  Enum matches must cover every variant unless an unguarded wildcard or binding
  arm covers the remainder. Guarded arms do not contribute to exhaustiveness.
  Duplicate or already-covered arms are rejected with source locations.
- Patterns include `_`, bindings, integer/string/boolean literals, integer
  ranges (`a..b`, `a..=b`), tuples, struct fields, enum variants, and `|` OR
  alternatives. OR alternatives must bind the same names.
- `if let pattern = value { ... }` introduces pattern bindings only in its
  successful branch.
- Closures use `|parameter, ...| expression`; `move |...| expression` requests
  move capture. An optional `Fn<T..., Return>` parameter annotation supplies
  an expected closure signature; otherwise parameters are inferred by
  unification. Captures are the sorted, minimal set of visible variables
  referenced by the body. Default captures borrow immutable locals; `move`
  captures store values in the environment.
- `while condition`, `loop`, and `for name in start..end` / `start..=end`
  support `break` and `continue`. Labels use `'name: loop`, `'name: while`, or
  `'name: { ... }`; labelled exits must refer to an active target. A `loop`
  accepts a break value, and all values breaking that same loop must unify.
  `for` iteration is currently defined for integer ranges.
- `?` accepts `Option<T>` or `Result<T,E>` only in a function returning the
  matching enum type; Result error types must unify.

## RIR control-flow opcodes

Control-flow instructions extend the version-1 instruction stream. Existing
opcodes and the `RORI` header remain unchanged. Jump operands are absolute
byte offsets from the beginning of the instruction stream and occupy ten-byte
unsigned LEB128 fields, allowing deterministic in-place patching for forward
and backward branches.

`MAKE_CLOSURE` refers to a lifted function symbol and records argument count,
capture count, and source slots. Lifted code is emitted in a deterministic
`CLOSURE_BODY` section after the source instruction stream. `MATCH_TAG`,
`MATCH_TUPLE`, and `MATCH_FIELD` represent enum and destructuring tests.

The C backend emits C11 tagged-enum dispatch, tuple values, range loops, and
lifted closure functions with stack-lifetime environment objects. Returning a
closure (including one nested in a tuple/enum) is rejected so borrowed
environments cannot escape their declaring function. Heap-allocated escaping
closures are not part of this phase.
