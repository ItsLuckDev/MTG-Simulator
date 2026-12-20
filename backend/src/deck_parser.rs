use std::fs;

// One line of the deck file, e.g. 1 Aerial Surveyor (NEC) 5
pub struct DeckEntry {
    pub quantity: u32,            // 1
    pub name: String,             // Aerial Surveyor
    pub set_code: String,         // NEC
    pub collector_number: String, // 5 (String because numbers like "123a" exist)
    pub commander: bool,          // listed under a "Commander" header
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
        commander: false,
    })
}

pub fn parse_deck(path: &str) -> Vec<DeckEntry> {
    let text = fs::read_to_string(path).expect("ERR: cannot read deck file");
    parse(&text).unwrap_or_else(|line| panic!("ERR: {path}: invalid line: {line}"))
}

// The file may be split by section headers, as in Moxfield's Arena export:
//   Commander / Deck / Sideboard / Companion / Maybeboard (a trailing ':' is fine too).
// Without headers every line is a deck card. Only Commander and Deck cards are kept.
// Err holds the first line that is neither a header nor a card.
fn parse(text: &str) -> Result<Vec<DeckEntry>, String> {
    let mut deck = Vec::new();
    let mut section = "deck".to_string();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let header = line.trim_end_matches(':').to_lowercase();
        if ["commander", "deck", "sideboard", "companion", "maybeboard"].contains(&header.as_str()) {
            section = header;
            continue;
        }
        let mut entry = parse_line(line).ok_or_else(|| line.to_string())?;
        entry.commander = section == "commander";
        if section == "commander" || section == "deck" {
            deck.push(entry);
        }
    }

    Ok(deck)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_list_and_sections() {
        let plain = parse("1 Sol Ring (C21) 263\n\n4 Island (FIN) 297 *F*\n").unwrap();
        assert_eq!(plain.len(), 2);
        assert!(!plain[0].commander && plain[1].quantity == 4);

        let text = "Commander\n1 Yuffie Kisaragi (FCA) 60\n\nDeck\n1 Sol Ring (C21) 263\nSIDEBOARD:\n1 Opt (XLN) 65\n";
        let deck = parse(text).unwrap();
        let names: Vec<(&str, bool)> = deck.iter().map(|e| (e.name.as_str(), e.commander)).collect();
        assert_eq!(names, [("Yuffie Kisaragi", true), ("Sol Ring", false)]);

        assert_eq!(parse("Deck\nnot a card\n").err().unwrap(), "not a card");
    }
}
