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


use crate::card::Card;
use crate::deck_parser::DeckEntry;
use serde::Deserialize;
use serde_json::json;
use std::thread;
use std::time::Duration;

const ENDPOINT: &str = "https://api.scryfall.com/cards/collection";

// La parte della risposta di Scryfall che ci interessa: la lista delle carte trovate.
// Il resto (es. "not_found") viene ignorato: le carte mancanti le scopriamo da soli, vedi sotto.
#[derive(Deserialize)]
struct CollectionResponse {
  data: Vec<Card>,
}

// Trasforma le righe del file in un mazzo vero: una Card per ogni copia fisica.
// Es. "8 Island (FIN) 297" diventa 8 Card "Island" una dopo l'altra.
pub fn request_deck(entries: &[DeckEntry]) -> Vec<Card> { // &[DeckEntry] = "una fetta di DeckEntry"
  let mut deck = Vec::new();

  for chunk in entries.chunks(75) { // scryfall accepts max 75 identifiers per request
    // build the request body
    let mut identifiers = Vec::new();
    for entry in chunk {
      identifiers.push(json!({
        "set": entry.set_code,
        "collector_number": entry.collector_number,
      }));
    }
    let body = json!({ "identifiers": identifiers });

    // send the request; serde converte direttamente il JSON in CollectionResponse
    let answer: CollectionResponse = ureq::post(ENDPOINT)
      .header("User-Agent", "MTG-Sim/0.1")
      .header("Accept", "application/json")
      .send_json(&body)
      .expect("ERR: Scryfall request failed")
      .body_mut()
      .read_json()
      .expect("ERR: Scryfall sent back unexpected JSON");

    // Scryfall non restituisce le quantità: per ogni riga del file cerchiamo la carta
    // con stesso set e numero e la aggiungiamo al mazzo tante volte quanto indica la riga.
    for entry in chunk {
      let found = answer.data.iter().find(|card| {
        card.set.eq_ignore_ascii_case(&entry.set_code) // "FIN" nel file, "fin" da Scryfall
          && card.collector_number == entry.collector_number
      });

      match found {
        Some(card) => {
          for _ in 0..entry.quantity {
            deck.push(card.clone());
          }
        }
        None => eprintln!("ATTENZIONE: non trovata su Scryfall: {} ({} {})", entry.name, entry.set_code, entry.collector_number),
      }
    }

    thread::sleep(Duration::from_millis(100)); // scryfall asks for 50-100ms between requests
  }

  deck
}
