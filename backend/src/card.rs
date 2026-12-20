use serde::Deserialize;

// A card as Scryfall describes it.
// #[derive(Deserialize)] makes serde generate the code that fills the struct from JSON:
// each field is named like its JSON key, keys we don't list are ignored.
// Clone lets us make several copies of the same card, Debug lets us print it with {:?}.
#[derive(Deserialize, Clone, Debug, Default)] // Default: an empty card, handy in tests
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

    // Picture links: single-faced cards have them here, double-faced cards on each face
    pub image_uris: Option<ImageUris>,
    #[serde(default)]
    pub card_faces: Vec<CardFace>,

    // Related cards (the tokens it makes, meld partners...): used to suggest the deck's tokens
    #[serde(default)]
    pub all_parts: Vec<RelatedCard>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct RelatedCard {
    pub component: String, // "token", "meld_part", "combo_piece"...
    pub name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ImageUris {
    pub normal: String, // 488x680 jpg
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct CardFace {
    pub image_uris: Option<ImageUris>,
}

impl Card {
    // Link to the card picture: the front, or the back face of a double-faced card (None if it has none)
    pub fn image_url(&self, back: bool) -> Option<&str> {
        let uris = if back {
            self.card_faces.get(1)?.image_uris.as_ref()
        } else {
            self.image_uris
                .as_ref()
                .or_else(|| self.card_faces.first()?.image_uris.as_ref())
        };
        uris.map(|uris| uris.normal.as_str())
    }
}

// Prints the deck grouping identical copies, e.g. "8x Island".
// chunk_by splits the list into groups of consecutive cards with the same name:
// it works because request_deck puts copies next to each other (not anymore after shuffling).
pub fn print_deck(deck: &[Card]) {
    println!(" >> {} carte nel mazzo << ", deck.len());

    for copies in deck.chunk_by(|a, b| a.name == b.name) {
        let card = &copies[0];
        println!(
            "{}x {} {} — {}",
            copies.len(),
            card.name,
            card.mana_cost,
            card.type_line
        );
    }
}
