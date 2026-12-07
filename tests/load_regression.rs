use rusty_sheet_core::{Character, Class, Data, Dice, PlayerClass, Race, Uuid};
use std::fs;

#[test]
fn loading_preserves_character_progress_and_optional_race() {
    let directory = std::env::temp_dir().join(format!("rusty-sheet-{}", Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let mut data = Data::new();
    let mut class = Class::new("Class".into(), Dice::D8, 1);
    let subclass_id = class.create_subclass("Subclass".into());
    let mut player_class = PlayerClass::new(class.clone());
    player_class.lvl = 5;
    player_class.sub_class_id = subclass_id;
    player_class.sub_class = class.subclasses.get(&subclass_id).cloned();
    let mut character = Character::new("Hero".into());
    character.classes.push(player_class);
    let character_id = character.id;
    data.class_list.insert(class.id, class);
    let race = Race::new("Race".into());
    data.race_list.insert(race.id, race);
    data.character_list.insert(character.id, character);
    data.save_characters(&directory.join("a-characters.json"));
    data.save_file(&directory.join("z-definitions.json"));
    let loaded = Data::load_files(&directory);
    let character = &loaded.character_list[&character_id];
    assert!(character.race.is_none());
    assert_eq!(character.classes[0].lvl, 5);
    assert_eq!(
        character.classes[0].sub_class.as_ref().unwrap().id,
        subclass_id
    );
    assert!(character.get_possible_actions().is_empty());
    fs::remove_dir_all(directory).unwrap();
}
