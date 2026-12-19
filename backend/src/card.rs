use serde::Deserialize;

// A card as Scryfall describes it.
// #[derive(Deserialize)] makes serde generate the code that fills the struct from JSON:
// each field is named like its JSON key, keys we don't list are ignored.
// Clone lets us make several copies of the same card, Debug lets us print it with {:?}.
#[derive(Deserialize, Clone, Debug)]
pub struct Card {
    pub name: String,             // "Arcane Signet"
    pub set: String,              // "fic" (Scryfall writes it lowercase)
    pub collector_number: String, // "332"
    pub type_line: String,        // "Artifact"
    pub cmc: f64,                 // 2.0 = total mana cost (f64 because 0.5-cost cards exist)

    // #[serde(default)]: if the key is missing from the JSON, use the empty value ("" or empty list).
    // This happens with double-faced cards, which keep this data inside "card_faces".
    #[serde(default)]
    pub mana_cost: String, // "{2}"
    #[serde(default)]
    pub oracle_text: String, // rules text
    #[serde(default)]
    pub colors: Vec<String>, // ["U", "B"], empty for colorless cards

    // Option: only creatures have power and toughness, other cards get None.
    pub power: Option<String>, // "3" (String because values like "*" exist)
    pub toughness: Option<String>,
}
