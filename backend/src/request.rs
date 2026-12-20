/* RESPONSE FORMAT (one card inside "data")
{
  "name": "Aerial Surveyor",
  "set": "nec",
  "collector_number": "5",
  "image_uris": {
    "small":       "https://cards.scryfall.io/small/front/.../....jpg",
    "normal":      "https://cards.scryfall.io/normal/front/.../....jpg",
    "large":       "https://cards.scryfall.io/large/front/.../....jpg",
    "png":         "https://cards.scryfall.io/png/front/.../....png",
    "art_crop":    "https://cards.scryfall.io/art_crop/front/.../....jpg",
    "border_crop": "https://cards.scryfall.io/border_crop/front/.../....jpg"
  },
  ...
}
*/

use crate::card::Card;
use crate::deck_parser::DeckEntry;
use serde::Deserialize;
use serde_json::json;
use std::thread;
use std::time::Duration;

const ENDPOINT: &str = "https://api.scryfall.com/cards/collection";
const SEARCH: &str = "https://api.scryfall.com/cards/search";

// The part of Scryfall's response we care about: the list of cards found.
// The rest (e.g. "not_found") is ignored: we detect missing cards ourselves, see below.
#[derive(Deserialize)]
struct CollectionResponse {
    data: Vec<Card>,
}

// Turns the deck file lines into a real deck: one Card per physical copy.
// E.g. "8 Island (FIN) 297" becomes 8 "Island" Cards one after another.
// &[DeckEntry] = "a slice of DeckEntry".
pub fn request_deck(entries: &[DeckEntry]) -> Vec<Card> {
    let mut deck = Vec::new();

    // Scryfall accepts at most 75 cards per request: split the list into chunks
    for chunk in entries.chunks(75) {
        // request body: { "identifiers": [ { "set": ..., "collector_number": ... }, ... ] }
        let mut identifiers = Vec::new();
        for entry in chunk {
            identifiers.push(json!({
              "set": entry.set_code,
              "collector_number": entry.collector_number,
            }));
        }
        let body = json!({ "identifiers": identifiers });

        // send the request; serde converts the JSON straight into CollectionResponse
        let answer: CollectionResponse = ureq::post(ENDPOINT)
            .header("User-Agent", "MTG-Sim/0.1")
            .header("Accept", "application/json")
            .send_json(&body)
            .expect("ERR: Scryfall request failed")
            .body_mut()
            .read_json()
            .expect("ERR: Scryfall sent back unexpected JSON");

        // Scryfall doesn't return quantities: for each deck line we look for the card
        // with the same set and number and add it to the deck as many times as the line says.
        for entry in chunk {
            // compare sets case-insensitively: "FIN" in the file, "fin" from Scryfall
            let found = answer.data.iter().find(|card| {
                card.set.eq_ignore_ascii_case(&entry.set_code)
                    && card.collector_number == entry.collector_number
            });

            match found {
                Some(card) => {
                    for _ in 0..entry.quantity {
                        deck.push(card.clone());
                    }
                }
                None => eprintln!(
                    "ATTENZIONE: non trovata su Scryfall: {} ({} {})",
                    entry.name, entry.set_code, entry.collector_number
                ),
            }
        }

        thread::sleep(Duration::from_millis(100)); // Scryfall asks for 50-100 ms between requests
    }

    deck
}

// The token called `name` on Scryfall: the one with exactly that name if there is one, otherwise
// the first match (e.g. "Treasure" also matches double tokens like "Dinosaur // Treasure").
// None if there is no such token or Scryfall can't be reached.
pub fn find_token(name: &str) -> Option<Card> {
    let query = format!("t:token {name}");
    let answer: CollectionResponse = ureq::get(SEARCH)
        .query("q", &query)
        .query("include_extras", "true") // tokens count as "extras" for Scryfall
        .header("User-Agent", "MTG-Sim/0.1")
        .header("Accept", "application/json")
        .call()
        .ok()? // Scryfall answers 404 when nothing matches
        .body_mut()
        .read_json()
        .ok()?;

    let mut cards = answer.data;
    if cards.is_empty() {
        return None;
    }
    let exact = cards.iter().position(|card| card.name.eq_ignore_ascii_case(name));
    Some(cards.swap_remove(exact.unwrap_or(0)))
}
