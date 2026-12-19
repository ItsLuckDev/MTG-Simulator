mod card;
mod deck_parser;
mod game;
mod request;

use card::Card;

// Prints the deck grouping identical copies, e.g. "8x Island".
// chunk_by splits the list into groups of consecutive cards with the same name:
// it works because request_deck puts copies next to each other (not anymore after shuffling).
fn print_deck(deck: &[Card]) {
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

fn main() {
    let enemy_deck = request::request_deck(&deck_parser::parse_deck("deck_lists/enemy.txt"));
    let player_deck = request::request_deck(&deck_parser::parse_deck("deck_lists/player.txt"));

    println!("\n=== CARTE AVVERSARIO ===");
    print_deck(&enemy_deck);

    println!("\n=== CARTE GIOCATORE ===");
    print_deck(&player_deck);

    let player = game::Player::new("Giocatore", player_deck); // from here on player_deck is owned by player
    println!("\n{}: {} cards in library", player.name, player.library.len());
}
