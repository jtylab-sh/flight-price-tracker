//! On, off, and settings that cannot work.

use axum::http::StatusCode;

use super::*;
use crate::testing::body_json;

#[tokio::test]
async fn without_a_key_the_server_reads_nothing_and_says_so() {
    let provider = provider(read(&madeira())).await;
    let address = provider.uri();
    let base_url = ["fpt", "--describe-base-url", &address];
    for key in [
        &[][..],
        &["--describe-api-key", ""],
        &["--describe-api-key", " \t"],
    ] {
        let config = Config::try_parse_from([&base_url, key].concat()).unwrap();
        let db = db::connect("sqlite::memory:").await.unwrap();
        let app = app_on(&db, &config);
        let cookie = signed_in(&app, &db, "ada").await;
        let answer = describe(&app, &cookie, MADEIRA).await;
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
        let detail = body_json(answer).await["detail"].to_string();
        assert!(detail.contains("DESCRIBE_API_KEY"), "{detail}");
        let server = send(&app, "GET", "/api/server", &cookie, Value::Null).await;
        let server = body_json(server).await;
        assert_eq!(server.get("maxDescriptionLength"), Some(&Value::Null));
    }
    assert_eq!(calls(&provider).await, 0);
}

#[test]
fn the_defaults_are_the_documented_ones() {
    for model in [&[][..], &["--describe-model", " "]] {
        let config = Config::try_parse_from([&["fpt"], model].concat()).unwrap();
        let describe = config.describe;
        assert_eq!(describe.describe_model, "claude-haiku-5-5");
        assert_eq!(
            describe.describe_base_url.as_str(),
            "https://api.anthropic.com/"
        );
        assert_eq!(
            (describe.describe_per_person, describe.describe_per_month),
            (20, 300)
        );
    }
}

#[test]
fn a_setting_that_cannot_work_is_refused_with_what_to_write() {
    for (option, value, instead) in [
        ("--describe-model", "Haiku 5.5", "such as claude-haiku-5-5"),
        (
            "--describe-base-url",
            "api.anthropic.com",
            "DESCRIBE_BASE_URL: expected an address",
        ),
        ("--describe-per-person", "0", "1..=1000"),
        ("--describe-per-person", "many", "DESCRIBE_PER_PERSON"),
        ("--describe-per-month", "0", "1..=1000000"),
        ("--describe-per-month", "", "DESCRIBE_PER_MONTH"),
    ] {
        let error = Config::try_parse_from(["fpt", option, value]).unwrap_err();
        assert!(error.to_string().contains(instead), "{option}: {error}");
    }
    let broken_key = ["fpt", "--describe-api-key", "fake\nkey"];
    let config = Config::try_parse_from(broken_key).unwrap();
    let error = configured(&config.describe).err().unwrap().to_string();
    assert!(error.contains("copy the key again"), "{error}");
    assert!(!error.contains("fake"), "{error}");
}
