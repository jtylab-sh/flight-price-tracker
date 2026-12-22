//! The official page: the Excel file it links and the date it gives the
//! file. Both are read from the same place, the first link to an `.xlsx`
//! file, so the date is always the one beside that file.

use time::{Date, macros::format_description};
use url::Url;

use super::{Official, validate::Rejection};

/// The Excel file's link, on the page's own site over https, and the page
/// after the link.
pub fn excel_link<'p>(official: &Official, page: &'p str) -> Result<(Url, &'p str), Rejection> {
    let page_url = Url::parse(official.page).map_err(|_| Rejection::NoLink)?;
    let (href, after) = page
        .match_indices("href=\"")
        .filter_map(|(start, quote)| {
            let rest = &page[start + quote.len()..];
            let end = rest.find('"')?;
            Some((&rest[..end], &rest[end..]))
        })
        .find(|(href, _)| href.contains(".xlsx"))
        .ok_or(Rejection::NoLink)?;
    let link = page_url
        .join(&href.replace("&amp;", "&"))
        .map_err(|_| Rejection::NoLink)?;
    if link.scheme() != "https" || link.host() != page_url.host() {
        return Err(Rejection::NoLink);
    }
    Ok((link, after))
}

/// The date the page gives the linked file: the first item of that file's
/// details that reads as a date, such as "11 December 2026".
pub fn date(official: &Official, page: &str) -> Result<Date, Rejection> {
    let (_, after) = excel_link(official, page)?;
    let format = format_description!("[day padding:none] [month repr:long] [year]");
    let details = after.split("</ul>").next().unwrap_or_default();
    details
        .split('>')
        .filter_map(|text| text.split('<').next())
        .find_map(|text| Date::parse(text.trim(), format).ok())
        .ok_or(Rejection::NoDate)
}
