use time::macros::date;

use super::super::{
    AlertKind,
    message::{self, Alert, Message},
};
use crate::{auth::Locale, money::Currency};

/// A new low on a named trip, with every detail and both links: only the
/// trip link is sent.
fn new_low() -> Alert {
    Alert {
        kind: AlertKind::NewLow,
        trip_name: Some("Madeira".to_owned()),
        origins: vec!["MXP".to_owned(), "LIN".to_owned()],
        destinations: vec!["FNC".to_owned()],
        price: 12_000,
        previous: Some(14_250),
        currency: Currency::Eur,
        origin: "MXP".to_owned(),
        destination: "FNC".to_owned(),
        departure_date: date!(2027 - 01 - 23),
        return_date: Some(date!(2027 - 01 - 30)),
        return_origin: Some("FNC".to_owned()),
        return_destination: Some("MXP".to_owned()),
        airline: Some("W4".to_owned()),
        return_airline: None,
        stops_out: Some(0),
        stops_back: Some(1),
        trip_link: Some("https://flights.example.com/trips/7".to_owned()),
        booking_url: Some("https://www.aviasales.com/search/MXP2301FNC30011".to_owned()),
        return_price: None,
        return_booking_url: None,
        passengers: 1,
    }
}

/// The first price of an unnamed trip without `PUBLIC_URL`: the booking
/// link is the only one.
fn first_price() -> Alert {
    Alert {
        kind: AlertKind::FirstPrice,
        trip_name: None,
        previous: None,
        airline: None,
        stops_out: None,
        stops_back: None,
        trip_link: None,
        ..new_low()
    }
}

/// Out to Porto, back from Lisbon on a second ticket, without `PUBLIC_URL`.
fn open_jaw() -> Alert {
    Alert {
        destination: "OPO".to_owned(),
        return_origin: Some("LIS".to_owned()),
        return_price: Some(4_500),
        return_booking_url: Some("https://book.example/back".to_owned()),
        booking_url: Some("https://book.example/out".to_owned()),
        airline: Some("FR".to_owned()),
        return_airline: Some("U2".to_owned()),
        ..first_price()
    }
}

fn lines(parts: &[&str]) -> String {
    parts.join("\n")
}

#[test]
fn a_new_low_in_english() {
    let message = message::alert(Locale::En, &new_low());
    assert_eq!(message.title, "New lowest price for Madeira: €120");
    let body = lines(&[
        "MXP to FNC",
        "Out: Sat, Jan 23, 2027",
        "Back: Sat, Jan 30, 2027",
        "€120, €22.50 lower than the previous low of €142.50",
        "Wizz Air Malta, out direct, back 1 stop",
        "Trip: https://flights.example.com/trips/7",
    ]);
    assert_eq!(message.body, body);
}

#[test]
fn a_new_low_in_italian() {
    let message = message::alert(Locale::It, &new_low());
    let title = "Nuovo prezzo minimo per Madeira: 120\u{a0}€";
    assert_eq!(message.title, title);
    let body = lines(&[
        "Da MXP a FNC",
        "Andata: sab 23 gen 2027",
        "Ritorno: sab 30 gen 2027",
        "120\u{a0}€, 22,50\u{a0}€ in meno del minimo precedente di 142,50\u{a0}€",
        "Wizz Air Malta, andata diretta, ritorno con 1 scalo",
        "Viaggio: https://flights.example.com/trips/7",
    ]);
    assert_eq!(message.body, body);
}

#[test]
fn the_first_price_in_both_languages() {
    let en = message::alert(Locale::En, &first_price());
    assert_eq!(en.title, "Tracking started for MXP, LIN → FNC: €120");
    let body = lines(&[
        "MXP to FNC",
        "Out: Sat, Jan 23, 2027",
        "Back: Sat, Jan 30, 2027",
        "Best price so far: €120",
        "Book: https://www.aviasales.com/search/MXP2301FNC30011",
    ]);
    assert_eq!(en.body, body);

    let it = message::alert(Locale::It, &first_price());
    let title = "Monitoraggio avviato per MXP, LIN → FNC: 120\u{a0}€";
    assert_eq!(it.title, title);
    let body = lines(&[
        "Da MXP a FNC",
        "Andata: sab 23 gen 2027",
        "Ritorno: sab 30 gen 2027",
        "Miglior prezzo finora: 120\u{a0}€",
        "Prenota: https://www.aviasales.com/search/MXP2301FNC30011",
    ]);
    assert_eq!(it.body, body);
}

#[test]
fn a_one_way_has_no_way_back_and_an_open_jaw_two_tickets() {
    let one_way = Alert {
        return_date: None,
        return_origin: None,
        return_destination: None,
        ..first_price()
    };
    let body = message::alert(Locale::It, &one_way).body;
    assert_eq!(body.lines().nth(1), Some("Andata: sab 23 gen 2027"));
    assert_eq!(
        body.lines().nth(2),
        Some("Miglior prezzo finora: 120\u{a0}€")
    );

    let en = message::alert(Locale::En, &open_jaw()).body;
    let body = lines(&[
        "MXP to OPO, back from LIS to MXP",
        "Out: Sat, Jan 23, 2027",
        "Back: Sat, Jan 30, 2027",
        "Best price so far: €120",
        "Two separate tickets: €75 out, €45 back",
        "Ryanair out, easyJet back",
        "Book the way out: https://book.example/out",
        "Book the way back: https://book.example/back",
    ]);
    assert_eq!(en, body);
    let it = message::alert(Locale::It, &open_jaw()).body;
    assert!(
        it.starts_with("Da MXP a OPO, ritorno da LIS a MXP\n"),
        "{it}"
    );
    let tickets = "Due biglietti separati: 75\u{a0}€ l'andata, 45\u{a0}€ il ritorno";
    assert!(it.contains(tickets), "{it}");
    assert!(
        it.contains("\nRyanair all'andata, easyJet al ritorno\n"),
        "{it}"
    );
}

#[test]
fn stops_agree_with_each_leg() {
    let direct = Alert {
        stops_back: Some(0),
        airline: None,
        ..new_low()
    };
    let two_stops = Alert {
        stops_out: Some(2),
        stops_back: None,
        ..new_low()
    };
    let detail = |locale, alert: &Alert| {
        let body = message::alert(locale, alert).body;
        body.lines().nth(4).unwrap_or_default().to_owned()
    };
    assert_eq!(detail(Locale::En, &direct), "direct flights");
    assert_eq!(detail(Locale::It, &direct), "voli diretti");
    let english = "Wizz Air Malta, out 2 stops";
    assert_eq!(detail(Locale::En, &two_stops), english);
    let italian = "Wizz Air Malta, andata con 2 scali";
    assert_eq!(detail(Locale::It, &two_stops), italian);
}

#[test]
fn an_unknown_airline_shows_its_code() {
    let unknown = Alert {
        airline: Some("XX".to_owned()),
        ..new_low()
    };
    let detail = |locale| {
        let body = message::alert(locale, &unknown).body;
        body.lines().nth(4).unwrap_or_default().to_owned()
    };
    assert_eq!(detail(Locale::En), "Airline XX, out direct, back 1 stop");
    let italian = "Compagnia XX, andata diretta, ritorno con 1 scalo";
    assert_eq!(detail(Locale::It), italian);
}

#[test]
fn a_party_sees_the_price_per_person_and_about_the_total() {
    let party = Alert {
        passengers: 3,
        ..new_low()
    };
    let line = |locale| {
        let body = message::alert(locale, &party).body;
        body.lines().nth(4).unwrap_or_default().to_owned()
    };
    assert_eq!(
        line(Locale::En),
        "€120 per person, about €360 for 3 passengers"
    );
    let italian = "120\u{a0}€ a persona, circa 360\u{a0}€ per 3 passeggeri";
    assert_eq!(line(Locale::It), italian);
}

#[test]
fn texts_we_write_have_no_dashes() {
    let mut messages: Vec<Message> = Vec::new();
    for locale in [Locale::En, Locale::It] {
        messages.push(message::test(locale));
        messages.push(message::alert(locale, &new_low()));
        messages.push(message::alert(locale, &first_price()));
        messages.push(message::alert(locale, &open_jaw()));
    }
    for message in messages {
        let text = format!("{}\n{}", message.title, message.body);
        assert!(!text.contains(['\u{2013}', '\u{2014}']), "{text}");
    }
    assert_eq!(message::test(Locale::It).title, "Notifica di prova");
}
