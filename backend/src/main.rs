mod card;
mod deck_parser;
mod game;
mod opponent;
mod request;
mod server;

use card::Card;

// The deck file's cards from Scryfall: (deck, commanders)
fn load_deck(path: &str) -> (Vec<Card>, Vec<Card>) {
    let (commanders, deck): (Vec<_>, Vec<_>) = deck_parser::parse_deck(path).into_iter().partition(|entry| entry.commander);
    (request::request_deck(&deck), request::request_deck(&commanders))
}

fn main() {
    let (enemy_deck, enemy_commanders) = load_deck("deck_lists/enemy.txt");
    let (player_deck, player_commanders) = load_deck("deck_lists/player.txt");

    let mut player = game::Player::shuffle_deck("Giocatore", player_deck); // from here on player_deck is owned by player
    let mut enemy = game::Player::shuffle_deck("Enemy", enemy_deck); // from here on enemy_deck is owned by enemy
    player.add_commanders(player_commanders);
    enemy.add_commanders(enemy_commanders);

    // opening hands
    player.draw(7);
    enemy.draw(7);
    println!("\n{}: {} cards in library", player.name, player.library.len());

    server::run(game::Table::new(game::Game::new(player, enemy)));
}
