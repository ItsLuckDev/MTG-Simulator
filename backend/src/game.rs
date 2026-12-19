use crate::card::Card;
use rand::seq::SliceRandom; // adds the .shuffle() method to Vec

// A player and their zones. Each zone is a Vec<Card>.
pub struct Player {
    pub name: String,
    pub life: i32,          // i32, not u32: life can go below zero
    pub library: Vec<Card>, // the TOP of the library is the END of the Vec (draw with pop())
    pub hand: Vec<Card>,
    pub battlefield: Vec<Card>,
    pub graveyard: Vec<Card>,
    pub exile: Vec<Card>,
}

impl Player {
    pub fn new(name: &str, mut deck: Vec<Card>) -> Player {
        deck.shuffle(&mut rand::rng()); // system random generator; &mut because each draw changes its state

        Player {
            name: name.to_string(),
            life: 40, // starting life in Commander
            library: deck,
            hand: Vec::new(),
            battlefield: Vec::new(),
            graveyard: Vec::new(),
            exile: Vec::new(),
        }
    }
}
