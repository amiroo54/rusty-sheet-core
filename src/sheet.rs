//! Configurable character sheets loaded from JSON component definitions.
//!
//! Definitions are shared through [`Config`]; mutable values, tags, and choices
//! live in a serializable [`SheetState`]. Expressions are evaluated on demand.
//! Game-specific metadata in a definition is not automatically executed.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
/// An error encountered while loading or evaluating a sheet configuration.
pub struct SheetError(pub String);

impl fmt::Display for SheetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SheetError {}

type Result<T> = std::result::Result<T, SheetError>;

fn error(message: impl Into<String>) -> SheetError {
    SheetError(message.into())
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| error(format!("missing string field {key}")))
}

#[derive(Debug, Clone)]
/// Loaded component definitions and rules shared by one or more sheets.
pub struct Config {
    definitions: BTreeMap<String, Value>,
    rules: Vec<Value>,
}

impl Config {
    /// Loads JSON arrays of definitions, collecting templates before expanding instances.
    ///
    /// Some errors, such as invalid paths or expressions, are reported only
    /// when a sheet is queried. All source strings may be dropped after loading.
    pub fn from_json(sources: &[&str]) -> Result<Self> {
        let mut entries = Vec::new();
        for source in sources {
            let value: Value = serde_json::from_str(source)
                .map_err(|err| error(format!("invalid JSON: {err}")))?;
            entries.extend(
                value
                    .as_array()
                    .ok_or_else(|| error("configuration must be an array"))?
                    .iter()
                    .cloned(),
            );
        }
        let mut templates = BTreeMap::new();
        for entry in &entries {
            if field(entry, "type")? == "template" {
                let id = field(entry, "id")?.to_owned();
                if templates.insert(id.clone(), entry.clone()).is_some() {
                    return Err(error(format!("duplicate template {id}")));
                }
            }
        }
        let mut config = Config {
            definitions: BTreeMap::new(),
            rules: Vec::new(),
        };
        for entry in entries {
            if field(&entry, "type")? == "template" {
                continue;
            }
            let entry = expand(entry, &templates, &mut Vec::new())?;
            if field(&entry, "type")? == "rule" {
                config.rules.push(entry);
            } else {
                let id = field(&entry, "id")?.to_owned();
                if config.definitions.insert(id.clone(), entry).is_some() {
                    return Err(error(format!("duplicate component {id}")));
                }
            }
        }
        Ok(config)
    }

    /// Returns an expanded top-level component definition by ID, if present.
    pub fn definition(&self, id: &str) -> Option<&Value> {
        self.definitions.get(id)
    }

    /// Creates a sheet with empty values, tags, and choices.
    pub fn sheet(&self) -> Sheet<'_> {
        Sheet {
            config: self,
            state: SheetState::default(),
        }
    }

    /// Creates a sheet from saved state without validating it against this configuration.
    pub fn restore(&self, state: SheetState) -> Sheet<'_> {
        Sheet {
            config: self,
            state,
        }
    }
}

fn substitute(value: Value, params: &Map<String, Value>) -> Result<Value> {
    Ok(match value {
        Value::String(text) => {
            if let Some(name) = text.strip_prefix('$') {
                if let Some(value) = params.get(name) {
                    return Ok(value.clone());
                }
            }
            let mut output = String::new();
            let mut chars = text.chars().peekable();
            while let Some(ch) = chars.next() {
                if ch != '$' {
                    output.push(ch);
                    continue;
                }
                let mut name = String::new();
                while let Some(next) = chars.peek() {
                    if next.is_ascii_alphanumeric() || *next == '_' {
                        name.push(*next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                // Template names can be followed directly by an underscore suffix.
                let key = params
                    .keys()
                    .filter(|key| name == **key || name.starts_with(&format!("{key}_")))
                    .max_by_key(|key| key.len())
                    .ok_or_else(|| error(format!("unknown template parameter ${name}")))?;
                let replacement = params[key].as_str().ok_or_else(|| {
                    error(format!(
                        "parameter {key} must be a string in interpolated text"
                    ))
                })?;
                output.push_str(replacement);
                output.push_str(&name[key.len()..]);
            }
            Value::String(output)
        }
        Value::Array(values) => Value::Array(
            values
                .into_iter()
                .map(|v| substitute(v, params))
                .collect::<Result<_>>()?,
        ),
        Value::Object(values) => Value::Object(
            values
                .into_iter()
                .map(|(k, v)| Ok((k, substitute(v, params)?)))
                .collect::<Result<_>>()?,
        ),
        other => other,
    })
}

fn expand(
    mut node: Value,
    templates: &BTreeMap<String, Value>,
    stack: &mut Vec<String>,
) -> Result<Value> {
    if field(&node, "type")? == "instance" {
        let name = field(&node, "template")?.to_owned();
        if stack.contains(&name) {
            return Err(error(format!("recursive template {name}")));
        }
        let template = templates
            .get(&name)
            .ok_or_else(|| error(format!("unknown template {name}")))?;
        let params = node
            .get("params")
            .and_then(Value::as_object)
            .ok_or_else(|| error(format!("missing parameters for {name}")))?;
        for parameter in template
            .get("parameters")
            .and_then(Value::as_array)
            .ok_or_else(|| error(format!("missing parameter list for {name}")))?
        {
            let key = parameter
                .as_str()
                .ok_or_else(|| error("template parameter must be a string"))?;
            if !params.contains_key(key) {
                return Err(error(format!("missing parameter {key} for {name}")));
            }
        }
        stack.push(name);
        let result = expand(
            substitute(
                template
                    .get("body")
                    .cloned()
                    .ok_or_else(|| error("template missing body"))?,
                params,
            )?,
            templates,
            stack,
        );
        stack.pop();
        return result;
    }
    if let Some(children) = node.get_mut("subcomponents") {
        let items = children
            .as_array_mut()
            .ok_or_else(|| error("subcomponents must be an array"))?;
        for item in items {
            *item = expand(item.clone(), templates, stack)?;
        }
    }
    Ok(node)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
/// Serializable user-provided values, tag counts, and selected option IDs.
///
/// Direct modification bypasses choice and value validation. Applications
/// should validate untrusted state before restoring it.
pub struct SheetState {
    /// Value overrides keyed by full component address.
    pub values: BTreeMap<String, Value>,
    /// Signed tag counts keyed without the `tags.` expression prefix.
    pub tags: BTreeMap<String, i64>,
    /// Selected option IDs keyed by choice ID.
    pub choices: BTreeMap<String, Vec<String>>,
}

/// A sheet that borrows its configuration and owns its mutable state.
pub struct Sheet<'a> {
    config: &'a Config,
    /// Mutable state; direct changes are not validated automatically.
    pub state: SheetState,
}

impl Sheet<'_> {
    /// Stores a value override without validating its address or type.
    ///
    /// For a resource pool, the override is its current value; its maximum
    /// continues to be evaluated from the configuration.
    pub fn set(&mut self, path: impl Into<String>, value: impl Into<Value>) {
        self.state.values.insert(path.into(), value.into());
    }
    /// Sets a tag count. Use `pc` for the expression target `tags.pc`.
    pub fn set_tag(&mut self, tag: impl Into<String>, count: i64) {
        self.state.tags.insert(tag.into(), count);
    }

    /// Replaces an active choice's selections after validating IDs and limits.
    ///
    /// Returns an error for an inactive choice, invalid or duplicate options,
    /// or too many selections. An error leaves the old selection unchanged.
    pub fn choose(&mut self, choice: &str, options: Vec<String>) -> Result<()> {
        let (components, _) = self.active()?;
        let choice_node = components
            .iter()
            .find(|(node, _)| {
                node.get("id").and_then(Value::as_str) == Some(choice) && node["type"] == "choice"
            })
            .ok_or_else(|| error(format!("unknown or inactive choice {choice}")))?
            .0;
        let limit = integer(choice_node.get("max_selection").unwrap_or(&json!(1)))?;
        if limit < 0 || options.len() > limit as usize {
            return Err(error(format!("too many selections for {choice}")));
        }
        let mut unique = BTreeSet::new();
        for option in &options {
            if !unique.insert(option) {
                return Err(error(format!("duplicate selection {option}")));
            }
            let inline = choice_node
                .get("options")
                .and_then(Value::as_array)
                .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(option)));
            let matching = self.option_exists(choice, option);
            if !inline && !matching {
                return Err(error(format!("invalid selection {option} for {choice}")));
            }
        }
        self.state.choices.insert(choice.to_owned(), options);
        Ok(())
    }

    fn option_exists(&self, choice: &str, option: &str) -> bool {
        fn find(node: &Value, choice: &str, option: &str) -> bool {
            (node.get("id").and_then(Value::as_str) == Some(option)
                && node.get("choice_target").and_then(Value::as_str) == Some(choice))
                || node
                    .get("subcomponents")
                    .and_then(Value::as_array)
                    .is_some_and(|items| items.iter().any(|item| find(item, choice, option)))
        }
        self.config
            .definitions
            .values()
            .any(|node| find(node, choice, option))
    }

    /// Evaluates an active component by full address, including active modifiers.
    ///
    /// Returns an error for missing or inactive paths, invalid expressions or
    /// values, arithmetic errors, and cyclic dependencies.
    pub fn get(&self, path: &str) -> Result<Value> {
        let (components, modifiers) = self.active()?;
        self.resolve(path, &components, &modifiers, &mut Vec::new())
    }

    fn active(&self) -> Result<(Vec<(&Value, String)>, Vec<&Value>)> {
        let mut roots = Vec::new();
        for rule in &self.config.rules {
            let condition = rule
                .get("condition")
                .ok_or_else(|| error("rule missing condition"))?;
            if truthy(&self.eval(condition, &[], &[], &mut Vec::new())?)? {
                for id in rule
                    .get("grants")
                    .and_then(Value::as_array)
                    .ok_or_else(|| error("rule grants must be an array"))?
                {
                    let id = id.as_str().ok_or_else(|| error("grant must be a string"))?;
                    roots.push(
                        self.config
                            .definitions
                            .get(id)
                            .ok_or_else(|| error(format!("unknown grant {id}")))?,
                    );
                }
            }
        }
        for node in self.config.definitions.values() {
            if node.get("choice_target").is_some() {
                roots.push(node);
            }
        }
        let mut components = Vec::new();
        let mut modifiers = Vec::new();
        loop {
            let previous = (components.len(), modifiers.len());
            for node in &roots {
                self.collect(node, "", &mut components, &mut modifiers)?;
            }
            if previous == (components.len(), modifiers.len()) {
                break;
            }
        }
        Ok((components, modifiers))
    }

    fn collect<'a>(
        &'a self,
        node: &'a Value,
        parent: &str,
        components: &mut Vec<(&'a Value, String)>,
        modifiers: &mut Vec<&'a Value>,
    ) -> Result<()> {
        if let Some(choice) = node.get("choice_target").and_then(Value::as_str) {
            let id = field(node, "id")?;
            if !components.iter().any(|(component, _)| {
                component.get("id").and_then(Value::as_str) == Some(choice)
                    && component["type"] == "choice"
            }) {
                return Ok(());
            }
            if !self
                .state
                .choices
                .get(choice)
                .is_some_and(|items| items.iter().any(|item| item == id))
            {
                return Ok(());
            }
        }
        let kind = field(node, "type")?;
        if kind == "modifier" {
            if !modifiers
                .iter()
                .any(|existing| std::ptr::eq(*existing, node))
            {
                modifiers.push(node);
            }
            return Ok(());
        }
        let address = node.get("address").and_then(Value::as_str).unwrap_or("");
        let path = if parent.is_empty() {
            address.to_owned()
        } else if address.is_empty() {
            parent.to_owned()
        } else {
            format!("{parent}.{address}")
        };
        if !path.is_empty()
            && !components.iter().any(|(existing, existing_path)| {
                std::ptr::eq(*existing, node) && existing_path == &path
            })
        {
            components.push((node, path.clone()));
        }
        if let Some(children) = node.get("subcomponents").and_then(Value::as_array) {
            for child in children {
                self.collect(child, &path, components, modifiers)?;
            }
        }
        Ok(())
    }

    fn resolve(
        &self,
        path: &str,
        components: &[(&Value, String)],
        modifiers: &[&Value],
        stack: &mut Vec<String>,
    ) -> Result<Value> {
        if stack.iter().any(|item| item == path) {
            return Err(error(format!("cyclic dependency at {path}")));
        }
        stack.push(path.to_owned());
        let result = (|| {
            let component = components
                .iter()
                .find(|(_, address)| address == path)
                .map(|(node, _)| *node)
                .ok_or_else(|| error(format!("unknown or inactive path {path}")))?;
            let kind = field(component, "type")?;
            let base = self
                .state
                .values
                .get(path)
                .or_else(|| component.get("base"));
            let mut value = if kind == "resource_pool" {
                let max = component
                    .get("max")
                    .ok_or_else(|| error(format!("resource {path} missing max")))?;
                let max = self.eval(max, components, modifiers, stack)?;
                json!({"max": max, "current": self.state.values.get(path).cloned().unwrap_or(max)})
            } else {
                let base = base.ok_or_else(|| error(format!("component {path} has no value")))?;
                self.eval(base, components, modifiers, stack)?
            };
            value = normalize(kind, value)?;
            for modifier in modifiers
                .iter()
                .filter(|modifier| modifier.get("target").and_then(Value::as_str) == Some(path))
            {
                let operand = self.eval(
                    modifier
                        .get("value")
                        .ok_or_else(|| error("modifier missing value"))?,
                    components,
                    modifiers,
                    stack,
                )?;
                value = match field(modifier, "op")? {
                    "set" => normalize(kind, operand)?,
                    "add" => json!(integer(&value)?
                        .checked_add(integer(&operand)?)
                        .ok_or_else(|| error("integer overflow"))?),
                    op => return Err(error(format!("unknown modifier operation {op}"))),
                };
            }
            Ok(value)
        })();
        stack.pop();
        result
    }

    fn eval(
        &self,
        expression: &Value,
        components: &[(&Value, String)],
        modifiers: &[&Value],
        stack: &mut Vec<String>,
    ) -> Result<Value> {
        if !expression.is_object() {
            return Ok(expression.clone());
        }
        match field(expression, "type")? {
            "path" => self.resolve(field(expression, "value")?, components, modifiers, stack),
            "count" => {
                let target = field(expression, "target")?
                    .strip_prefix("tags.")
                    .ok_or_else(|| error("count target must start with tags."))?;
                let sum = self
                    .state
                    .tags
                    .iter()
                    .filter(|(key, _)| {
                        if let Some(prefix) = target.strip_suffix(".*") {
                            key.starts_with(&format!("{prefix}."))
                        } else {
                            key.as_str() == target
                        }
                    })
                    .try_fold(0i64, |sum, (_, count)| {
                        sum.checked_add(*count)
                            .ok_or_else(|| error("integer overflow"))
                    })?;
                Ok(json!(sum))
            }
            "if" => {
                let condition = self.eval(
                    expression
                        .get("condition")
                        .ok_or_else(|| error("if missing condition"))?,
                    components,
                    modifiers,
                    stack,
                )?;
                self.eval(
                    expression
                        .get(if truthy(&condition)? { "then" } else { "else" })
                        .ok_or_else(|| error("if missing branch"))?,
                    components,
                    modifiers,
                    stack,
                )
            }
            op @ ("add" | "sub" | "mul" | "div") => {
                let operands = expression
                    .get("operands")
                    .and_then(Value::as_array)
                    .ok_or_else(|| error("operation missing operands"))?;
                if operands.len() < 2 {
                    return Err(error("operation needs at least two operands"));
                }
                let mut result =
                    integer(&self.eval(&operands[0], components, modifiers, stack)?)?;
                for operand in &operands[1..] {
                    let rhs = integer(&self.eval(operand, components, modifiers, stack)?)?;
                    result = match op {
                        "add" => result.checked_add(rhs),
                        "sub" => result.checked_sub(rhs),
                        "mul" => result.checked_mul(rhs),
                        _ if rhs == 0 => return Err(error("division by zero")),
                        _ if expression.get("rounding").and_then(Value::as_str)
                            == Some("floor") =>
                        {
                            result.checked_div_euclid(rhs).and_then(|quotient| {
                                if rhs < 0 && result.checked_rem(rhs) != Some(0) {
                                    quotient.checked_sub(1)
                                } else {
                                    Some(quotient)
                                }
                            })
                        }
                        _ => result.checked_div(rhs),
                    }
                    .ok_or_else(|| error("integer overflow"))?;
                }
                Ok(json!(result))
            }
            kind => Err(error(format!("unknown expression type {kind}"))),
        }
    }
}

fn integer(value: &Value) -> Result<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .ok_or_else(|| error(format!("expected integer, got {value}")))
}

fn truthy(value: &Value) -> Result<bool> {
    if let Some(boolean) = value.as_bool() {
        return Ok(boolean);
    }
    if let Some(number) = value.as_i64() {
        return Ok(number != 0);
    }
    Err(error(format!(
        "expected boolean or integer condition, got {value}"
    )))
}

fn normalize(kind: &str, value: Value) -> Result<Value> {
    match kind {
        "integer" => Ok(json!(integer(&value)?)),
        "boolean" => match &value {
            Value::Bool(_) => Ok(value),
            Value::String(text) if text == "true" => Ok(json!(true)),
            Value::String(text) if text == "false" => Ok(json!(false)),
            _ => Err(error(format!("expected boolean, got {value}"))),
        },
        "string" if !value.is_string() => Err(error(format!("expected string, got {value}"))),
        _ => Ok(value),
    }
}
