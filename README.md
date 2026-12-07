# rusty-sheet-core

A Rust library for representing character sheets with JSON configuration. The
configurable sheet API evaluates component values, expressions, choices, and
modifiers without hard-coding a particular game system.

The repository also contains an older `Data`/`Character` API. It uses a separate
serialization format and does not load the configurable sheet JSON files.

## Getting started

Add `rusty-sheet-core` and `serde_json` as dependencies. For a local checkout:

```toml
[dependencies]
rusty-sheet-core = { path = "../rusty-sheet-core" }
serde_json = "1"
```

Load one or more JSON arrays, create a sheet, and query a value. Component
addresses are strings; values returned by `get` are `serde_json::Value`s.

```rust
use rusty_sheet_core::Config;
use serde_json::json;

fn main() -> Result<(), rusty_sheet_core::SheetError> {
let config = Config::from_json(&[r#"[
  {"id":"root", "type":"rule", "condition":true, "grants":["strength","bonus"]},
  {"id":"strength", "type":"integer", "address":"strength", "base":10},
  {"id":"bonus", "type":"integer", "address":"bonus", "base":
    {"type":"sub", "operands":[{"type":"path", "value":"strength"}, 10]}}
]"#])?;
let mut sheet = config.sheet();
sheet.set("strength", 14);
assert_eq!(sheet.get("bonus")?, json!(4));
Ok(())
}
```

Values are evaluated on demand, so changes to inputs affect later queries.
`Config` owns the definitions and must outlive the sheets created from it.

See the [configuration guide](docs/configuration.md) for expressions, templates,
rules, choices, modifiers, persistence, and examples. The JSON files under
`tests/` are draft D&D 2024 examples, not a complete or validated ruleset.

## Current scope

The generic engine supports integer, boolean, and string values; containers;
resource pools; rules; tag counts; templates; choices; and `set`/`add` modifiers.
Game-specific metadata such as class-level gates, spell grants, spell lists,
rest recovery, and dice rolls is not automatically executed. In particular,
`max_by_class_level` is not a substitute for a resource pool's `max` expression.
Applications must validate restored or directly modified state themselves.

The older API includes incomplete functionality such as `Character::get_max_hp`.
It should not be confused with the generic sheet's resource pool calculation.

## Development

Run `cargo test` to build and test the project. Use `cargo test --offline` when
all dependencies are already cached. Generate API documentation with
`cargo doc --no-deps`.
