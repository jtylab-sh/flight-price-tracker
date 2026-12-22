use super::message::{Message, Texts};

pub struct It;

const TEST_BODY: &str =
    "Flight Price Tracker ti raggiunge qui. I nuovi prezzi minimi arriveranno allo stesso modo.";

/// `direct` agrees with the leg: "andata diretta", "ritorno diretto".
fn stops(count: u8, direct: &str) -> String {
    match count {
        0 => direct.to_owned(),
        1 => "con 1 scalo".to_owned(),
        _ => format!("con {count} scali"),
    }
}

impl Texts for It {
    fn first_price_title(&self, trip: &str, price: &str) -> String {
        format!("Monitoraggio avviato per {trip}: {price}")
    }

    fn new_low_title(&self, trip: &str, price: &str) -> String {
        format!("Nuovo prezzo minimo per {trip}: {price}")
    }

    fn best_so_far(&self, price: &str) -> String {
        format!("Miglior prezzo finora: {price}")
    }

    fn lower_than_before(&self, price: &str, difference: &str, previous: &str) -> String {
        format!("{price}, {difference} in meno del minimo precedente di {previous}")
    }

    fn route(&self, origin: &str, destination: &str) -> String {
        format!("Da {origin} a {destination}")
    }

    fn dates(&self, departure: &str, back: &str) -> String {
        format!("Andata: {departure}\nRitorno: {back}")
    }

    fn airline(&self, code: &str) -> String {
        format!("Compagnia {code}")
    }

    fn stops(&self, out: Option<u8>, back: Option<u8>) -> Option<String> {
        if (out, back) == (Some(0), Some(0)) {
            return Some("voli diretti".to_owned());
        }
        let out = out.map(|count| format!("andata {}", stops(count, "diretta")));
        let back = back.map(|count| format!("ritorno {}", stops(count, "diretto")));
        match (out, back) {
            (Some(out), Some(back)) => Some(format!("{out}, {back}")),
            (one, other) => one.or(other),
        }
    }

    fn trip_link(&self, link: &str) -> String {
        format!("Viaggio: {link}")
    }

    fn booking_link(&self, link: &str) -> String {
        format!("Prenota: {link}")
    }

    fn party(&self, per_person: &str, total: &str, passengers: u8) -> String {
        format!("{per_person} a persona, circa {total} per {passengers} passeggeri")
    }

    fn test(&self) -> Message {
        Message {
            title: "Notifica di prova".to_owned(),
            body: TEST_BODY.to_owned(),
        }
    }
}
