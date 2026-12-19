mod deck_parser;

fn main() {
    let decks = ["decks/player.txt", "decks/enemy.txt"];

    for path in decks {
        let deck = deck_parser::parse_deck(path);

        let mut total = 0;
        for card in &deck {
            total += card.quantity;
        }
        println!("{path}: {total} carte");

        for card in &deck {
            println!("  {}x {} ({}) {}", card.quantity, card.name, card.set_code, card.collector_number);
        }
    }
}
