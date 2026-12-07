use rusty_sheet_core::{Config, SheetState};
use serde_json::json;

fn config() -> Config {
    Config::from_json(&[
        include_str!("rules.json"),
        include_str!("content.json"),
        include_str!("spell.json"),
    ])
    .unwrap()
}

#[test]
fn fixture_expressions_and_choices_drive_sheet_values() {
    let config = config();
    let mut sheet = config.sheet();
    assert!(sheet.get("ac").is_err());
    sheet.set_tag("pc", 1);
    sheet.set_tag("class.cleric", 1);
    sheet.set("abilities.dex.score", 9);
    sheet.set("abilities.con.score", 14);
    sheet.set("hit_points_from_class_levels", 8);
    assert_eq!(sheet.get("abilities.dex.modifier").unwrap(), json!(-1));
    assert_eq!(sheet.get("ac").unwrap(), json!(9));
    assert_eq!(sheet.get("hp").unwrap(), json!({"max": 10, "current": 10}));
    assert_eq!(sheet.get("proficiency_bonus").unwrap(), json!(2));
    sheet.choose("race_choice", vec!["elf".into()]).unwrap();
    assert_eq!(sheet.get("vision.darkvision").unwrap(), json!(60));
    sheet
        .choose("elf_elven_lineage", vec!["elf_drow".into()])
        .unwrap();
    assert_eq!(sheet.get("vision.darkvision").unwrap(), json!(120));
    sheet
        .choose("elf_keen_senses", vec!["elf_keen_senses_perception".into()])
        .unwrap();
    assert_eq!(sheet.get("vision.passive_perception").unwrap(), json!(12));
    assert!(sheet
        .choose(
            "elf_keen_senses",
            vec![
                "elf_keen_senses_perception".into(),
                "elf_keen_senses_insight".into()
            ]
        )
        .is_err());
    assert!(sheet
        .choose("elf_keen_senses", vec!["unknown".into()])
        .is_err());
    sheet.choose("race_choice", vec![]).unwrap();
    assert_eq!(sheet.get("vision.darkvision").unwrap(), json!(0));
    assert_eq!(sheet.get("vision.passive_perception").unwrap(), json!(10));
}

#[test]
fn state_round_trips_and_generic_rules_work() {
    let config = Config::from_json(&[r#"[
        {"id":"root","type":"rule","condition":true,"grants":["base","total"]},
        {"id":"base","type":"integer","address":"base","base":4},
        {"id":"total","type":"integer","address":"total","base":{"type":"mul","operands":[{"type":"path","value":"base"},3]}}
    ]"#]).unwrap();
    let mut sheet = config.sheet();
    sheet.set("base", 7);
    let serialized = serde_json::to_string(&sheet.state).unwrap();
    let state: SheetState = serde_json::from_str(&serialized).unwrap();
    assert_eq!(config.restore(state).get("total").unwrap(), json!(21));
}

#[test]
fn invalid_configuration_and_cycles_return_errors() {
    assert!(Config::from_json(&["{}"]).is_err());
    assert!(
        Config::from_json(&[r#"[{"id":"x","type":"integer"},{"id":"x","type":"integer"}]"#])
            .is_err()
    );
    let config = Config::from_json(&[r#"[
        {"id":"root","type":"rule","condition":true,"grants":["x"]},
        {"id":"x","type":"integer","address":"x","base":{"type":"path","value":"x"}}
    ]"#])
    .unwrap();
    assert!(config
        .sheet()
        .get("x")
        .unwrap_err()
        .to_string()
        .contains("cyclic"));
}

#[test]
fn choices_activate_independently_of_definition_order() {
    let config = Config::from_json(&[r#"[
      {"id":"root","type":"rule","condition":true,"grants":["root_choice","score"]},
      {"id":"root_choice","type":"choice","address":"root_choice"},
      {"id":"score","type":"integer","address":"score","base":0},
      {"id":"z_parent","type":"container","address":"parent","choice_target":"root_choice","subcomponents":[
        {"id":"child_option","type":"modifier","choice_target":"child_choice","target":"score","op":"set","value":9},
        {"id":"child_choice","type":"choice","address":"child_choice"}
      ]},
      {"id":"a_other","type":"modifier","choice_target":"child_choice","target":"score","op":"set","value":7}
    ]"#]).unwrap();
    let mut sheet = config.sheet();
    sheet
        .choose("root_choice", vec!["z_parent".into()])
        .unwrap();
    sheet
        .choose("child_choice", vec!["child_option".into()])
        .unwrap();
    assert_eq!(sheet.get("score").unwrap(), json!(9));
    sheet
        .choose("child_choice", vec!["a_other".into()])
        .unwrap();
    assert_eq!(sheet.get("score").unwrap(), json!(7));
    sheet.choose("root_choice", vec![]).unwrap();
    assert_eq!(sheet.get("score").unwrap(), json!(0));
}

fn expression_config(expression: serde_json::Value) -> Config {
    let source = json!([
        {"id": "root", "type": "rule", "condition": true, "grants": ["result"]},
        {"id": "result", "type": "integer", "address": "result", "base": expression}
    ])
    .to_string();
    Config::from_json(&[&source]).unwrap()
}

#[test]
fn arithmetic_expressions_handle_signs_and_multiple_operands() {
    let cases = [
        (json!({"type":"add","operands":[2, 3, 4]}), 9),
        (json!({"type":"sub","operands":[9, 3, 2]}), 4),
        (json!({"type":"mul","operands":[-2, 3, 4]}), -24),
        (json!({"type":"div","operands":[-7, 2]}), -3),
        (
            json!({"type":"div","rounding":"floor","operands":[-7, 2]}),
            -4,
        ),
        (
            json!({"type":"div","rounding":"floor","operands":[7, -2]}),
            -4,
        ),
        (
            json!({"type":"div","rounding":"floor","operands":[-7, -2]}),
            3,
        ),
        (
            json!({"type":"div","rounding":"floor","operands":[-8, 2]}),
            -4,
        ),
    ];
    for (expression, expected) in cases {
        let config = expression_config(expression.clone());
        assert_eq!(
            config.sheet().get("result").unwrap(),
            json!(expected),
            "{expression}"
        );
    }
}

#[test]
fn invalid_expressions_report_errors_without_panicking() {
    let cases = [
        (json!({"type":"div","operands":[1, 0]}), "division by zero"),
        (json!({"type":"add","operands":[i64::MAX, 1]}), "overflow"),
        (json!({"type":"div","operands":[i64::MIN, -1]}), "overflow"),
        (json!({"type":"mul","operands":[1]}), "at least two"),
        (
            json!({"type":"add","operands":[1, false]}),
            "expected integer",
        ),
        (json!({"type":"unknown"}), "unknown expression"),
        (
            json!({"type":"path","value":"missing"}),
            "unknown or inactive path",
        ),
        (json!({"type":"count","target":"invalid"}), "count target"),
    ];
    for (expression, message) in cases {
        let config = expression_config(expression.clone());
        let error = config.sheet().get("result").unwrap_err().to_string();
        assert!(error.contains(message), "{expression}: {error}");
    }
}

#[test]
fn conditional_expressions_are_lazy_and_use_current_values() {
    let source = r#"[
        {"id":"root","type":"rule","condition":true,"grants":["enabled","result"]},
        {"id":"enabled","type":"boolean","address":"enabled","base":"false"},
        {"id":"result","type":"integer","address":"result","base":{"type":"if",
          "condition":{"type":"path","value":"enabled"},"then":42,
          "else":{"type":"div","operands":[1,0]}}}
    ]"#;
    let config = Config::from_json(&[source]).unwrap();
    let mut sheet = config.sheet();
    assert!(sheet
        .get("result")
        .unwrap_err()
        .to_string()
        .contains("division by zero"));
    sheet.set("enabled", true);
    assert_eq!(sheet.get("result").unwrap(), json!(42));
    sheet.set("enabled", "invalid");
    assert!(sheet
        .get("result")
        .unwrap_err()
        .to_string()
        .contains("expected boolean"));
}

#[test]
fn tag_counts_and_rule_activation_update_dynamically() {
    let config = config();
    let mut sheet = config.sheet();
    sheet.set_tag("pc", 1);
    sheet.set_tag("class.cleric", 2);
    sheet.set_tag("class.wizard", 3);
    sheet.set_tag("classical.other", 50);
    assert_eq!(sheet.get("level").unwrap(), json!(5));
    assert_eq!(sheet.get("proficiency_bonus").unwrap(), json!(3));
    sheet.set_tag("pc", 0);
    assert!(sheet.get("level").is_err());
    sheet.set_tag("pc", 1);
    sheet.set_tag("class.cleric", 0);
    assert_eq!(sheet.get("level").unwrap(), json!(3));
}

#[test]
fn resource_pool_current_is_saved_and_max_recalculates() {
    let config = config();
    let mut sheet = config.sheet();
    sheet.set_tag("pc", 1);
    sheet.set_tag("class.cleric", 2);
    sheet.set("abilities.con.score", 14);
    sheet.set("hit_points_from_class_levels", 13);
    assert_eq!(sheet.get("hp").unwrap(), json!({"max":17,"current":17}));
    sheet.set("hp", 8);
    sheet.set("abilities.con.score", 16);
    assert_eq!(sheet.get("hp").unwrap(), json!({"max":19,"current":8}));
    let state: SheetState =
        serde_json::from_str(&serde_json::to_string(&sheet.state).unwrap()).unwrap();
    assert_eq!(
        config.restore(state).get("hp").unwrap(),
        json!({"max":19,"current":8})
    );
}

#[test]
fn templates_expand_typed_parameters_and_reject_invalid_instances() {
    let config = config();
    let spell = config.definition("dancing_lights").unwrap();
    assert_eq!(spell["level"], 0);
    assert_eq!(spell["tags"], json!(["bard", "sorcerer", "wizard"]));
    let invalid = [
        r#"[{"type":"instance","template":"missing","params":{}}]"#,
        r#"[{"id":"t","type":"template","parameters":["name"],"body":{"type":"integer","id":"$name"}},{"type":"instance","template":"t","params":{}}]"#,
        r#"[{"id":"t","type":"template","parameters":[],"body":{"type":"instance","template":"t","params":{}}},{"type":"instance","template":"t","params":{}}]"#,
        r#"[{"id":"t","type":"template","parameters":[],"body":{"type":"integer","id":"$missing"}},{"type":"instance","template":"t","params":{}}]"#,
    ];
    for source in invalid {
        assert!(Config::from_json(&[source]).is_err(), "{source}");
    }
}

#[test]
fn choices_reject_duplicates_and_failures_leave_existing_selection_intact() {
    let config = config();
    let mut sheet = config.sheet();
    sheet.set_tag("pc", 1);
    sheet.choose("race_choice", vec!["elf".into()]).unwrap();
    sheet
        .choose("elf_spellcasting_ability", vec!["wis".into()])
        .unwrap();
    assert!(sheet
        .choose("elf_spellcasting_ability", vec!["invalid".into()])
        .is_err());
    assert_eq!(sheet.state.choices["elf_spellcasting_ability"], vec!["wis"]);
    assert!(sheet
        .choose("class_choice", vec!["cleric".into(), "cleric".into()])
        .is_err());
    assert!(sheet.choose("unknown", vec![]).is_err());
    sheet.choose("race_choice", vec![]).unwrap();
    assert!(sheet
        .choose("elf_spellcasting_ability", vec!["int".into()])
        .is_err());
}

#[test]
fn modifiers_apply_once_and_recompute_with_base_changes() {
    let source = r#"[
      {"id":"root","type":"rule","condition":true,"grants":["choice","score"]},
      {"id":"choice","type":"choice","address":"choice"},
      {"id":"score","type":"integer","address":"score","base":4},
      {"id":"boost","type":"modifier","choice_target":"choice","target":"score","op":"add","value":3}
    ]"#;
    let config = Config::from_json(&[source]).unwrap();
    let mut sheet = config.sheet();
    sheet.choose("choice", vec!["boost".into()]).unwrap();
    assert_eq!(sheet.get("score").unwrap(), json!(7));
    assert_eq!(sheet.get("score").unwrap(), json!(7));
    sheet.set("score", 10);
    assert_eq!(sheet.get("score").unwrap(), json!(13));
    sheet.choose("choice", vec![]).unwrap();
    assert_eq!(sheet.get("score").unwrap(), json!(10));
}

#[test]
fn restored_choices_tags_and_values_reproduce_derived_scores() {
    let config = config();
    let mut sheet = config.sheet();
    sheet.set_tag("pc", 1);
    sheet.set_tag("class.cleric", 5);
    sheet.set("abilities.wis.score", 16);
    sheet.set("saving_throws.wis.proficiency", true);
    sheet.choose("race_choice", vec!["elf".into()]).unwrap();
    sheet
        .choose("elf_elven_lineage", vec!["elf_wood".into()])
        .unwrap();
    sheet
        .choose("elf_keen_senses", vec!["elf_keen_senses_perception".into()])
        .unwrap();
    let state = serde_json::from_str(&serde_json::to_string(&sheet.state).unwrap()).unwrap();
    let mut restored = config.restore(state);
    assert_eq!(restored.get("speed.speed").unwrap(), json!(35));
    assert_eq!(
        restored.get("saving_throws.wis.modifier").unwrap(),
        json!(6)
    );
    assert_eq!(
        restored.get("vision.passive_perception").unwrap(),
        json!(16)
    );
    restored
        .choose("elf_elven_lineage", vec!["elf_drow".into()])
        .unwrap();
    assert_eq!(restored.get("speed.speed").unwrap(), json!(30));
    assert_eq!(restored.get("vision.darkvision").unwrap(), json!(120));
}
