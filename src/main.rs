mod deck_parser;
mod request;



fn main() {
    let decks = ["decks/deck_lists/player.txt", "decks/deck_lists/enemy.txt"];
    
    for path in decks {
        let deck = deck_parser::parse_deck(path);
        let cards = request::request_deck(&deck);

        // "data" è sempre una lista: la crea request_deck, quindi unwrap non può fallire
        println!("{path}: {} carte ricevute", cards["data"].as_array().unwrap().len());
        println!("  non trovate: {}", cards["not_found"]);
    }
}