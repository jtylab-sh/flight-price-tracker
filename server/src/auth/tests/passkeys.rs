//! The passkey ceremonies against webauthn-rs's own software authenticator,
//! with the library's test client in the browser's place. That
//! authenticator keeps no resident keys and returns no user handle, so the
//! tests give it the credential to use and put the handle in its answer, as
//! a discoverable credential would; the handle is not signed, so the checks
//! run as for a real one.

use axum::{Router, http::StatusCode, response::Response};
use serde_json::{Value, json};
use url::Url;
use webauthn_authenticator_rs::{WebauthnAuthenticator, softpasskey::SoftPasskey};

use super::{status, with_admin};
use crate::testing::{body_json, send, session_cookie, signed_in};

pub(super) const SERVER: &str = "https://flights.example.com";

/// A passkey a software authenticator made: its id here, and its
/// credential id and user handle, base64url, as the browser shows them.
struct Added {
    id: i64,
    credential_id: Value,
    handle: Value,
}

/// A software authenticator that says it verified the user.
pub(super) fn authenticator() -> SoftPasskey {
    SoftPasskey::new(true)
}

/// Adds a passkey: the server's answer, and the credential and user handle.
pub(super) async fn register(
    app: &Router,
    cookie: &str,
    authenticator: &mut SoftPasskey,
) -> (Response, Value, Value) {
    let path = "/api/me/passkeys/challenge";
    let challenge = body_json(send(app, "POST", path, cookie, Value::Null).await).await;
    let mut options = challenge["options"].clone();
    let selection = &mut options["authenticatorSelection"];
    assert_eq!(selection["residentKey"], "required");
    assert_eq!(selection["userVerification"], "required");
    selection["requireResidentKey"] = json!(false);
    let request = serde_json::from_value(json!({ "publicKey": options })).unwrap();
    let origin = Url::parse(SERVER).unwrap();
    let credential = authenticator.do_registration(origin, request).unwrap();
    let credential = serde_json::to_value(credential).unwrap();
    let new = json!({
        "ceremonyId": challenge["ceremonyId"], "name": " Phone ", "credential": credential,
    });
    let response = send(app, "POST", "/api/me/passkeys", cookie, new).await;
    (
        response,
        credential["rawId"].clone(),
        options["user"]["id"].clone(),
    )
}

async fn add(app: &Router, cookie: &str, authenticator: &mut SoftPasskey) -> Added {
    let (response, credential_id, handle) = register(app, cookie, authenticator).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let saved = body_json(response).await;
    assert_eq!(saved["name"], "Phone");
    Added {
        id: saved["id"].as_i64().unwrap(),
        credential_id,
        handle,
    }
}

/// The authenticator's answer to a new sign-in challenge, made at `origin`,
/// carrying `handle` as its user handle.
async fn answer(
    app: &Router,
    authenticator: &mut SoftPasskey,
    passkey: &Added,
    handle: &Value,
    origin: &str,
) -> Value {
    let path = "/api/auth/passkey/challenge";
    let challenge = body_json(send(app, "POST", path, "", Value::Null).await).await;
    let mut options = challenge["options"].clone();
    assert_eq!(options["userVerification"], "required");
    assert_eq!(options["allowCredentials"], json!([]), "any passkey");
    let allow = json!([{ "type": "public-key", "id": passkey.credential_id }]);
    options["allowCredentials"] = allow;
    let request = serde_json::from_value(json!({ "publicKey": options })).unwrap();
    let origin = Url::parse(origin).unwrap();
    let credential = authenticator.do_authentication(origin, request).unwrap();
    let mut credential = serde_json::to_value(credential).unwrap();
    credential["response"]["userHandle"] = handle.clone();
    json!({ "ceremonyId": challenge["ceremonyId"], "credential": credential })
}

async fn sign_in(app: &Router, answer: Value) -> Response {
    send(app, "POST", "/api/auth/passkey", "", answer).await
}

async fn passkeys(app: &Router, cookie: &str) -> Value {
    body_json(send(app, "GET", "/api/me/passkeys", cookie, Value::Null).await).await
}

#[tokio::test]
async fn a_passkey_signs_its_owner_in_without_a_username() {
    let (app, _, ada) = with_admin(Some(SERVER)).await;
    let mut device = authenticator();
    let passkey = add(&app, &ada, &mut device).await;
    assert_eq!(passkeys(&app, &ada).await[0]["lastUsedAt"], Value::Null);

    // A ceremony answers once, even when that answer failed: the good
    // answer after it is refused.
    let reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
    let mut broken = reply.clone();
    broken["credential"]["response"]["signature"] = json!("AAAA");
    assert_eq!(
        sign_in(&app, broken).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        sign_in(&app, reply).await.status(),
        StatusCode::UNAUTHORIZED
    );

    let reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
    let response = sign_in(&app, reply.clone()).await;
    assert_eq!(response.status(), StatusCode::OK);
    let signed_in = status(&app, &session_cookie(&response)).await;
    assert_eq!(signed_in["user"]["username"], "Ada");
    assert_eq!(signed_in["passkeys"], true);
    assert_ne!(passkeys(&app, &ada).await[0]["lastUsedAt"], Value::Null);
    assert_eq!(
        sign_in(&app, reply).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn answers_from_another_origin_or_naming_another_owner_are_refused() {
    let (app, db, ada) = with_admin(Some(SERVER)).await;
    let bob = signed_in(&app, &db, "bob").await;
    let mut adas_device = authenticator();
    let adas = add(&app, &ada, &mut adas_device).await;
    let bobs = add(&app, &bob, &mut authenticator()).await;

    let elsewhere = "https://other.flights.example.com";
    let foreign = answer(&app, &mut adas_device, &adas, &adas.handle, elsewhere).await;
    // Ada's passkey with Bob's user handle: the handle must name its owner.
    let swapped = answer(&app, &mut adas_device, &adas, &bobs.handle, SERVER).await;
    let mut forged = answer(&app, &mut adas_device, &adas, &adas.handle, SERVER).await;
    forged["credential"]["response"]["signature"] = json!("AAAA");
    let mut refusals = Vec::new();
    for reply in [foreign, swapped, forged] {
        let response = sign_in(&app, reply).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        refusals.push(body_json(response).await);
    }
    // Every failure answers alike.
    assert!(refusals.windows(2).all(|pair| pair[0] == pair[1]));
}

#[tokio::test]
async fn a_ceremony_belongs_to_the_account_that_started_it() {
    let (app, db, ada) = with_admin(Some(SERVER)).await;
    let bob = signed_in(&app, &db, "bob").await;
    let path = "/api/me/passkeys/challenge";
    let challenge = body_json(send(&app, "POST", path, &ada, Value::Null).await).await;
    let mut options = challenge["options"].clone();
    options["authenticatorSelection"]["requireResidentKey"] = json!(false);
    let request = serde_json::from_value(json!({ "publicKey": options })).unwrap();
    let origin = Url::parse(SERVER).unwrap();
    let credential = authenticator().do_registration(origin, request).unwrap();
    let new =
        json!({ "ceremonyId": challenge["ceremonyId"], "name": "Phone", "credential": credential });

    let response = send(&app, "POST", "/api/me/passkeys", &bob, new).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(passkeys(&app, &bob).await, json!([]));
}

#[tokio::test]
async fn another_users_passkeys_do_not_exist_for_them() {
    let (app, db, ada) = with_admin(Some(SERVER)).await;
    let bob = signed_in(&app, &db, "bob").await;
    let passkey = add(&app, &ada, &mut authenticator()).await;
    let path = format!("/api/me/passkeys/{}", passkey.id);

    assert_eq!(passkeys(&app, &bob).await, json!([]));
    let rename = send(&app, "PATCH", &path, &bob, json!({ "name": "Mine" })).await;
    assert_eq!(rename.status(), StatusCode::NOT_FOUND);
    let remove = send(&app, "DELETE", &path, &bob, Value::Null).await;
    assert_eq!(remove.status(), StatusCode::NOT_FOUND);
    assert_eq!(passkeys(&app, &ada).await[0]["name"], "Phone");

    let renamed = send(&app, "PATCH", &path, &ada, json!({ "name": "Laptop" })).await;
    assert_eq!(body_json(renamed).await["name"], "Laptop");
}

#[tokio::test]
async fn a_removed_passkey_signs_nobody_in() {
    let (app, _, ada) = with_admin(Some(SERVER)).await;
    let mut device = authenticator();
    let passkey = add(&app, &ada, &mut device).await;
    let path = format!("/api/me/passkeys/{}", passkey.id);
    let removed = send(&app, "DELETE", &path, &ada, Value::Null).await;
    assert_eq!(removed.status(), StatusCode::NO_CONTENT);

    let reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
    assert_eq!(
        sign_in(&app, reply).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn only_failed_signatures_count_against_an_account() {
    let (app, _, ada) = with_admin(Some(SERVER)).await;
    let mut device = authenticator();
    let passkey = add(&app, &ada, &mut device).await;
    // Answers to a ceremony the server no longer has (unknown, expired or
    // pushed out by others) prove nothing, so they never count.
    for _ in 0..10 {
        let mut reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
        reply["ceremonyId"] = json!("gone");
        assert_eq!(
            sign_in(&app, reply).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
    assert_eq!(sign_in(&app, reply).await.status(), StatusCode::OK);
    for _ in 0..5 {
        let mut reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
        reply["credential"]["response"]["signature"] = json!("AAAA");
        assert_eq!(
            sign_in(&app, reply).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }

    let reply = answer(&app, &mut device, &passkey, &passkey.handle, SERVER).await;
    assert_eq!(
        sign_in(&app, reply).await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    // The password is counted apart.
    let credentials = json!({ "username": "ada", "password": crate::testing::PASSWORD });
    let login = send(&app, "POST", "/api/auth/login", "", credentials).await;
    assert_eq!(login.status(), StatusCode::OK);
}
