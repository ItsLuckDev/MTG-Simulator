/* RESPONSE FORMAT (una carta dentro "data")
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

use crate::deck_parser::DeckEntry;
use serde_json::{json, Value};
use std::thread;
use std::time::Duration;

const ENDPOINT: &str = "https://api.scryfall.com/cards/collection";


pub fn request_deck(deck: &[DeckEntry]) -> Value { //[DeckEntry] means "a chunk of DeckEntry"
  let mut all_cards = Vec::new();
  let mut not_found = Vec::new();

  for chunk in deck.chunks(75) { // scryfall accepts max 75 identifiers per request
    // build the request body
    let mut identifiers = Vec::new();
    for card in chunk {
      identifiers.push(json!({
        "set": card.set_code,
        "collector_number": card.collector_number,
      }));
    }
    let body = json!({ "identifiers": identifiers });

    // send the request and get the JSON
    let mut resp = ureq::post(ENDPOINT)
      .header("User-Agent", "MTG-Sim/0.1")
      .header("Accept", "application/json")
      .send_json(&body)
      .expect("ERR: Scryfall request failed");

    let answer: Value = resp
      .body_mut()
      .read_json()
      .expect("ERR: Scryfall sent back invalid JSON");

    // unify chunks
    if let Some(cards) = answer["data"].as_array() {
      all_cards.extend(cards.iter().cloned());
    }
    if let Some(missing) = answer["not_found"].as_array() {
      not_found.extend(missing.iter().cloned());
    }

    thread::sleep(Duration::from_millis(100)); // scryfall asks for 50-100ms between requests
  }

  json!({ "data": all_cards, "not_found": not_found })
}
