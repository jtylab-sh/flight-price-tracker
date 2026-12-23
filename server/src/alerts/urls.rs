//! An account's Apprise URLs: checked when saved, stored one per line, and
//! shown only masked. They are secrets (tokens, topics, passwords), so no
//! error or log message ever contains one.

use sha2::{Digest, Sha256};

use crate::error::{Field, Rule, Violation};

pub const MAX_URLS: usize = 10;
const MAX_URL_LENGTH: usize = 2048;
/// Generic webhooks post anything to any address, and `apprise://` calls
/// another Apprise API: with them, an account could make this server send
/// arbitrary HTTP requests. Every named service (ntfy, email, Telegram,
/// Discord, Gotify, Matrix and the rest) stays allowed.
const REFUSED_SCHEMES: [&str; 8] = [
    "json", "jsons", "xml", "xmls", "form", "forms", "apprise", "apprises",
];
/// Hex digits of the hash a masked URL shows.
const FINGERPRINT: usize = 6;

/// The URLs trimmed and without duplicates (a slash at the end makes no
/// difference), if every one looks like an Apprise URL (`scheme://...`) of
/// an allowed kind. Apprise itself checks the rest when it sends; the test
/// message shows what it made of them.
pub fn check(list: &[String]) -> Result<Vec<String>, Vec<Violation>> {
    let mut urls: Vec<String> = Vec::new();
    for url in list {
        let url = url.trim();
        let same = |kept: &String| kept.trim_end_matches('/') == url.trim_end_matches('/');
        if !urls.iter().any(same) {
            urls.push(url.to_owned());
        }
    }
    let mut broken = Vec::new();
    if urls.len() > MAX_URLS {
        broken.push(Rule::TooManyUrls);
    }
    for url in &urls {
        if let Err(rule) = check_one(url)
            && !broken.contains(&rule)
        {
            broken.push(rule);
        }
    }
    if broken.is_empty() {
        return Ok(urls);
    }
    let field = Field::Urls;
    Err(broken
        .into_iter()
        .map(|code| Violation { field, code })
        .collect())
}

fn check_one(url: &str) -> Result<(), Rule> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err(Rule::NotAnAppriseUrl);
    };
    let scheme_ok = !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric());
    // Apprise splits URLs on white space; a control character is never meant.
    let text_ok = !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if !scheme_ok || !text_ok || rest.is_empty() || url.len() > MAX_URL_LENGTH {
        return Err(Rule::NotAnAppriseUrl);
    }
    if REFUSED_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) {
        return Err(Rule::SchemeNotAllowed);
    }
    Ok(())
}

/// The URLs as stored: one per line, or none.
pub fn join(urls: &[String]) -> Option<String> {
    (!urls.is_empty()).then(|| urls.join("\n"))
}

pub fn split(stored: &str) -> Vec<String> {
    stored.lines().map(str::to_owned).collect()
}

/// SHA-256 of the URL, as hex: how an alert remembers which URLs have
/// it, without storing them again.
pub fn hash(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The scheme and a fingerprint from the hash: `ntfy://… #3f9a1c`. Enough
/// to tell URLs apart, nothing of the URL itself (a topic or a token can be
/// the whole secret).
pub fn mask(url: &str) -> String {
    let scheme = url.split_once("://").map_or("", |(scheme, _)| scheme);
    let hash = hash(url);
    let fingerprint = hash.get(..FINGERPRINT).unwrap_or_default();
    format!("{scheme}://… #{fingerprint}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(list: &[&str]) -> Vec<String> {
        list.iter().map(|url| (*url).to_owned()).collect()
    }

    fn codes(list: &[&str]) -> Vec<Rule> {
        let broken = check(&urls(list)).unwrap_err();
        broken.into_iter().map(|violation| violation.code).collect()
    }

    #[test]
    fn named_services_pass_and_generic_webhooks_do_not() {
        let fine = [
            " ntfy://ntfy.sh/fpt-example-topic ",
            "mailto://smtp.example.com?to=me@example.com",
            "tgram://123456/987654",
            "discord://1234/fake-webhook-token",
            "gotify://gotify.example.com/AbCdEf",
        ];
        let checked = check(&urls(&fine)).unwrap();
        assert_eq!(checked[0], "ntfy://ntfy.sh/fpt-example-topic");
        assert_eq!(codes(&["json://example.com/x"]), [Rule::SchemeNotAllowed]);
        assert_eq!(codes(&["APPRISES://example.com"]), [Rule::SchemeNotAllowed]);
    }

    #[test]
    fn broken_urls_are_named_once() {
        let broken = ["ntfy.sh/x", "ntfy://", "ntfy://a b", "nt-fy://x"];
        assert_eq!(codes(&broken), [Rule::NotAnAppriseUrl]);
        let many: Vec<String> = (0..=MAX_URLS)
            .map(|n| format!("ntfy://ntfy.sh/{n}"))
            .collect();
        let many = check(&many).unwrap_err();
        assert_eq!(many[0].code, Rule::TooManyUrls);
        assert!(check(&[]).unwrap().is_empty());
        let twice = urls(&["ntfy://a", " ntfy://a", "ntfy://a/", "ntfy://b"]);
        assert_eq!(check(&twice).unwrap(), urls(&["ntfy://a", "ntfy://b"]));
    }

    #[test]
    fn masks_keep_the_scheme_and_nothing_of_the_rest() {
        let topic = "ntfy://ntfy.sh/fpt-example-topic";
        let masked = mask(topic);
        assert!(masked.starts_with("ntfy://… #"), "{masked}");
        assert_eq!(masked.len(), "ntfy://… #".len() + FINGERPRINT);
        assert!(hash(topic).starts_with(&masked["ntfy://… #".len()..]));
        assert_ne!(mask("ntfy://ntfy.sh/x"), mask("ntfy://ntfy.sh/y"));
        assert_eq!(hash("a").len(), 64);
        let stored = join(&urls(&["ntfy://a", "tgram://b"])).unwrap();
        assert_eq!(split(&stored), urls(&["ntfy://a", "tgram://b"]));
        assert_eq!(join(&[]), None);
    }
}
