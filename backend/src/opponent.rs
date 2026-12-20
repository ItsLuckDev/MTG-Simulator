// The enemy's turn: this is where the AI goes.
//
// The server calls play_turn whenever it becomes the enemy's turn (after the player's "Next Turn";
// by then NextTurn has already untapped the enemy's permanents and drawn its card).
//
// What the AI may look at, in `table.game`:
//   - its own cards and numbers: table.game.enemy (hand, library, battlefield, life...)
//   - the player's public information: table.game.player.battlefield, graveyard, exile, command,
//     life, poison... but NOT table.game.player.hand or .library, which it couldn't see in a real
//     game (and face-down cards: skip those with `face_down == true`)
// How it plays: one call per move, for example to play a land from its hand
//     table.apply_untracked(Side::Enemy, Action::Move { id, to: Zone::Battlefield, bottom: false, index: None, x: None, y: None });
// and at the end it must give the turn back:
//     table.apply_untracked(Side::Enemy, Action::NextTurn);
// apply_untracked (not apply): the whole enemy turn becomes part of the player's "Next Turn",
// so one Undo takes back both.
//
// For now there is no AI: the enemy only untaps and draws (done by NextTurn) and passes.

use crate::game::{Action, Side, Table};

pub fn play_turn(table: &mut Table) {
    table.apply_untracked(Side::Enemy, Action::NextTurn);
}
