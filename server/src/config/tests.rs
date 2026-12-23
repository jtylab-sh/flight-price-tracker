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

fn read(option: &str, value: &str) -> Result<Config, String> {
    Config::try_parse_from(["fpt", option, value]).map_err(|error| error.to_string())
}

#[test]
fn the_app_and_apprise_need_a_web_address_or_none() {
    for option in ["--public-url", "--apprise-url"] {
        let none = read(option, "").unwrap();
        assert!(none.public_url.0.is_none() && none.apprise_url.0.is_none());
        assert!(read(option, "https://flights.example.com").is_ok());
        for bad in ["localhost:8080", "flights.example.com:443", "ftp://x", "x"] {
            let error = read(option, bad).unwrap_err();
            assert!(error.contains("https://"), "{option} {bad}: {error}");
        }
    }
}

#[test]
fn the_app_address_loses_what_a_link_has_no_use_for() {
    // Built here: a URL with a password in the source looks like a leak.
    let with_password = format!("https://ada:{}@flights.example.com/", "s3cret");
    for value in [
        "https://flights.example.com?",
        "https://flights.example.com/?a=1",
        "https://ada@flights.example.com",
        &with_password,
    ] {
        let url = read("--public-url", value).unwrap().public_url.0.unwrap();
        assert_eq!(url.as_str(), "https://flights.example.com/", "{value}");
    }
}

#[test]
fn a_refused_app_address_comes_with_what_to_write() {
    let error = read("--public-url", "nas.local:8080").unwrap_err();
    let expected = "error: PUBLIC_URL: \"nas.local:8080\" is not a whole web address: write \
        http://nas.local:8080 or https://nas.local:8080, as the browser shows it, or remove \
        PUBLIC_URL\n";
    assert_eq!(error, expected);
    for (value, instead) in [
        ("ftp://nas.local", "write http://nas.local or"),
        ("\"https://nas.local\"", "write http://nas.local or"),
        ("ada:pw@nas.local", "write http://nas.local or"),
        ("https://nas local", "such as https://flights.example.com"),
    ] {
        let error = read("--public-url", value).unwrap_err();
        assert!(error.contains(instead), "{value}: {error}");
        assert!(!error.contains("pw"), "{error}");
    }
}

#[test]
fn a_refused_address_is_named_without_its_password() {
    for (option, name) in [
        ("--public-url", "PUBLIC_URL"),
        ("--apprise-url", "APPRISE_URL"),
        ("--serpapi-base-url", "SERPAPI_BASE_URL"),
    ] {
        let error = read(option, &format!("ftp://ada:{}@x", "s3cret")).unwrap_err();
        assert!(error.contains(name), "{error}");
        assert!(!error.contains("s3cret"), "{error}");
    }
}

#[test]
fn a_log_level_never_stops_the_server() {
    for level in ["loud", "info ", "", "info;fpt=debug"] {
        assert!(read("--log-level", level).is_ok(), "{level}");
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
