use serde::Deserialize;

// Una carta come la descrive Scryfall.
// #[derive(Deserialize)] fa scrivere a serde il codice che riempie la struct dal JSON:
// ogni campo si chiama come la chiave JSON, le chiavi che non elenchiamo vengono ignorate.
// Clone serve per creare più copie della stessa carta, Debug per stamparla con {:?}.
#[derive(Deserialize, Clone, Debug)]
pub struct Card {
    pub name: String,             // "Arcane Signet"
    pub set: String,              // "fic" (Scryfall lo scrive in minuscolo)
    pub collector_number: String, // "332"
    pub type_line: String,        // "Artifact"
    pub cmc: f64,                 // 2.0 = costo di mana totale (f64 perché esistono carte da 0.5)

    // #[serde(default)]: se la chiave manca nel JSON usa il valore vuoto ("" o lista vuota).
    // Succede con le carte a due facce, che tengono questi dati dentro "card_faces".
    #[serde(default)]
    pub mana_cost: String,        // "{2}"
    #[serde(default)]
    pub oracle_text: String,      // testo delle regole
    #[serde(default)]
    pub colors: Vec<String>,      // ["U", "B"], vuota per le carte incolori

    // Option: solo le creature hanno forza e costituzione, per le altre carte vale None.
    pub power: Option<String>,    // "3" (String perché esistono valori come "*")
    pub toughness: Option<String>,
}
