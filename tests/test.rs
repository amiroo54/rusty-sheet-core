mod tests {
    use std::{collections::HashMap, env::temp_dir, fs};
    use serde_json::json;
    use rusty_sheet_core::*;
    use uuid::serde::braced::serialize;

    fn name(name: String)
    {
        let json_object = json!({
            "component_type": "string",
            "address": "name",
            "value": name,
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    fn hp(current: i32) -> Component
    {
        let json_object = json!({
            "component_type": "resource_pool",
            "address": "hp",
            "max": "modifiers.con * 2", // This should be lvl * (hit dice average + con modifier + 2 if touch + 2 if dwarf)  
            "current": current.to_string(), // we'll probably need a component dependancy system like systemd services
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    fn ac() -> Component
    {
        let json_object = json!({
            "component_type": "integer",
            "address": "ac",
            "base": "10",
        }).to_string();
        let component = Component::new(json_object);
        component
    }


    fn skills() -> Component
    {
        let json_object = json!({
            "component_type": "container",
            "address": "skills",
            "subcomponents": [
                {
                    "component_type": "container",
                    "address": "skills.insight",
                    "subcomponents": [
                        {
                            "component_type": "boolean",
                            "address": "skills.insight.profeciency",
                            "base": "false",
                        },
                        {
                            "component_type": "boolean",
                            "address": "skills.insight.experties",
                            "base": "false",
                        }
                    ]
                },
                {
                    "component_type": "container",
                    "address": "skills.perception",
                    "subcomponents": [
                        {
                            "component_type": "boolean",
                            "address": "skills.perception.profeciency",
                            "base": "false",
                        },
                        {
                            "component_type": "boolean",
                            "address": "skills.perception.experties",
                            "base": "false",
                        }
                    ]
                },
                {
                    "component_type": "container",
                    "address": "skills.survival",
                    "subcomponents": [
                        {
                            "component_type": "boolean",
                            "address": "skills.survival.profeciency",
                            "base": "false",
                        },
                        {
                            "component_type": "boolean",
                            "address": "skills.survival.experties",
                            "base": "false",
                        }
                    ]
                },
                
            ]
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    fn abilities() -> Component
    {
        let json_object = json!({
            "component_type": "container",
            "address": "abilities",
            "subcomponents": [
                {
                    "component_type": "integer",
                    "address": "abilities.str",
                    "base": "15"
                },                
                {
                    "component_type": "integer",
                    "address": "abilities.dex",
                    "base": "8"
                },
                {
                    "component_type": "integer",
                    "address": "abilities.con",
                    "base": "14"
                },
                {
                    "component_type": "integer",
                    "address": "abilities.int",
                    "base": "10"
                },
                {
                    "component_type": "integer",
                    "address": "abilities.wis",
                    "base": "20"
                },
                {
                    "component_type": "integer",
                    "address": "abilities.cha",
                    "base": "10"
                },
            ]
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    fn ability_modifiers()
    {
        let json_object = json!({
            "component_type": "container",
            "address": "modifiers",
            "subcomponents": [
                {
                    "component_type": "integer",
                    "address": "modifiers.str",
                    "base": "(abilities.str - 10) / 2"
                },                
                {
                    "component_type": "integer",
                    "address": "modifiers.dex",
                    "base": "(abilities.dex - 10) / 2"
                },
                {
                    "component_type": "integer",
                    "address": "modifiers.con",
                    "base": "(abilities.con - 10) / 2"
                },
                {
                    "component_type": "integer",
                    "address": "modifiers.int",
                    "base": "(abilities.int - 10) / 2"
                },
                {
                    "component_type": "integer",
                    "address": "modifiers.wis",
                    "base": "(abilities.wis - 10) / 2"
                },
                {
                    "component_type": "integer",
                    "address": "modifiers.cha",
                    "base": "(abilities.cha - 10) / 2"
                },
            ]
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    fn elf() -> Component 
    {
        let json_object = json!({
            "component_type": "container",
            "address": "race",
            "subcomponents": [
                {
                    "component_type": "modifier",
                    "address": "race.speed",
                    "op": "set",
                    "value": "30",
                    "target": "speed"
                },
                {
                    "component_type": "modifier",
                    "address": "race.features",
                    "op": "set",
                    "value": "true",
                    "target": "abilities.insight.proficiency"
                },
                {
                    "component_type": "modifier",
                    "address": "race.features",
                    "op": "set",
                    "value": "true",
                    "target": "abilities.perception.proficiency"
                },
                                {
                    "component_type": "modifier",
                    "address": "race.features",
                    "op": "set",
                    "value": "true",
                    "target": "abilities.survival.proficiency"
                },
            ]
        }).to_string();
    }

    fn mage_armor()
    {
        let json_object = json!({
            "component_type": "active_effect",
            "address": "effects.mage_armor",
            "op": "set",
            "value": "13 + modifiers.dex"
        }).to_string();
        let component = Component::new(json_object);
        component
    }

    #[test]
    fn test_character_creation() {
        let character: Entity = Box::new(Entity::EntityBuilder()
                    .component(name("Winston".to_string()))
                    .component(hp(10)))
                    .component(ac())
                    .component(abilities())
                    .component(elf())
                    .component(mage_armor())
                    .build();
        
        
        assert_eq!(character.get_value("name"), "Winston");

        assert_eq!(character.get_value("abilities.survival.proficiency"), true);
        assert_eq!(character.get_value("abilities.perception.proficiency"), true);
        assert_eq!(character.get_value("abilities.insight.proficiency"), true);

        assert_eq!(character.get_value("abilities.str"), 15);
        assert_eq!(character.get_value("modifiers.con"), 2);
    }

    #[test]
    fn test_save_load_json() {
        let temp_dir = temp_dir().join("RustySheet");

        if !fs::metadata(&temp_dir).is_ok() {
            let _ = fs::create_dir(&temp_dir);
        }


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
