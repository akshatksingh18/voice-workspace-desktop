//! The websites a command can open: well-known ones by name, any other by its
//! full address. The app itself contacts none of them; the address goes to the
//! default browser.

use super::names::same_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    /// Without "https://", which every one gets.
    pub address: String,
}

/// Said by name. One that is not here needs its address, so a misheard name
/// opens nothing.
const KNOWN: &[(&str, &str)] = &[
    ("Amazon", "www.amazon.com"),
    ("BBC", "www.bbc.com"),
    ("Bing", "www.bing.com"),
    ("ChatGPT", "chatgpt.com"),
    ("Claude", "claude.ai"),
    ("CNN", "www.cnn.com"),
    ("Coursera", "www.coursera.org"),
    ("Craigslist", "www.craigslist.org"),
    ("Dropbox", "www.dropbox.com"),
    ("DuckDuckGo", "duckduckgo.com"),
    ("eBay", "www.ebay.com"),
    ("ESPN", "www.espn.com"),
    ("Etsy", "www.etsy.com"),
    ("Facebook", "www.facebook.com"),
    ("Figma", "www.figma.com"),
    ("Gemini", "gemini.google.com"),
    ("GitHub", "github.com"),
    ("Gmail", "mail.google.com"),
    ("Google", "www.google.com"),
    ("Google Calendar", "calendar.google.com"),
    ("Google Docs", "docs.google.com"),
    ("Google Drive", "drive.google.com"),
    ("Google Maps", "maps.google.com"),
    ("Google Photos", "photos.google.com"),
    ("Google Sheets", "sheets.google.com"),
    ("Google Slides", "slides.google.com"),
    ("Google Translate", "translate.google.com"),
    ("Hacker News", "news.ycombinator.com"),
    ("Hugging Face", "huggingface.co"),
    ("IMDb", "www.imdb.com"),
    ("Indeed", "www.indeed.com"),
    ("Instagram", "www.instagram.com"),
    ("Khan Academy", "www.khanacademy.org"),
    ("LeetCode", "leetcode.com"),
    ("LinkedIn", "www.linkedin.com"),
    ("Medium", "medium.com"),
    ("Netflix", "www.netflix.com"),
    ("New York Times", "www.nytimes.com"),
    ("Notion", "www.notion.so"),
    ("Pinterest", "www.pinterest.com"),
    ("Quora", "www.quora.com"),
    ("Reddit", "www.reddit.com"),
    ("Spotify", "open.spotify.com"),
    ("Stack Overflow", "stackoverflow.com"),
    ("Substack", "substack.com"),
    ("Trello", "trello.com"),
    ("Twitch", "www.twitch.tv"),
    ("Twitter", "x.com"),
    ("Udemy", "www.udemy.com"),
    ("Walmart", "www.walmart.com"),
    ("Wikipedia", "www.wikipedia.org"),
    ("Yahoo", "www.yahoo.com"),
    ("YouTube", "www.youtube.com"),
    ("YouTube Music", "music.youtube.com"),
];

/// The endings an address may have. Few on purpose: "notes.md" and "setup.sh"
/// are files, though those endings exist.
const ENDINGS: &[&str] = &[
    "com", "org", "net", "edu", "gov", "io", "dev", "ai", "app", "co", "in", "uk", "ca", "tv",
    "me", "info",
];

/// The site with this name or address, as `parse` gives it.
pub fn find(spoken: &str) -> Option<Site> {
    if let Some((name, address)) = KNOWN.iter().find(|(name, _)| same_name(spoken, name)) {
        return Some(Site {
            name: name.to_string(),
            address: address.to_string(),
        });
    }
    let address = spoken.replace(" dot ", ".");
    is_address(&address).then(|| Site {
        name: address.clone(),
        address,
    })
}

/// "openwikipedia.org" is how "open wikipedia dot org" is often heard. Only a
/// known address counts, or "openai.com" would open "ai.com".
pub(super) fn glued(word: &str) -> Option<&str> {
    let address = word.strip_prefix("open")?;
    let known = |(_, known): &(&str, &str)| known.trim_start_matches("www.") == address;
    KNOWN.iter().any(known).then_some(address)
}

/// A plain host name: no scheme, user, port or path can come in with it.
fn is_address(text: &str) -> bool {
    let mut parts = text.split('.');
    let is_label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    text.contains('.')
        && parts.clone().all(is_label)
        // An IP address has only numbers.
        && parts.next_back().is_some_and(|ending| ENDINGS.contains(&ending))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(spoken: &str) -> Option<String> {
        find(spoken).map(|site| site.address)
    }

    #[test]
    fn a_name_or_a_whole_address_is_a_site() {
        for (spoken, expected) in [
            ("youtube", "www.youtube.com"),
            ("you tube", "www.youtube.com"),
            ("google maps", "maps.google.com"),
            ("github.com", "github.com"),
            ("example dot com", "example.com"),
            ("news.bbc.co.uk", "news.bbc.co.uk"),
            ("my-shop.in", "my-shop.in"),
        ] {
            assert_eq!(address(spoken).as_deref(), Some(expected), "{spoken}");
        }
    }

    #[test]
    fn anything_else_is_not() {
        for spoken in [
            "",
            "maps",
            "calendar",
            "tube",
            "budget",
            "schema.json",
            "notes.md",
            "192.168.1.1",
            "example.com/login",
            "user@example.com",
            "example.com:8080",
            "-shop.com",
            ".com",
            "exa mple.com",
        ] {
            assert_eq!(address(spoken), None, "{spoken}");
        }
    }

    #[test]
    fn the_known_ones_are_plain_addresses() {
        for (name, address) in KNOWN {
            let ending = address.rsplit('.').next().unwrap();
            assert!(is_address(address) || ending == "so", "{name}");
        }
    }
}
