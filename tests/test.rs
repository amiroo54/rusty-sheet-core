mod tests {
    use std::{collections::HashMap, env::temp_dir, fs};
    use rusty_sheet_core::*;
    use serde_json::Value;

    fn fixtures(source: &str) -> Vec<Value> {
        serde_json::from_str(source).expect("fixture must contain a JSON array")
    }

    fn component<'a>(components: &'a [Value], id: &str) -> &'a Value {
        components.iter().find(|value| value["id"] == id)
            .unwrap_or_else(|| panic!("missing component {id}"))
    }

    fn children(component: &Value) -> &[Value] {
        component["subcomponents"].as_array().expect("missing subcomponents")
    }

    #[test]
    fn character_rules_define_abilities_and_skills() {
        let rules = fixtures(include_str!("rules.json"));
        let character = component(&rules, "character");
        let grants = character["grants"].as_array().unwrap();
        for id in grants {
            component(&rules, id.as_str().unwrap());
        }

        let abilities = children(component(&rules, "abilities"));
        assert_eq!(abilities.len(), 6);
        let skills = children(component(&rules, "skills"));
        assert_eq!(skills.len(), 18);
        assert!(skills.iter().any(|skill| skill["params"]["name"] == "perception"));
        assert_eq!(
            component(&rules, "vision")["subcomponents"][4]["base"]["operands"][0]["value"],
            "skills.perception.score"
        );
    }

    #[test]
    fn elf_lineage_spells_reference_spell_fixtures() {
        let content = fixtures(include_str!("content.json"));
        let spells = fixtures(include_str!("spell.json"));
        let elf = children(component(&content, "elf"));
        let expected = [
            ("elf_drow", ["dancing_lights", "faerie_fire", "darkness"]),
            ("elf_high", ["prestidigitation", "detect_magic", "misty_step"]),
            ("elf_wood", ["druidcraft", "longstrider", "pass_without_trace"]),
        ];

        for (lineage, spell_names) in expected {
            let grants: Vec<_> = children(component(elf, lineage)).iter()
                .filter(|entry| entry["type"] == "spell_grant").collect();
            assert_eq!(grants.len(), 3);
            for (index, (grant, name)) in grants.iter().zip(spell_names).enumerate() {
                assert_eq!(grant["spell"], name);
                assert_eq!(grant["character_level"], [1, 3, 5][index]);
                assert!(spells.iter().any(|spell| spell["params"]["name"] == name));
                if index > 0 {
                    assert_eq!(grant["free_casts_per_long_rest"], 1);
                }
            }
        }

        let choice = component(elf, "elf_keen_senses");
        assert_eq!(choice["max_selection"], 1);
        let options: Vec<_> = elf.iter().filter(|entry| entry["choice_target"] == "elf_keen_senses").collect();
        assert_eq!(options.len(), 3);
        for option in options {
            assert!(option["target"].as_str().unwrap().starts_with("skills."));
            assert_eq!(option["value"], 1);
        }
    }

    #[test]
    fn cleric_and_life_domain_have_level_gated_features() {
        let content = fixtures(include_str!("content.json"));
        let cleric = children(component(&content, "cleric"));
        assert_eq!(component(cleric, "cleric_channel_divinity")["class_level"], 2);
        assert_eq!(component(cleric, "cleric_divine_intervention")["class_level"], 10);
        assert_eq!(component(cleric, "cleric_greater_divine_intervention")["class_level"], 20);

        let life = children(component(&content, "cleric_life"));
        assert_eq!(component(life, "cleric_life_disciple_of_life")["class_level"], 3);
        assert_eq!(component(life, "cleric_life_blessed_healer")["class_level"], 6);
        assert_eq!(component(life, "cleric_life_supreme_healing")["class_level"], 17);
        assert_eq!(component(life, "cleric_life_spells")["always_prepared"], true);
    }

    #[test]
    fn test_save_load_json() {
        let temp_dir = temp_dir().join(format!("RustySheet-{}", Uuid::new_v4()));
        fs::create_dir(&temp_dir).unwrap();


        let mut data = Data::new();

        let race = Race::new("Dwarf".to_string());
        let mut starting_class = Class::new("Rogue".to_string(), Dice::D6, 3);
        starting_class.create_subclass("Thief".to_string());
        let item = Item::new("Greataxe".to_string());
        
        data.race_list.insert(race.id, race);
        data.class_list.insert(starting_class.id, starting_class);
        data.item_list.insert(item.id, item);
        
        let mut character = Character::new("Mobin".to_string());
        data.get_class_options().apply_option(&mut character, 0);
        data.get_race_options().apply_option(&mut character, 0);
        
        data.character_list.insert(character.id, character);


        data.save_file(&temp_dir.join("Player's Handbook.sheet"));
        data.save_characters(&temp_dir.join("characters.char"));

        let loaded_data = Data::load_files(&temp_dir);

        assert!(compare_hashmaps(&data.race_list, &loaded_data.race_list));
        assert!(compare_hashmaps(&data.class_list, &loaded_data.class_list));
        assert!(compare_hashmaps(&data.item_list, &loaded_data.item_list));
        assert!(compare_hashmaps(&data.character_list, &loaded_data.character_list));
        fs::remove_dir_all(&temp_dir).unwrap();
        
    }

    fn compare_hashmaps <T: PartialEq> (map1: &HashMap<Uuid, T>, map2: &HashMap<Uuid, T>) -> bool {
        if map1.len() != map2.len() {
            return false;
        }
    
        for (key, value) in map1 {
            if map2.get(key) != Some(value) {
                return false;
            }
        }
    
        true
    }

    #[test]
    fn test_default_character() {
        let default_character = Character::default();
        
        assert_eq!(default_character.name, "");
        assert!(default_character.race.is_none(), "race is not None");
        assert_eq!(default_character.classes.len(), 0);
        assert_eq!(default_character.base_stat.strength, 10);
        assert_eq!(default_character.base_stat.dexterity, 10);
    }

    #[test]
    fn action_test() {
        let mut race = Race::new("Wood Elf".to_string());
        let mut race_actions = Vec::<Action>::new();
        race_actions.push(Action::new("Fleet of Foot. Your base walking speed increases to 35 feet.".to_string(), 1, ActionType::Trait));
        race_actions.push(Action::new("Mask of the Wild. You can attempt to hide even when you are only lightly obscured by foliage, heavy rain, falling snow, mist, and other natural phenomena.".to_string(), 1, ActionType::Trait));
        race.actions = race_actions;
        
        let mut class = Class::new("Druid".to_string(), Dice::D8, 2);
        let mut class_actions = Vec::<Action>::new();
        class_actions.push(Action::new("You know Druidic, the secret language of druids. You can speak the language and use it to leave hidden messages. You and others who know this language automatically spot such a message. Others spot the message's presence with a successful DC 15 Wisdom (Perception) check but can't decipher it without magic.".to_string(), 1, ActionType::Trait));
        class_actions.push(Action::new("Starting at 2nd level, you can use your action to magically assume the shape of a beast that you have seen before. You can use this feature twice. You regain expended uses when you finish a short or long rest.".to_string(), 2, ActionType::Action));
        class.actions = class_actions;

        let mut data = Data::new();
        data.race_list.insert(race.id.clone(), race);
        data.class_list.insert(class.id, class);
        
        let mut character = Character::new("Fox".to_string());
        data.get_class_options().apply_option(&mut character, 0);
        data.get_race_options().apply_option(&mut character, 0);
        character.classes[0].lvl_up();
        assert_eq!(character.get_possible_actions().len(), 3);
    
        character.classes[0].lvl = 2;
        assert_eq!(character.get_possible_actions().len(), 4);
    }


    #[test]
    fn lvl_up_test()
    {
        let race = Race::new("Dragonborn".to_string());
        let mut starting_class = Class::new("Paladin".to_string(), Dice::D8, 3);
        starting_class.create_subclass("Devotion".to_string());
        starting_class.create_subclass("Oathbreaker".to_string());

        let mut data: Data = Data::new();
        data.class_list.insert(starting_class.id.clone(), starting_class);
        data.race_list.insert(race.id.clone(), race);
    
        let mut character = Character::new("Winston".to_string());
        
        data.get_class_options().apply_option(&mut character, 0);
        

        let first_choices = character.classes[0].lvl_up();
        assert_eq!(character.classes[0].lvl, 1);
        let second_choices = character.classes[0].lvl_up();
        assert_eq!(character.classes[0].lvl, 2);        
        let third_choices = character.classes[0].lvl_up();
        assert_eq!(character.classes[0].lvl, 3);

        assert_eq!(first_choices.len(), 0);
        assert_eq!(second_choices.len(), 0);
        assert_eq!(third_choices.len(), 1);
        assert_eq!(third_choices[0].options.len(), 2)
        
    }

    #[test]
    fn choice_test()
    {
        let dragonborn = Race::new("Dragonborn".to_string());
        let warforged = Race::new("Warforged".to_string());
        let mut clreic = Class::new("cleric".to_string(), Dice::D8, 1);
        clreic.create_subclass("Forge domain".to_string());
        clreic.create_subclass("Life domain".to_string());
    
        let mut data = Data::new();
        data.race_list.insert(dragonborn.id, dragonborn);
        data.race_list.insert(warforged.id, warforged);
        data.class_list.insert(clreic.id, clreic);
        
        let options = data.get_race_options();
        assert_eq!(options.options.len(), 2);

        
        
    }
}
