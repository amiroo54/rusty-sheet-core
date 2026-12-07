# Configurable sheet guide

## Loading definitions and creating sheets

`Config::from_json(&[...])` accepts JSON strings, each containing an array of
definitions. Definitions and templates may be spread across input strings;
templates are collected before instances are expanded. Top-level components
need unique IDs. Duplicate template IDs and duplicate top-level component IDs
are rejected. The loader also rejects malformed JSON, non-array inputs, missing
template parameters, unknown templates, and recursive template expansion.

```rust
use rusty_sheet_core::Config;

fn main() -> Result<(), Box<dyn std::error::Error>> {
let rules = std::fs::read_to_string("rules.json")?;
let content = std::fs::read_to_string("content.json")?;
let config = Config::from_json(&[&rules, &content])?;
let mut sheet = config.sheet();
sheet.set_tag("pc", 1);
Ok(())
}
```

`config.definition(id)` returns a reference to an expanded top-level definition,
or `None`. Templates and rules are not returned by this method. Additional JSON
fields are retained in definitions, but are not necessarily interpreted by the
engine. Nested definitions are not independently returned by `definition`.

Loading performs some structural checks, not complete validation. Other errors,
including unknown grants, missing paths, wrong value types, and cyclic expression
dependencies, can surface later from `get` or `choose` as `SheetError`.

## Rules and tags

A `rule` activates the top-level component IDs listed in `grants` when its
condition evaluates to true. Conditions accept booleans and integers: zero is
false and any other integer is true. Conditions are evaluated before components
are collected, so they cannot currently reference component paths. They can
use constants, tag counts, and supported expressions over those values.

```json
[
  {"id":"character", "type":"rule",
   "condition":{"type":"count", "target":"tags.pc"},
   "grants":["level"]},
  {"id":"level", "type":"integer", "address":"level",
   "base":{"type":"count", "target":"tags.class.*"}}
]
```

Use `sheet.set_tag("pc", 1)` to activate this rule. Tag counts are signed
integers, set explicitly by the application. `tags.pc` reads the count for
`pc`; `tags.class.*` sums keys starting with `class.`, such as `class.wizard`.
Missing tags count as zero. Choosing a component does not automatically add
tags. The application is responsible for maintaining tag counts.

## Components and addresses

Common fields are `id`, `type`, `address`, and an optional `description`.
Top-level components must have IDs; nested components can omit them unless they
are referenced as a choice or choice option. Container `subcomponents` use
addresses relative to their parent. For example, a container at `abilities`
with a child container at `str` and a child value at `score` produces
`abilities.str.score`. Expression paths and modifier targets use the full
address. Avoid duplicate active addresses: `get` uses the first matching
component rather than merging definitions.

| Type | Behavior |
| --- | --- |
| `integer` | `base` or an override must evaluate to an integer or an integer string; the result is an integer. |
| `boolean` | Accepts a boolean or the strings `"true"` and `"false"`. |
| `string` | Requires a string value. |
| `container` | Groups `subcomponents` under its address. It does not automatically produce an aggregate value. |
| `resource_pool` | Requires a `max` expression. `get` returns `{"max": ..., "current": ...}`. |
| `choice` | Declares available selections, described below. |
| `modifier` | Changes a target when active, described below. |

`sheet.set(path, value)` stores an override; it does not check that the path is
active or that the value has the right type. Errors appear when the value is
queried. Overrides remain in state when a component becomes inactive. For a
resource pool, `set` changes `current`; without an override, current defaults to
the evaluated maximum. The engine does not clamp current to maximum or enforce
numeric resource values. It does not update current automatically when maximum
changes after a current override is set.

## Expressions

An expression can be a literal or an object with a `type`. A `base`, a resource
`max`, or a modifier `value` can contain an expression.

| Type | Example | Result |
| --- | --- | --- |
| `path` | `{"type":"path","value":"abilities.str.score"}` | Resolve the active component at that address. |
| `count` | `{"type":"count","target":"tags.class.*"}` | Sum matching tag counts. |
| `if` | `{"type":"if","condition":true,"then":1,"else":0}` | Evaluate only the selected branch. |
| `add`, `sub`, `mul`, `div` | `{"type":"add","operands":[1,2,3]}` | Apply an integer operation left to right. |

Arithmetic takes at least two operands, which can themselves be expressions.
Division truncates toward zero unless `"rounding":"floor"` is specified.
Division by zero, integer overflow, invalid operands, unknown paths, and cyclic
dependencies return errors. A cyclic dependency is checked per query.

## Templates

Templates avoid repeating component definitions. An `instance` names a template
and supplies a `params` object with each declared parameter. A full-string
placeholder preserves the JSON type of its parameter. Interpolation inside a
longer string requires a string parameter.

```json
[
  {"id":"stat_template", "type":"template", "parameters":["name","initial"],
   "body":{"id":"stat_$name", "type":"integer", "address":"$name", "base":"$initial"}},
  {"type":"instance", "template":"stat_template",
   "params":{"name":"strength", "initial":10}},
  {"id":"root", "type":"rule", "condition":true, "grants":["stat_strength"]}
]
```

Instances can also appear in `subcomponents`. Expansion substitutes values in
strings, arrays, and object values; it does not substitute JSON object keys.
When interpolating a parameter followed by an underscore suffix, the longest
matching parameter name is used. Unknown placeholders produce an error.

## Choices and modifiers

A choice is active when it is granted or contained in an active component. It
can list literal string `options`, or components can point to its ID with
`choice_target`. Select option IDs with `choose`:

```rust
use rusty_sheet_core::Config;
use serde_json::json;

fn main() -> Result<(), rusty_sheet_core::SheetError> {
let config = Config::from_json(&[r#"[
  {"id":"root", "type":"rule", "condition":true, "grants":["origin","speed"]},
  {"id":"origin", "type":"choice", "address":"origin", "max_selection":1},
  {"id":"speed", "type":"integer", "address":"speed", "base":30},
  {"id":"swift", "type":"modifier", "choice_target":"origin",
   "target":"speed", "op":"add", "value":5}
]"#])?;
let mut sheet = config.sheet();
sheet.choose("origin", vec!["swift".into()])?;
assert_eq!(sheet.get("speed")?, json!(35));
Ok(())
}
```

`max_selection` defaults to 1; an empty selection is allowed. Invalid options,
duplicates, excess selections, and inactive choices return errors without
replacing the existing selection. A selected component is active only while its
choice is active. Selections for an inactive choice remain in state and can take
effect again if the choice becomes active. Literal string options record a
selection but have no effect unless the application interprets it.

Modifiers target a full address and support `set` or integer `add`. They are
evaluated when the target is queried, after its base value or override. Multiple
modifiers are applied in collection order; configurations should avoid depending
on the order of conflicting modifiers. Selection does not create game-specific
effects unless the configuration explicitly describes them with modifiers.

## Saving state

`SheetState` contains `values`, `tags`, and `choices`, all keyed by strings. It
implements Serde serialization. Save the state separately from the configuration,
then restore it against the same compatible configuration:

```rust
use rusty_sheet_core::{Config, SheetState};

fn main() -> Result<(), Box<dyn std::error::Error>> {
let config = Config::from_json(&["[]"])?;
let mut sheet = config.sheet();
sheet.set_tag("pc", 1);
let saved = serde_json::to_string(&sheet.state)?;
let state: SheetState = serde_json::from_str(&saved)?;
let restored = config.restore(state);
assert_eq!(restored.state.tags["pc"], 1);
Ok(())
}
```

`restore` and the public state fields do not validate contents or migrate state
between configurations. Validate untrusted data in the application; invalid
choices or values inserted directly bypass the checks in `choose`.

## Fixture limitations

The examples in `tests/rules.json`, `tests/content.json`, and `tests/spell.json`
show the draft format. Metadata such as `class_level`, `character_level`,
`class_levels`, `max_by_class_level`, `spell_grant`, and `spell_list` is not
interpreted as game logic. Descriptive text is not executable. Class advancement,
rest recovery, spellcasting, resource use, and dice rolling need application
logic or future engine features. The fixtures should not be treated as a complete
or authoritative implementation of any game's rules.
