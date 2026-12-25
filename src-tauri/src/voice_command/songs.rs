//! "Play Bohemian Rhapsody on Spotify": a search in the player, where the user
//! picks. The app itself contacts no music service; the search goes to the
//! player or the default browser.

use super::parse::{closing_words, Word};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    Spotify,
    YouTube,
    YouTubeMusic,
}

/// What was said after "play", and where to look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub words: String,
    pub player: Option<Player>,
}

/// More is a sentence.
const MAX_WORDS: usize = 14;

const PLAYERS: &[(&[&str], Player)] = &[
    (&["youtube", "music"], Player::YouTubeMusic),
    (&["you", "tube", "music"], Player::YouTubeMusic),
    (&["youtube"], Player::YouTube),
    (&["you", "tube"], Player::YouTube),
    (&["spotify"], Player::Spotify),
];

impl Player {
    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::YouTube => "YouTube",
            Self::YouTubeMusic => "YouTube Music",
        }
    }

    /// The search for `words`; Spotify's own app takes it when `in_app`.
    pub fn search(self, words: &str, in_app: bool) -> String {
        let start = match self {
            Self::Spotify if in_app => "spotify:search:",
            Self::Spotify => "https://open.spotify.com/search/",
            Self::YouTube => "https://www.youtube.com/results?search_query=",
            Self::YouTubeMusic => "https://music.youtube.com/search?q=",
        };
        format!("{start}{}", encoded(words))
    }
}

/// Only letters, digits and these marks stay, so the words can add nothing
/// else to the address.
fn encoded(words: &str) -> String {
    words
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Comes after "play the music", which only presses play.
pub(super) fn parse(spoken: &[Word]) -> Option<Song> {
    let [play, rest @ ..] = spoken else {
        return None;
    };
    if play.key != "play" {
        return None;
    }
    let starts = |words: &[Word], phrase: &[&str]| {
        words.len() == phrase.len() && phrase.iter().zip(words).all(|(a, b)| *a == b.key)
    };
    let mut rest = rest;
    let mut player = None;
    for (name, which) in PLAYERS {
        let Some(at) = rest.len().checked_sub(name.len() + 1) else {
            continue;
        };
        if matches!(rest[at].key.as_str(), "on" | "in" | "from") && starts(&rest[at + 1..], name) {
            rest = &rest[..at];
            player = Some(*which);
            break;
        }
    }
    for lead in [
        &["me"][..],
        &["the", "song"],
        &["the", "track"],
        &["the", "album"],
    ] {
        if rest.len() > lead.len() && starts(&rest[..lead.len()], lead) {
            rest = &rest[lead.len()..];
        }
    }
    const NO_SONG: &[&str] = &[
        "it",
        "this",
        "that",
        "them",
        "these",
        "something",
        "anything",
        "music",
        "song",
        "songs",
        "track",
        "video",
        "videos",
        "podcast",
        "one",
        "again",
        "back",
    ];
    let named = match rest {
        [] => false,
        [only] => !NO_SONG.contains(&only.key.as_str()),
        [first, only] => {
            !(matches!(
                first.key.as_str(),
                "the" | "this" | "that" | "my" | "some" | "a"
            ) && NO_SONG.contains(&only.key.as_str()))
        }
        _ => rest.len() <= MAX_WORDS,
    };
    let words = closing_words(rest);
    (named && !words.is_empty()).then_some(Song { words, player })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_command::parse::{parse, Command};

    #[test]
    fn a_song_is_searched_for_where_the_words_say() {
        for (heard, words, player) in [
            ("Play Bohemian Rhapsody.", "Bohemian Rhapsody", None),
            (
                "Hey, play Halo by Beyoncé on Spotify, please.",
                "Halo by Beyoncé",
                Some(Player::Spotify),
            ),
            ("Play me some jazz", "Some jazz", None),
            (
                "Play the song Yellow on YouTube.",
                "Yellow",
                Some(Player::YouTube),
            ),
            (
                "Play lo-fi beats on YouTube Music",
                "Lo-fi beats",
                Some(Player::YouTubeMusic),
            ),
            ("Play With or Without You.", "With or Without You", None),
            (
                "Play Dancing on the Ceiling",
                "Dancing on the Ceiling",
                None,
            ),
        ] {
            let song = Song {
                words: words.into(),
                player,
            };
            assert_eq!(parse(heard), Some(Command::PlaySong(song)), "{heard}");
        }
    }

    #[test]
    fn playing_nothing_named_is_not_a_search() {
        for heard in ["Play the music.", "Play it.", "Play some music"] {
            assert_eq!(parse(heard), Some(Command::Play), "{heard}");
        }
        for heard in [
            "Play it on Spotify.",
            "Play that song",
            "Play again.",
            "Play on YouTube",
            "We play tennis on Sundays.",
            "Play a big part in the plan and then tell them what we did about it last week.",
        ] {
            assert_eq!(parse(heard), None, "{heard}");
        }
    }

    #[test]
    fn the_words_cannot_change_the_address() {
        let odd = "a&b=c/../d?#:é";
        assert_eq!(
            Player::YouTubeMusic.search(odd, true),
            "https://music.youtube.com/search?q=a%26b%3Dc%2F..%2Fd%3F%23%3A%C3%A9"
        );
        assert_eq!(
            Player::Spotify.search("two words", true),
            "spotify:search:two%20words"
        );
        assert_eq!(
            Player::Spotify.search("two words", false),
            "https://open.spotify.com/search/two%20words"
        );
    }
}
