use crate::card::Card;
use rand::seq::SliceRandom; // adds the .shuffle() method to Vec
use serde::Deserialize;
use std::rc::Rc;

const STARTING_LIFE: i32 = 40; // Commander
const HAND_SIZE: usize = 7;
const MAX_UNDO: usize = 200; // older steps are forgotten, so memory doesn't grow forever
const MAX_LOG: usize = 50;

// A card in play: the Scryfall data plus what changes during the game.
#[derive(Clone, Debug)]
pub struct GameCard {
    pub id: u32, // unique for its owner: two Islands are two different cards
    // Rc: the copies of the game kept for undo share the card data instead of duplicating it
    pub card: Rc<Card>,
    pub tapped: bool,
    pub flipped: bool,   // a double-faced card showing its back
    pub face_down: bool, // morph, manifest...: the other side doesn't see what it is
    pub counters: i32,
    pub x: f32, // position on the battlefield, in % of its width and height
    pub y: f32,
    pub token: bool,     // stops existing when it leaves the battlefield
    pub commander: bool, // starts (and restarts) in the command zone
    pub casts: u32,      // commanders: times cast from the command zone (tax = 2 each)
}

impl GameCard {
    fn new(id: u32, card: Rc<Card>) -> GameCard {
        GameCard {
            id,
            card,
            tapped: false,
            flipped: false,
            face_down: false,
            counters: 0,
            x: 0.0,
            y: 0.0,
            token: false,
            commander: false,
            casts: 0,
        }
    }

    // What a card forgets when it changes zone
    fn reset(&mut self) {
        self.tapped = false;
        self.flipped = false;
        self.face_down = false;
        self.counters = 0;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")] // in JSON: "library", "hand", ...
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Exile,
    Command,
}

const ZONES: [Zone; 6] = [
    Zone::Library,
    Zone::Hand,
    Zone::Battlefield,
    Zone::Graveyard,
    Zone::Exile,
    Zone::Command,
];

// The two sides of the table: the human player and the (future AI) enemy
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Player,
    Enemy,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Player => Side::Enemy,
            Side::Enemy => Side::Player,
        }
    }
}

// The numbers each player keeps track of
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerCounter {
    Life,
    Poison,
    CommanderDamage, // damage taken from the other side's commanders
}

// Everything a side can do: the page sends them for the player, the AI will use them for the enemy.
// In JSON the "type" field picks the variant: {"type": "move", "id": 3, "to": "graveyard"}
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Draw,
    Shuffle,
    Mulligan,  // hand back into the library, shuffle, draw 7 again
    NextTurn,  // ends this side's turn: the other side untaps and draws
    UntapAll,
    Restart,   // a new game with the same decks
    Mill { count: usize },  // top cards of the library into the graveyard
    Roll { sides: u32 },    // a die; 2 sides = a coin
    Move {
        id: u32,
        to: Zone,
        #[serde(default)]
        bottom: bool, // only for the library: bottom instead of top
        #[serde(default)]
        index: Option<usize>, // where in the zone (e.g. reordering the hand); None = on top / at the end
        #[serde(default)]
        x: Option<f32>, // only for the battlefield: where it was dropped
        #[serde(default)]
        y: Option<f32>,
    },
    Tap { id: u32 },      // tap or untap, battlefield only
    Flip { id: u32 },     // show the other face of a double-faced card
    FaceDown { id: u32 }, // turn face down or face up, battlefield and exile
    Counter { id: u32, delta: i32 },
    Clone { id: u32 },            // a token copy of a card, onto the battlefield
    CreateToken { name: String }, // looked up on Scryfall by the server, then added with Table::add_token
    Adjust { target: Side, counter: PlayerCounter, delta: i32 }, // life, poison, commander damage
    Undo,
    Redo,
}

// A player and their zones.
#[derive(Clone)]
pub struct Player {
    pub name: String,
    pub life: i32, // i32, not u32: life can go below zero
    pub poison: i32,
    pub commander_damage: i32,
    pub mulligans: u32,         // since the game started: with the London rule, put that many on the bottom
    pub library: Vec<GameCard>, // the TOP of the library is the END of the Vec (draw with pop())
    pub hand: Vec<GameCard>,
    pub battlefield: Vec<GameCard>, // the last one is drawn on top of the others
    pub graveyard: Vec<GameCard>,
    pub exile: Vec<GameCard>,
    pub command: Vec<GameCard>,
}

impl Player {
    pub fn shuffle_deck(name: &str, deck: Vec<Card>) -> Player {
        let mut library: Vec<GameCard> = deck
            .into_iter()
            .enumerate()
            .map(|(i, card)| GameCard::new(i as u32, Rc::new(card)))
            .collect();
        library.shuffle(&mut rand::rng()); // system random generator; &mut because each draw changes its state

        Player {
            name: name.to_string(),
            life: STARTING_LIFE,
            poison: 0,
            commander_damage: 0,
            mulligans: 0,
            library,
            hand: Vec::new(),
            battlefield: Vec::new(),
            graveyard: Vec::new(),
            exile: Vec::new(),
            command: Vec::new(),
        }
    }

    // Moves n cards from the top of the library to the hand; stops early if the library runs out
    pub fn draw(&mut self, n: usize) {
        for _ in 0..n {
            match self.library.pop() {
                Some(card) => self.hand.push(card),
                None => break,
            }
        }
    }

    // Commanders start in the command zone
    pub fn add_commanders(&mut self, cards: Vec<Card>) {
        for card in cards {
            let mut card = GameCard::new(self.next_id(), Rc::new(card));
            card.commander = true;
            self.command.push(card);
        }
    }

    // Every card of this player, zone by zone
    pub fn cards(&self) -> impl Iterator<Item = &GameCard> {
        ZONES.into_iter().flat_map(|zone| self.zone(zone))
    }

    pub fn zone(&self, zone: Zone) -> &Vec<GameCard> {
        match zone {
            Zone::Library => &self.library,
            Zone::Hand => &self.hand,
            Zone::Battlefield => &self.battlefield,
            Zone::Graveyard => &self.graveyard,
            Zone::Exile => &self.exile,
            Zone::Command => &self.command,
        }
    }

    fn zone_mut(&mut self, zone: Zone) -> &mut Vec<GameCard> {
        match zone {
            Zone::Library => &mut self.library,
            Zone::Hand => &mut self.hand,
            Zone::Battlefield => &mut self.battlefield,
            Zone::Graveyard => &mut self.graveyard,
            Zone::Exile => &mut self.exile,
            Zone::Command => &mut self.command,
        }
    }

    // An id no card of this player has yet
    fn next_id(&self) -> u32 {
        self.cards().map(|c| c.id + 1).max().unwrap_or(0)
    }

    // Where a card is: its zone and its index in that zone
    fn locate(&self, id: u32) -> Option<(Zone, usize)> {
        ZONES.into_iter().find_map(|zone| {
            let index = self.zone(zone).iter().position(|c| c.id == id)?;
            Some((zone, index))
        })
    }

    // The card with this id, if it is in one of the given zones
    fn card_in(&mut self, zones: &[Zone], id: u32) -> Option<&mut GameCard> {
        let (zone, index) = self.locate(id).filter(|(zone, _)| zones.contains(zone))?;
        Some(&mut self.zone_mut(zone)[index])
    }

    fn add_token(&mut self, card: Rc<Card>) {
        let mut token = GameCard::new(self.next_id(), card);
        token.token = true;
        (token.x, token.y) = default_spot(self.battlefield.len());
        self.battlefield.push(token);
    }

    fn move_card(&mut self, id: u32, to: Zone, bottom: bool, index: Option<usize>, x: Option<f32>, y: Option<f32>) -> bool {
        let Some((from, old_index)) = self.locate(id) else {
            return false;
        };
        let mut card = self.zone_mut(from).remove(old_index);
        if card.token && to != Zone::Battlefield {
            return true; // a token leaving the battlefield stops existing
        }

        // moving around the battlefield keeps tapped/counters, any other move starts fresh
        if !(from == Zone::Battlefield && to == Zone::Battlefield) {
            card.reset();
        }
        if card.commander && from == Zone::Command && to == Zone::Battlefield {
            card.casts += 1; // cast from the command zone: the next cast costs 2 more
        }

        if to == Zone::Battlefield {
            let (spot_x, spot_y) = default_spot(self.battlefield.len()); // no drop point, e.g. moved from a menu
            card.x = x.unwrap_or(spot_x).clamp(0.0, 95.0);
            card.y = y.unwrap_or(spot_y).clamp(0.0, 95.0);
        }

        let zone = self.zone_mut(to);
        if to == Zone::Library && bottom {
            zone.insert(0, card);
        } else if let Some(mut index) = index {
            // the index counts the card itself too: moving it right within its zone, its old place is gone
            if from == to && old_index < index {
                index -= 1;
            }
            zone.insert(index.min(zone.len()), card);
        } else {
            zone.push(card);
        }
        true
    }

    fn mulligan(&mut self) {
        let hand = std::mem::take(&mut self.hand);
        self.library.extend(hand.into_iter().map(|mut card| {
            card.reset();
            card
        }));
        self.library.shuffle(&mut rand::rng());
        self.draw(HAND_SIZE);
        self.mulligans += 1;
    }

    fn mill(&mut self, count: usize) -> bool {
        let count = count.min(self.library.len());
        let at = self.library.len() - count;
        let milled = self.library.split_off(at); // the top `count` cards
        self.graveyard.extend(milled.into_iter().rev()); // the top card is milled first
        count > 0
    }

    // false if nothing was tapped
    fn untap_all(&mut self) -> bool {
        let any = self.battlefield.iter().any(|c| c.tapped);
        for card in &mut self.battlefield {
            card.tapped = false;
        }
        any
    }

    // Every card back where the game starts: commanders in the command zone, the rest shuffled
    // into the library (tokens are gone), then a new opening hand
    fn restart(&mut self) {
        let mut cards = Vec::new();
        for zone in ZONES {
            cards.append(self.zone_mut(zone));
        }
        for mut card in cards.into_iter().filter(|c| !c.token) {
            card.reset();
            card.casts = 0;
            if card.commander {
                self.command.push(card);
            } else {
                self.library.push(card);
            }
        }
        self.life = STARTING_LIFE;
        self.poison = 0;
        self.commander_damage = 0;
        self.mulligans = 0;
        self.library.shuffle(&mut rand::rng());
        self.draw(HAND_SIZE);
    }

    // The actions that only touch this player's own cards; false if nothing changed
    fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Draw => {
                let before = self.hand.len();
                self.draw(1);
                self.hand.len() > before
            }
            Action::Shuffle => {
                self.library.shuffle(&mut rand::rng());
                true
            }
            Action::Mulligan => {
                self.mulligan();
                true
            }
            Action::UntapAll => self.untap_all(),
            Action::Mill { count } => self.mill(count),
            Action::Move { id, to, bottom, index, x, y } => self.move_card(id, to, bottom, index, x, y),
            Action::Tap { id } => self.card_in(&[Zone::Battlefield], id).map(|c| c.tapped = !c.tapped).is_some(),
            Action::Flip { id } => match self.card_in(&ZONES, id) {
                Some(card) if card.card.image_url(true).is_some() => {
                    card.flipped = !card.flipped;
                    true
                }
                _ => false, // unknown, or not a double-faced card
            },
            Action::FaceDown { id } => self
                .card_in(&[Zone::Battlefield, Zone::Exile], id)
                .map(|c| c.face_down = !c.face_down)
                .is_some(),
            Action::Counter { id, delta } => self
                .card_in(&[Zone::Battlefield], id)
                .map(|c| c.counters = c.counters.saturating_add(delta))
                .is_some(),
            Action::Clone { id } => match self.locate(id) {
                Some((zone, index)) => {
                    let card = Rc::clone(&self.zone(zone)[index].card);
                    self.add_token(card);
                    true
                }
                None => false,
            },
            _ => false, // the others involve the whole game: see Game::apply
        }
    }
}

// Next spot of an 8-column grid on the battlefield, below the zone label
fn default_spot(n: usize) -> (f32, f32) {
    ((n % 8) as f32 * 11.0 + 1.0, ((n / 8) % 3) as f32 * 28.0 + 8.0)
}

// The whole game at one moment: cloning it is how undo remembers the past
#[derive(Clone)]
pub struct Game {
    pub player: Player,
    pub enemy: Player,
    pub turn: u32,        // goes up when the player's turn starts again
    pub active: Side,     // whose turn it is
    pub log: Vec<String>, // dice and coin results, newest last
}

impl Game {
    pub fn new(player: Player, enemy: Player) -> Game {
        Game { player, enemy, turn: 1, active: Side::Player, log: Vec::new() }
    }

    fn side_mut(&mut self, side: Side) -> &mut Player {
        match side {
            Side::Player => &mut self.player,
            Side::Enemy => &mut self.enemy,
        }
    }

    // Applies one action made by `side`; false if it changed nothing (e.g. unknown card)
    fn apply(&mut self, side: Side, action: Action) -> bool {
        match action {
            Action::NextTurn => {
                if side != self.active {
                    return false; // only the side whose turn it is can end it
                }
                self.active = side.other();
                if self.active == Side::Player {
                    self.turn += 1;
                }
                let next = self.side_mut(self.active);
                next.untap_all();
                next.draw(1);
                true
            }
            Action::Restart => {
                self.player.restart();
                self.enemy.restart();
                self.turn = 1;
                self.active = Side::Player;
                self.log.clear();
                true
            }
            Action::Roll { sides } => {
                if !(2..=1000).contains(&sides) {
                    return false;
                }
                let n = rand::random_range(1..=sides);
                let who = if side == Side::Player { "You" } else { "Enemy" };
                let text = match (sides, n) {
                    (2, 1) => format!("{who}: coin, heads"),
                    (2, _) => format!("{who}: coin, tails"),
                    _ => format!("{who}: d{sides}, {n}"),
                };
                self.log.push(text);
                if self.log.len() > MAX_LOG {
                    self.log.remove(0);
                }
                true
            }
            Action::Adjust { target, counter, delta } => {
                let who = self.side_mut(target);
                let value = match counter {
                    PlayerCounter::Life => &mut who.life,
                    PlayerCounter::Poison => &mut who.poison,
                    PlayerCounter::CommanderDamage => &mut who.commander_damage,
                };
                *value = value.saturating_add(delta); // a huge delta can't overflow and crash the server
                true
            }
            // handled by Table (history) and by the server (Scryfall lookup)
            Action::Undo | Action::Redo | Action::CreateToken { .. } => false,
            action => self.side_mut(side).apply(action),
        }
    }
}

// The game plus its history, for undo and redo
pub struct Table {
    pub game: Game,
    past: Vec<Game>,
    future: Vec<Game>, // steps undone, until a new action is made
}

impl Table {
    pub fn new(game: Game) -> Table {
        Table { game, past: Vec::new(), future: Vec::new() }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    // An action by `side`, remembered as one undo step
    pub fn apply(&mut self, side: Side, action: Action) {
        match action {
            Action::Undo => {
                if let Some(previous) = self.past.pop() {
                    let current = std::mem::replace(&mut self.game, previous);
                    self.future.push(current);
                }
            }
            Action::Redo => {
                if let Some(next) = self.future.pop() {
                    let current = std::mem::replace(&mut self.game, next);
                    self.past.push(current);
                }
            }
            action => self.change(|game| game.apply(side, action)),
        }
    }

    // An action that joins the previous undo step instead of making its own: the opponent's
    // whole turn is undone together with the "Next Turn" that started it
    pub fn apply_untracked(&mut self, side: Side, action: Action) {
        if !matches!(action, Action::Undo | Action::Redo) && self.game.apply(side, action) {
            self.future.clear();
        }
    }

    // A token found by the server (Action::CreateToken), onto the battlefield of `side`
    pub fn add_token(&mut self, side: Side, card: Card) {
        self.change(|game| {
            game.side_mut(side).add_token(Rc::new(card));
            true
        });
    }

    // Runs a change and, if it changed something, remembers the game before it for undo
    fn change(&mut self, f: impl FnOnce(&mut Game) -> bool) {
        let before = self.game.clone();
        if f(&mut self.game) {
            self.past.push(before);
            if self.past.len() > MAX_UNDO {
                self.past.remove(0);
            }
            self.future.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{CardFace, ImageUris};

    const P: Side = Side::Player;
    const E: Side = Side::Enemy;

    fn table(cards: usize) -> Table {
        let mut player = Player::shuffle_deck("Test", vec![Card::default(); cards]);
        player.draw(HAND_SIZE);
        let mut enemy = Player::shuffle_deck("Enemy", vec![Card::default(); cards]);
        enemy.draw(HAND_SIZE);
        Table::new(Game::new(player, enemy))
    }

    fn mv(id: u32, to: Zone) -> Action {
        Action::Move { id, to, bottom: false, index: None, x: None, y: None }
    }

    fn total(p: &Player) -> usize {
        p.cards().count()
    }

    #[test]
    fn draw_moves_cards_from_library_to_hand() {
        let mut player = Player::shuffle_deck("Test", vec![Card::default(); 10]);

        player.draw(7);
        assert_eq!((player.hand.len(), player.library.len()), (7, 3));

        player.draw(5); // only 3 left: draws those and stops
        assert_eq!((player.hand.len(), player.library.len()), (10, 0));
    }

    #[test]
    fn move_tap_and_leave_battlefield() {
        let mut t = table(20);
        let id = t.game.player.hand[0].id;

        t.apply(P, Action::Move { id, to: Zone::Battlefield, bottom: false, index: None, x: Some(50.0), y: Some(200.0) });
        t.apply(P, Action::Tap { id });
        t.apply(P, Action::Counter { id, delta: 2 });
        let card = &t.game.player.battlefield[0];
        assert!(card.tapped && card.counters == 2);
        assert_eq!((card.x, card.y), (50.0, 95.0)); // y clamped inside the battlefield

        // moving on the battlefield keeps its state, leaving it resets it
        t.apply(P, Action::Move { id, to: Zone::Battlefield, bottom: false, index: None, x: Some(10.0), y: Some(10.0) });
        assert!(t.game.player.battlefield[0].tapped);
        t.apply(P, mv(id, Zone::Graveyard));
        let card = &t.game.player.graveyard[0];
        assert!(!card.tapped && card.counters == 0);
        assert_eq!(total(&t.game.player), 20);
    }

    #[test]
    fn library_top_and_bottom() {
        let mut t = table(20);
        let a = t.game.player.hand[0].id;
        let b = t.game.player.hand[1].id;
        t.apply(P, mv(a, Zone::Library));
        t.apply(P, Action::Move { id: b, to: Zone::Library, bottom: true, index: None, x: None, y: None });
        assert_eq!(t.game.player.library.last().unwrap().id, a);
        assert_eq!(t.game.player.library[0].id, b);
    }

    #[test]
    fn tap_only_on_battlefield_and_unknown_ids_change_nothing() {
        let mut t = table(20);
        let in_hand = t.game.player.hand[0].id;
        t.apply(P, Action::Tap { id: in_hand });
        t.apply(P, mv(999, Zone::Exile));
        t.apply(P, Action::UntapAll); // nothing tapped
        assert!(!t.game.player.hand[0].tapped);
        assert!(!t.can_undo()); // nothing happened, so nothing to undo
    }

    #[test]
    fn turns_alternate_and_untap_the_side_that_starts() {
        let mut t = table(20);
        let mine = t.game.player.hand[0].id;
        let theirs = t.game.enemy.hand[0].id;
        t.apply(P, mv(mine, Zone::Battlefield));
        t.apply(P, Action::Tap { id: mine });
        t.apply(E, Action::NextTurn); // not the enemy's turn: ignored
        assert_eq!(t.game.active, P);

        t.apply(P, Action::NextTurn);
        assert_eq!((t.game.active, t.game.turn, t.game.enemy.hand.len()), (E, 1, 8));
        assert!(t.game.player.battlefield[0].tapped); // only the side starting its turn untaps
        t.apply(E, mv(theirs, Zone::Battlefield));
        assert_eq!(t.game.enemy.battlefield[0].id, theirs);
        assert_eq!(t.game.player.battlefield.len(), 1); // the ids overlap, but each side moves its own cards

        t.apply(E, Action::NextTurn);
        assert_eq!((t.game.active, t.game.turn, t.game.player.hand.len()), (P, 2, 7)); // 7 - 1 played + 1 drawn
        assert!(!t.game.player.battlefield[0].tapped);
    }

    #[test]
    fn the_opponents_turn_is_one_undo_step() {
        let mut t = table(20);
        t.apply(P, Action::NextTurn);
        t.apply_untracked(E, mv(t.game.enemy.hand[0].id, Zone::Battlefield));
        t.apply_untracked(E, Action::NextTurn);
        assert_eq!((t.game.active, t.game.turn), (P, 2));

        t.apply(P, Action::Undo); // back to before the player's Next Turn
        assert_eq!((t.game.active, t.game.turn, t.game.enemy.battlefield.len()), (P, 1, 0));
        assert!(!t.can_undo());
    }

    #[test]
    fn mulligan_draws_a_new_seven() {
        let mut t = table(99);
        let id = t.game.player.hand[0].id;
        t.apply(P, mv(id, Zone::Graveyard));
        t.apply(P, Action::Mulligan);
        t.apply(P, Action::Mulligan);
        let p = &t.game.player;
        assert_eq!((p.hand.len(), p.library.len(), p.mulligans), (7, 91, 2)); // the graveyard card stays there
        assert_eq!(total(p), 99);
    }

    #[test]
    fn undo_and_redo() {
        let mut t = table(20);
        t.apply(P, Action::Adjust { target: E, counter: PlayerCounter::Life, delta: -3 });
        t.apply(P, Action::Draw);
        t.apply(P, Action::Undo);
        assert_eq!(t.game.player.hand.len(), 7);
        t.apply(P, Action::Undo);
        assert_eq!(t.game.enemy.life, 40);
        t.apply(P, Action::Redo);
        assert_eq!(t.game.enemy.life, 37);

        // a new action forgets the steps that were undone
        t.apply(P, Action::Shuffle);
        assert!(!t.can_redo());
    }

    #[test]
    fn player_counters() {
        let mut t = table(20);
        t.apply(P, Action::Adjust { target: P, counter: PlayerCounter::Poison, delta: 3 });
        t.apply(P, Action::Adjust { target: P, counter: PlayerCounter::CommanderDamage, delta: 7 });
        t.apply(P, Action::Adjust { target: E, counter: PlayerCounter::Life, delta: i32::MAX });
        t.apply(P, Action::Adjust { target: E, counter: PlayerCounter::Life, delta: 1 }); // saturates, no crash
        assert_eq!((t.game.player.poison, t.game.player.commander_damage, t.game.enemy.life), (3, 7, i32::MAX));
    }

    #[test]
    fn flip_only_double_faced_cards() {
        let face = |url: &str| CardFace { image_uris: Some(ImageUris { normal: url.to_string() }) };
        let dfc = Card { card_faces: vec![face("front"), face("back")], ..Card::default() };
        let mut player = Player::shuffle_deck("Test", vec![dfc, Card::default()]);
        player.draw(2);
        let mut t = Table::new(Game::new(player, Player::shuffle_deck("Enemy", Vec::new())));

        for id in [0, 1] {
            t.apply(P, Action::Flip { id });
        }
        let flipped: Vec<bool> = [0, 1].iter().map(|&id| t.game.player.card_in(&ZONES, id).unwrap().flipped).collect();
        assert_eq!(flipped, [true, false]);
    }

    #[test]
    fn face_down_only_on_battlefield_and_exile() {
        let mut t = table(20);
        let id = t.game.player.hand[0].id;
        t.apply(P, Action::FaceDown { id }); // in hand: no
        assert!(!t.can_undo());
        t.apply(P, mv(id, Zone::Battlefield));
        t.apply(P, Action::FaceDown { id });
        assert!(t.game.player.battlefield[0].face_down);
        t.apply(P, mv(id, Zone::Graveyard)); // changing zone turns it face up
        assert!(!t.game.player.graveyard[0].face_down);
    }

    #[test]
    fn commander_tax_counts_casts_from_the_command_zone() {
        let mut player = Player::shuffle_deck("Test", vec![Card::default(); 20]);
        player.add_commanders(vec![Card::default()]);
        let mut t = Table::new(Game::new(player, Player::shuffle_deck("Enemy", Vec::new())));
        let commander = t.game.player.command[0].id;

        for _ in 0..2 {
            t.apply(P, mv(commander, Zone::Battlefield)); // cast
            t.apply(P, mv(commander, Zone::Command)); // dies, back to the command zone
        }
        t.apply(P, mv(commander, Zone::Hand));
        t.apply(P, mv(commander, Zone::Battlefield)); // from the hand: no tax
        assert_eq!(t.game.player.battlefield[0].casts, 2);
    }

    #[test]
    fn actions_from_json() {
        let action: Action = serde_json::from_str(r#"{"type": "move", "id": 3, "to": "library", "bottom": true}"#).unwrap();
        assert!(matches!(action, Action::Move { id: 3, to: Zone::Library, bottom: true, index: None, x: None, y: None }));
        let action: Action = serde_json::from_str(r#"{"type": "next_turn"}"#).unwrap();
        assert!(matches!(action, Action::NextTurn));
        let action: Action = serde_json::from_str(r#"{"type": "adjust", "target": "enemy", "counter": "commander_damage", "delta": 2}"#).unwrap();
        assert!(matches!(action, Action::Adjust { target: Side::Enemy, counter: PlayerCounter::CommanderDamage, delta: 2 }));
        assert!(serde_json::from_str::<Action>(r#"{"type": "explode"}"#).is_err());
    }

    #[test]
    fn reorder_within_the_hand() {
        let mut t = table(20);
        let ids: Vec<u32> = t.game.player.hand.iter().map(|c| c.id).collect();
        // first card dropped between the 3rd and 4th: index 3 counts the card itself
        t.apply(P, Action::Move { id: ids[0], to: Zone::Hand, bottom: false, index: Some(3), x: None, y: None });
        let now: Vec<u32> = t.game.player.hand.iter().map(|c| c.id).collect();
        assert_eq!(&now[..3], &[ids[1], ids[2], ids[0]]);
        // last card to the front
        t.apply(P, Action::Move { id: ids[6], to: Zone::Hand, bottom: false, index: Some(0), x: None, y: None });
        assert_eq!(t.game.player.hand[0].id, ids[6]);
    }

    #[test]
    fn tokens_vanish_off_the_battlefield() {
        let mut t = table(20);
        let original = t.game.player.hand[0].id;
        t.apply(P, Action::Clone { id: original });
        t.add_token(P, Card::default());
        let tokens: Vec<u32> = t.game.player.battlefield.iter().map(|c| c.id).collect();
        assert_eq!(tokens.len(), 2);
        assert!(tokens.iter().all(|&id| id >= 20)); // new ids, never an existing card's
        assert!(t.game.player.battlefield.iter().all(|c| c.token));

        t.apply(P, mv(tokens[0], Zone::Graveyard));
        assert_eq!((t.game.player.battlefield.len(), t.game.player.graveyard.len()), (1, 0));
        assert_eq!(total(&t.game.player), 21);
    }

    #[test]
    fn mill_and_roll() {
        let mut t = table(20);
        let top = t.game.player.library.last().unwrap().id;
        t.apply(P, Action::Mill { count: 3 });
        assert_eq!((t.game.player.library.len(), t.game.player.graveyard.len()), (10, 3));
        assert_eq!(t.game.player.graveyard[0].id, top); // milled first, so at the bottom of the graveyard
        t.apply(P, Action::Mill { count: 50 }); // more than there is: mills what's left
        assert_eq!(t.game.player.library.len(), 0);
        t.apply(P, Action::Mill { count: 1 }); // empty library: nothing happens
        assert_eq!(t.game.player.graveyard.len(), 13);

        for _ in 0..30 {
            t.apply(P, Action::Roll { sides: 6 });
        }
        t.apply(P, Action::Roll { sides: 2 });
        t.apply(P, Action::Roll { sides: 1 }); // not a die: ignored
        assert_eq!(t.game.log.len(), 31);
        assert!(t.game.log[..30].iter().all(|r| (1..=6).any(|n| *r == format!("You: d6, {n}"))));
        assert!(t.game.log[30].starts_with("You: coin, "));
    }

    #[test]
    fn restart_puts_everything_back() {
        let mut player = Player::shuffle_deck("Test", vec![Card::default(); 20]);
        player.add_commanders(vec![Card::default()]);
        player.draw(HAND_SIZE);
        let mut t = Table::new(Game::new(player, Player::shuffle_deck("Enemy", Vec::new())));
        let commander = t.game.player.command[0].id;
        assert_eq!(commander, 20);

        t.apply(P, mv(commander, Zone::Battlefield));
        t.apply(P, Action::Clone { id: commander });
        t.apply(P, Action::Mill { count: 4 });
        t.apply(P, Action::Mulligan);
        t.apply(P, Action::Adjust { target: P, counter: PlayerCounter::Poison, delta: 4 });
        t.apply(P, Action::NextTurn);
        t.apply(P, Action::Roll { sides: 20 });
        t.apply(P, Action::Restart);

        let p = &t.game.player;
        assert_eq!((p.hand.len(), p.library.len(), p.command.len(), total(p)), (7, 13, 1, 21)); // token gone
        assert_eq!((p.life, p.poison, p.mulligans, t.game.turn, t.game.active, t.game.log.len()), (40, 0, 0, 1, P, 0));
        assert!(p.command[0].commander && p.command[0].casts == 0);
        t.apply(P, Action::Undo); // restarting can be undone too
        assert_eq!(t.game.active, E);
    }
}
