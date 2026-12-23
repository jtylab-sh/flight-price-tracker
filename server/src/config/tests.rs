use super::*;

#[test]
fn base_urls_must_be_web_addresses_without_a_query() {
    assert!(http_url("https://proxy.example/tp").is_ok());
    assert!(http_url("http://127.0.0.1:9000").is_ok());
    for bad in [
        "ftp://example.com",
        "https://example.com/?a=1",
        "example.com",
        "https://user@example.com",
    ] {
        assert!(http_url(bad).is_err(), "{bad}");
    }
    // Built here: a URL with a password in the source looks like a leak.
    let mut with_password = Url::parse("https://example.com").unwrap();
    with_password.set_password(Some("x")).unwrap();
    assert!(http_url(with_password.as_str()).is_err());
}

#[test]
fn the_app_and_apprise_need_a_web_address_or_none() {
    for option in ["--public-url", "--apprise-url"] {
        let read = |value| {
            let config = Config::try_parse_from(["fpt", option, value]).ok()?;
            Some(match option {
                "--public-url" => config.public_url.0,
                _ => config.apprise_url.0,
            })
        };
        assert_eq!(read(""), Some(None), "{option}");
        assert!(read("https://flights.example.com").unwrap().is_some());
        for bad in ["localhost:8080", "flights.example.com:443", "ftp://x", "x"] {
            assert_eq!(read(bad), None, "{option} {bad}");
        }
    }
}

#[test]
fn a_time_zone_that_cannot_be_read_stops_only_the_server() {
    let config = Config::try_parse_from(["fpt", "--tz", "Europe/Roma", "openapi"]).unwrap();
    assert!(matches!(config.command, Some(Command::Openapi)));
    assert!(config.digest.schedule().is_err());
}

#[test]
fn secrets_stay_out_of_debug_output() {
    let secret = Secret::from("s3cret".to_owned());
    assert_eq!(format!("{secret:?}"), "[redacted]");
}
