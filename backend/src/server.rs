// HTTP API on 127.0.0.1:1514: the page comes from the Python server on 1515, the data from here.
//   GET  /state                          -> the game as the player sees it (see `state` below)
//   POST /action  {"type": "draw"} ...   -> applies a game::Action for the player, answers with the new state
//                 ({"type": "create_token", "name": "Treasure"} looks the token up on Scryfall first)
// A body that isn't a valid action gets 400 and changes nothing.
// When an action passes the turn, the enemy plays its turn (opponent.rs) before the answer is sent.

use crate::game::{Action, GameCard, Player, Side, Table};
use crate::{opponent, request};

// Serves requests forever: takes ownership of the table, the server is now the only one changing it
pub fn run(mut table: Table) {
    let server = tiny_http::Server::http("127.0.0.1:1514").unwrap();
    for mut request in server.incoming_requests() {
        let url = request.url().to_string();
        let is_post = *request.method() == tiny_http::Method::Post;

        let response = match (url.as_str(), is_post) {
            ("/state", false) => json_response(&table),
            ("/action", true) => {
                let mut body = String::new();
                let _ = request.as_reader().read_to_string(&mut body);
                match serde_json::from_str::<Action>(&body) {
                    // tokens come from Scryfall: looked up here, so the game itself stays offline and testable
                    Ok(Action::CreateToken { name }) => {
                        let name = name.trim();
                        let valid = !name.is_empty() && name.len() <= 100;
                        match valid.then(|| request::find_token(name)).flatten() {
                            Some(card) => {
                                table.add_token(Side::Player, card);
                                json_response(&table)
                            }
                            None => error(&format!("No token called \"{name}\" on Scryfall")),
                        }
                    }
                    Ok(action) => {
                        table.apply(Side::Player, action);
                        if table.game.active == Side::Enemy {
                            opponent::play_turn(&mut table);
                            // an AI that forgets to end its turn must not lock the player out
                            table.apply_untracked(Side::Enemy, Action::NextTurn);
                        }
                        json_response(&table)
                    }
                    Err(e) => error(&format!("bad action: {e}")),
                }
            }
            _ => tiny_http::Response::from_string("not found").with_status_code(404),
        };

        request.respond(response).unwrap();
    }
}

fn json_response(table: &Table) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let response = tiny_http::Response::from_string(state(table).to_string())
        .with_header(header("Content-Type", "application/json"));
    cors(response)
}

// 400 with a message the page can show
fn error(message: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    cors(tiny_http::Response::from_string(message).with_status_code(400))
}

// CORS: lets the page on another port (1515) read the response
fn cors<R: std::io::Read>(response: tiny_http::Response<R>) -> tiny_http::Response<R> {
    response.with_header(header("Access-Control-Allow-Origin", "http://127.0.0.1:1515"))
}

// What the page may see: all the player's own cards, of the enemy only what is public
// (no hand or library contents, no face-down cards)
fn state(table: &Table) -> serde_json::Value {
    let game = &table.game;
    let enemy = &game.enemy;
    let cards = |zone: &[GameCard]| zone.iter().map(|c| card_json(c, true)).collect::<Vec<_>>();
    serde_json::json!({
        "turn": game.turn,
        "active": if game.active == Side::Player { "player" } else { "enemy" },
        "log": game.log,
        "canUndo": table.can_undo(),
        "canRedo": table.can_redo(),
        "player": player_json(&game.player),
        "enemy": {
            "life": enemy.life,
            "poison": enemy.poison,
            "commanderDamage": enemy.commander_damage,
            "hand": enemy.hand.len(),
            "library": enemy.library.len(),
            "battlefield": cards(&enemy.battlefield),
            "graveyard": cards(&enemy.graveyard),
            "exile": cards(&enemy.exile),
            "command": cards(&enemy.command),
        },
    })
}

fn player_json(p: &Player) -> serde_json::Value {
    let cards = |zone: &[GameCard]| zone.iter().map(|c| card_json(c, false)).collect::<Vec<_>>();
    let mut library = cards(&p.library);
    library.reverse(); // the page gets the library top first

    // tokens the deck's cards can make (Scryfall's related cards), as suggestions for the token box
    let mut tokens: Vec<&str> = p
        .cards()
        .flat_map(|c| &c.card.all_parts)
        .filter(|part| part.component == "token")
        .map(|part| part.name.as_str())
        .collect();
    tokens.sort_unstable();
    tokens.dedup();

    serde_json::json!({
        "life": p.life,
        "poison": p.poison,
        "commanderDamage": p.commander_damage,
        "mulligans": p.mulligans,
        "tokens": tokens,
        "library": library,
        "hand": cards(&p.hand),
        "battlefield": cards(&p.battlefield),
        "graveyard": cards(&p.graveyard),
        "exile": cards(&p.exile),
        "command": cards(&p.command),
    })
}

// hide_face_down: for the other side's cards, a face-down card shows nothing of itself
fn card_json(c: &GameCard, hide_face_down: bool) -> serde_json::Value {
    let hidden = hide_face_down && c.face_down;
    serde_json::json!({
        "id": c.id,
        "name": if hidden { "Face-down card" } else { c.card.name.as_str() },
        "type": if hidden { "" } else { c.card.type_line.as_str() },
        "image": if hidden { None } else { c.card.image_url(c.flipped) },
        "canFlip": !hidden && c.card.image_url(true).is_some(),
        "faceDown": c.face_down,
        "tapped": c.tapped,
        "counters": c.counters,
        "token": c.token,
        "commander": c.commander,
        "tax": if c.commander { c.casts * 2 } else { 0 },
        "x": c.x,
        "y": c.y,
    })
}

fn header(name: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}
