mod card;
mod deck_parser;
mod request;

use card::Card;


// Stampa il mazzo raggruppando le copie uguali, es. "8x Island".
// chunk_by divide la lista in gruppi di carte consecutive con lo stesso nome:
// funziona perché request_deck mette le copie una dopo l'altra (dopo aver mescolato non più).
fn print_deck(deck: &[Card]) {
    println!(" >> {} carte nel mazzo << ", deck.len());

    for copies in deck.chunk_by(|a, b| a.name == b.name) {
        let card = &copies[0];
        println!("{}x {} {} — {}", copies.len(), card.name, card.mana_cost, card.type_line);
    }
}


fn main() {
    let enemy_deck = request::request_deck(&deck_parser::parse_deck("deck_lists/enemy.txt"));
    let player_deck = request::request_deck(&deck_parser::parse_deck("deck_lists/player.txt"));

    println!("\n=== CARTE AVVERSARIO ===");
    print_deck(&enemy_deck);

    println!("\n=== CARTE GIOCATORE ===");
    print_deck(&player_deck);
}
