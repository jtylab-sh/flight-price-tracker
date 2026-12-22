use super::message::{Message, Texts};

pub struct En;

const TEST_BODY: &str =
    "Flight Price Tracker can reach you here. New lowest prices will arrive the same way.";

fn stops(count: u8) -> String {
    match count {
        0 => "direct".to_owned(),
        1 => "1 stop".to_owned(),
        _ => format!("{count} stops"),
    }
}

impl Texts for En {
    fn first_price_title(&self, trip: &str, price: &str) -> String {
        format!("Tracking started for {trip}: {price}")
    }

    fn new_low_title(&self, trip: &str, price: &str) -> String {
        format!("New lowest price for {trip}: {price}")
    }

    fn best_so_far(&self, price: &str) -> String {
        format!("Best price so far: {price}")
    }

    fn lower_than_before(&self, price: &str, difference: &str, previous: &str) -> String {
        format!("{price}, {difference} lower than the previous low of {previous}")
    }

    fn route(&self, origin: &str, destination: &str) -> String {
        format!("{origin} to {destination}")
    }

    fn way_back(&self, origin: &str, destination: &str) -> String {
        format!("back from {origin} to {destination}")
    }

    fn dates(&self, departure: &str, back: Option<&str>) -> String {
        match back {
            Some(back) => format!("Out: {departure}\nBack: {back}"),
            None => format!("Out: {departure}"),
        }
    }

    fn separate_tickets(&self, out: &str, back: &str) -> String {
        format!("Two separate tickets: {out} out, {back} back")
    }

    fn airlines(&self, out: &str, back: &str) -> String {
        format!("{out} out, {back} back")
    }

    fn airline(&self, code: &str) -> String {
        format!("Airline {code}")
    }

    fn stops(&self, out: Option<u8>, back: Option<u8>) -> Option<String> {
        match (out, back) {
            (Some(0), Some(0)) => Some("direct flights".to_owned()),
            (Some(out), Some(back)) => Some(format!("out {}, back {}", stops(out), stops(back))),
            (Some(out), None) => Some(format!("out {}", stops(out))),
            (None, Some(back)) => Some(format!("back {}", stops(back))),
            (None, None) => None,
        }
    }

    fn trip_link(&self, link: &str) -> String {
        format!("Trip: {link}")
    }

    fn booking_link(&self, link: &str) -> String {
        format!("Book: {link}")
    }

    fn booking_links(&self, out: &str, back: &str) -> String {
        format!("Book the way out: {out}\nBook the way back: {back}")
    }

    fn party(&self, per_person: &str, total: &str, passengers: u8) -> String {
        format!("{per_person} per person, about {total} for {passengers} passengers")
    }

    fn test(&self) -> Message {
        Message {
            title: "Test notification".to_owned(),
            body: TEST_BODY.to_owned(),
        }
    }

    fn digest_title(&self) -> String {
        "Your trips this week".to_owned()
    }

    fn per_person(&self, price: &str) -> String {
        format!("{price} per person")
    }

    fn best_now(&self, price: &str, departure: &str, back: Option<&str>) -> String {
        match back {
            Some(back) => format!("Best now: {price}, {departure} to {back}"),
            None => format!("Best now: {price}, {departure}"),
        }
    }

    fn two_tickets(&self) -> String {
        "two separate tickets".to_owned()
    }

    fn lower_than_week_ago(&self, difference: &str) -> String {
        format!("{difference} lower than a week ago")
    }

    fn higher_than_week_ago(&self, difference: &str) -> String {
        format!("{difference} higher than a week ago")
    }

    fn same_as_week_ago(&self) -> String {
        "Same as a week ago".to_owned()
    }

    fn new_this_week(&self) -> String {
        "New this week".to_owned()
    }

    fn lowest_so_far(&self, price: &str) -> String {
        format!("Lowest so far: {price}")
    }

    fn no_price_yet(&self) -> String {
        "No price yet".to_owned()
    }

    fn no_current_price(&self) -> String {
        "No current price: the dates found have passed".to_owned()
    }
}
