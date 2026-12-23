//! Settings that are web addresses.

use std::ffi::OsStr;

use clap::{Arg, Command, Error, builder::TypedValueParser, error::ErrorKind};
use url::Url;

/// `url` as a base that paths join onto. A proxy may serve an API under a
/// path, and `Url::join` replaces a last segment that has no trailing slash.
pub fn base_url(url: &Url) -> Url {
    let mut url = url.clone();
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    url
}

/// A URL that may be left empty.
#[derive(Debug, Clone)]
pub struct OptionalUrl(pub Option<Url>);

/// Like `http_url`, but empty means none, so `APPRISE_URL=` turns alerts off.
pub fn optional_http_url(value: &str) -> Result<OptionalUrl, String> {
    if value.trim().is_empty() {
        return Ok(OptionalUrl(None));
    }
    http_url(value).map(|url| OptionalUrl(Some(url)))
}

/// An `http` or `https` URL that paths can be added to. Credentials are
/// refused: they would end up in logs and error messages.
pub fn http_url(value: &str) -> Result<Url, String> {
    let bare =
        |url: &Url| url.query().is_none() && url.username().is_empty() && url.password().is_none();
    web_address(value).filter(bare).ok_or_else(|| {
        "expected an address that starts with http:// or https://, without a query or credentials"
            .to_owned()
    })
}

/// `PUBLIC_URL`, empty for none. What a link to a page has no use for is
/// left out: a query, a user name and a password, which a message would show.
pub fn public_url(value: &str) -> Result<OptionalUrl, String> {
    if value.trim().is_empty() {
        return Ok(OptionalUrl(None));
    }
    let mut url = web_address(value).ok_or_else(|| what_to_write(value))?;
    url.set_query(None);
    // They refuse only an address without a host.
    let _ = (url.set_username(""), url.set_password(None));
    Ok(OptionalUrl(Some(url)))
}

/// Why `value` is refused as `PUBLIC_URL`, and what to write instead. What
/// is before an `@` is not repeated: it can hold a password.
fn what_to_write(value: &str) -> String {
    let (shown, address) = match value.rsplit_once('@') {
        Some((_, address)) => (format!("...@{address}"), address),
        None => (value.to_owned(), value),
    };
    let address = address.trim_matches(['"', '\'', ' ']);
    let host = address.split_once("//").map_or(address, |(_, host)| host);
    let instead = if web_address(&format!("http://{host}")).is_some() {
        format!("http://{host} or https://{host}, as the browser shows it")
    } else {
        "the address people open, such as https://flights.example.com".to_owned()
    };
    format!("{shown:?} is not a whole web address: write {instead}, or remove PUBLIC_URL")
}

fn web_address(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.has_host()).then_some(url)
}

/// Reads an address. Unlike clap's own, its error does not repeat the whole
/// value, which can hold a password.
#[derive(Clone)]
pub struct Address<T>(pub fn(&str) -> Result<T, String>);

impl<T: Clone + Send + Sync + 'static> TypedValueParser for Address<T> {
    type Value = T;

    fn parse_ref(&self, command: &Command, arg: Option<&Arg>, value: &OsStr) -> Result<T, Error> {
        (self.0)(&value.to_string_lossy()).map_err(|reason| {
            let name = arg.and_then(Arg::get_env).unwrap_or_default();
            let message = format!("{}: {reason}\n", name.display());
            Error::raw(ErrorKind::ValueValidation, message).with_cmd(command)
        })
    }
}
