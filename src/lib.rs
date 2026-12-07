pub mod mods;
pub mod sheet;
pub use sheet::{Config, Sheet, SheetError, SheetState};
pub use mods::{*};
use serde_json::json;

use std::{collections::hash_map::HashMap, fs::{self, File}, io::{BufReader, Write}, path::Path};


///    The building block of this library. 
///   Holds all the relevant info like races, classes, items and characters.
pub struct Data
{
    pub race_list: HashMap<Uuid, Race>,
    pub class_list: HashMap<Uuid, Class>,
    pub item_list: HashMap<Uuid, Item>,
    pub character_list: HashMap<Uuid, Character>,
}
impl Data {
    /// Creates a new instance of Data struct.
    pub fn new() -> Self
    {
        Data
        {
            race_list: HashMap::new(),
            class_list: HashMap::new(),
            item_list: HashMap::new(),
            character_list: HashMap::new()
        }
    }
    /// Loads a single file made with save_file into the `data` variable.
    fn load_file(path: &Path, data: &mut Data, subclasses: &mut HashMap<Uuid, SubClass>)
    {
        if let Ok(file) = File::open(&path) {
            let reader = BufReader::new(file);
            let json_data: serde_json::Value = serde_json::from_reader(reader).expect("Unable to parse JSON data");

            if let Some(races) = json_data.get("races") {
                data.race_list.extend(serde_json::from_value::<HashMap<Uuid, Race>>(races.clone()).expect("Unable to parse races data"));
            }
            
            if let Some(classes) = json_data.get("classes") {
                data.class_list.extend(serde_json::from_value::<HashMap<Uuid, Class>>(classes.clone()).expect("Unable to parse classes data"));
            }
            
            if let Some(items) = json_data.get("items") {
                data.item_list.extend(serde_json::from_value::<HashMap<Uuid, Item>>(items.clone()).expect("Unable to parse items data"));
            }
            
            if let Some(subclass_data) = json_data.get("subclasses") {
                subclasses.extend(serde_json::from_value::<HashMap<Uuid, SubClass>>(subclass_data.clone()).expect("Unable to parse subclasses data"));
            }

            if let Some(characters) = json_data.get("characters") {
                data.character_list.extend(serde_json::from_value::<HashMap<Uuid, Character>>(characters.clone()).expect("Unable to parse characters data"));
            }
        } else {
            eprintln!("File not found or could not be opened.");
        }
    }


    pub fn save_file(&self, path: &Path)
    {
        let mut subclass_list: HashMap<Uuid, SubClass> = HashMap::new();
        
        for class in &self.class_list
        {
            for sub in &class.1.subclasses
            {
                subclass_list.insert(sub.0.clone(), sub.1.clone());
            }
        }
        
        let json_data = json!({
            "races": self.race_list, "classes": self.class_list, "items": self.item_list, "subclasses": subclass_list
        });

        let mut file = File::create(path).expect("File creation failed");
        file.write_all(serde_json::to_string_pretty(&json_data).unwrap().as_bytes()).expect("Writing to file failed");
    }

    pub fn save_characters(&self, path: &Path)
    {
        let json_data = json!({
            "characters": self.character_list
        });

        let mut file = File::create(path).expect("File creation failed");
        file.write_all(serde_json::to_string_pretty(&json_data).unwrap().as_bytes()).expect("Writing to file failed");
    }

    pub fn load_files(file_folder: &Path) -> Self
    {
        let mut data = Data::new();
        let mut subclasses = HashMap::new();
        if let Ok(entries) = fs::read_dir(file_folder) {
            for entry in entries {
                if let Ok(entry) = entry {
                    let file_path = entry.path();
                    // Check if the file is a regular file before processing
                    if file_path.is_file() {
                        // Call the provided function on the file
                        Data::load_file(&file_path, &mut data, &mut subclasses);
                    }
                }
            }
        }
        for (id, subclass) in subclasses {
            data.class_list.get_mut(&subclass.class_id).expect("Subclass references an unknown class").subclasses.insert(id, subclass);
        }
        let mut characters = std::mem::take(&mut data.character_list);
        for character in characters.values_mut() {
            character.populate_from_ids(&data);
        }
        data.character_list = characters;
        data
    }

    pub fn get_race_options(&self) -> Choice
    {
        let mut choice = Choice::new("Race".to_string());
        for race in &self.race_list {
            let binding = race.clone().1.clone();
            let effect = |char: &mut Character|
            {
                char.race_id = binding.id.clone();
                char.race = Some(binding);
            };
            let opt = ChoiceOption
            {
                description: race.1.description.clone(),
                effect: Box::new(effect)  
            };
            choice.options.push(opt);
        }
        choice
    }

    pub fn get_class_options(&self) -> Choice
    {
        let mut choice = Choice::new("Class".to_string());
        for class in &self.class_list {
            let binding = class.1.clone();
            let effect = |char: &mut Character|
            {
                let pc = PlayerClass::new(binding);
                char.classes.push(pc);
            };
            let opt = ChoiceOption
            {
                description: class.1.name.clone(),
                effect: Box::new(effect)  
            };
            choice.options.push(opt);
        }
        choice
    }
}
