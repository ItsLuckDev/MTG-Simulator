use std::fs;

// One line of the deck file, e.g. 1 Aerial Surveyor (NEC) 5
pub struct DeckEntry {
    pub quantity: u32,            // 1
    pub name: String,             // Aerial Surveyor
    pub set_code: String,         // NEC
    pub collector_number: String, // 5 (String because numbers like "123a" exist)
}

// Returns None if the line is not in the expected format.
// `?` means: "if this is None, return None right away".
fn parse_line(line: &str) -> Option<DeckEntry> {
    let (quantity, rest) = line.split_once(' ')?; // "1" | "Aerial Surveyor (NEC) 5 *F*"
    let (name, rest) = rest.rsplit_once(" (")?; // "Aerial Surveyor" | "NEC) 5 *F*"
    let (set_code, rest) = rest.split_once(')')?; // "NEC" | " 5 *F*"
    let collector_number = rest.split_whitespace().next()?; // "5" (the rest, e.g. *F* = foil, is ignored)
    let quantity: u32 = quantity.parse().ok()?;

    Some(DeckEntry {
        quantity,
        name: name.to_string(),
        set_code: set_code.to_string(),
        collector_number: collector_number.to_string(),
    })
}

pub fn parse_deck(path: &str) -> Vec<DeckEntry> {
    let text = fs::read_to_string(path).expect("ERR: cannot read deck file");
    let mut deck = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match parse_line(line) {
            Some(entry) => deck.push(entry),
            None => panic!("ERR: {path}: invalid line: {line}"),
        }
    }

    deck
}
