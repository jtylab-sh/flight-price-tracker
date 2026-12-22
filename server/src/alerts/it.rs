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

    fn way_back(&self, origin: &str, destination: &str) -> String {
        format!("ritorno da {origin} a {destination}")
    }

    fn dates(&self, departure: &str, back: Option<&str>) -> String {
        match back {
            Some(back) => format!("Andata: {departure}\nRitorno: {back}"),
            None => format!("Andata: {departure}"),
        }
    }

    fn separate_tickets(&self, out: &str, back: &str) -> String {
        format!("Due biglietti separati: {out} l'andata, {back} il ritorno")
    }

    fn airlines(&self, out: &str, back: &str) -> String {
        format!("{out} all'andata, {back} al ritorno")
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

    fn booking_links(&self, out: &str, back: &str) -> String {
        format!("Prenota l'andata: {out}\nPrenota il ritorno: {back}")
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

    fn digest_title(&self) -> String {
        "I tuoi viaggi questa settimana".to_owned()
    }

    fn per_person(&self, price: &str) -> String {
        format!("{price} a persona")
    }

    fn best_now(&self, price: &str, departure: &str, back: Option<&str>) -> String {
        match back {
            Some(back) => format!("Miglior prezzo ora: {price}, dal {departure} al {back}"),
            None => format!("Miglior prezzo ora: {price}, il {departure}"),
        }
    }

    fn two_tickets(&self) -> String {
        "due biglietti separati".to_owned()
    }

    fn lower_than_week_ago(&self, difference: &str) -> String {
        format!("{difference} in meno rispetto a una settimana fa")
    }

    fn higher_than_week_ago(&self, difference: &str) -> String {
        format!("{difference} in più rispetto a una settimana fa")
    }

    fn same_as_week_ago(&self) -> String {
        "Uguale a una settimana fa".to_owned()
    }

    fn new_this_week(&self) -> String {
        "Nuovo questa settimana".to_owned()
    }

    fn lowest_so_far(&self, price: &str) -> String {
        format!("Minimo finora: {price}")
    }

    fn no_price_yet(&self) -> String {
        "Ancora nessun prezzo".to_owned()
    }

    fn no_current_price(&self) -> String {
        "Nessun prezzo attuale: le date trovate sono passate".to_owned()
    }
}
