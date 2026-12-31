//! What a torrent's name says about the film or series in it: `Some.Film.2019.1080p.BluRay.x264`.

#[derive(Debug, PartialEq, Clone)]
pub struct Guess {
    pub title: String,
    pub year: Option<u64>,
    pub series: bool,
    pub season: Option<u64>,
    pub episode: Option<u64>,
}

/// Words that come after a title, never in one.
const TECHNICAL: &[&str] = &[
    "4k", "uhd", "fhd", "bluray", "bdrip", "brrip", "bdremux", "remux", "webrip", "webdl", "webdlrip", "hdtv", "hdtvrip", "hdrip", "dvdrip", "dvd5",
    "dvd9", "dvdscr", "satrip", "tvrip", "camrip", "x264", "x265", "h264", "h265", "hevc", "avc", "av1", "xvid", "divx", "hdr", "hdr10", "sdr",
    "10bit", "aac", "ac3", "dts", "proper", "repack",
];

fn number(text: &str) -> Option<u64> {
    (!text.is_empty() && text.len() <= 4 && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

fn technical(word: &str) -> bool {
    TECHNICAL.contains(&word) || word.strip_suffix(['p', 'i']).is_some_and(|n| n.len() >= 3 && number(n).is_some())
}

/// `s01`, `s01e02` or `1x02`.
fn numbered(word: &str) -> Option<(u64, Option<u64>)> {
    if let Some(rest) = word.strip_prefix('s') {
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let (season, rest) = rest.split_at(end);
        let season = number(season).filter(|_| season.len() <= 2)?;
        if rest.is_empty() {
            return Some((season, None));
        }
        let episodes = rest.strip_prefix('e')?;
        let end = episodes.find(|c: char| !c.is_ascii_digit()).unwrap_or(episodes.len());
        return Some((season, Some(number(&episodes[..end])?)));
    }
    let (season, episode) = word.split_once('x')?;
    (season.len() <= 2 && (2..=3).contains(&episode.len())).then_some(())?;
    Some((number(season)?, Some(number(episode)?)))
}

/// The readings of a name, the likeliest first. `this_year` tells years from other numbers.
pub fn guesses(name: &str, this_year: u64) -> Vec<Guess> {
    // A group's name in brackets may come first.
    let name = name.trim();
    let name = name.strip_prefix('[').and_then(|n| n.split_once(']')).map(|(_, rest)| rest).filter(|r| !r.trim().is_empty()).unwrap_or(name);
    let words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || matches!(c, '.' | '_' | '-' | '–' | '—' | '[' | ']' | '(' | ')' | '{' | '}' | ',' | '+' | '|' | '/'))
        .filter(|w| !w.is_empty())
        .collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();

    let mut end = words.len();
    let (mut series, mut season, mut episode) = (false, None, None);
    for (i, word) in lower.iter().enumerate() {
        let next = lower.get(i + 1).map(String::as_str);
        if let Some((s, e)) = numbered(word) {
            (end, series, season, episode) = (i, true, Some(s), e);
            break;
        }
        if matches!(word.as_str(), "season" | "сезон") {
            if let Some(s) = next.and_then(number) {
                (end, series, season) = (i, true, Some(s));
                break;
            }
            if let Some(s) = i.checked_sub(1).and_then(|p| number(&lower[p])) {
                (end, series, season) = (i - 1, true, Some(s));
                break;
            }
        }
        let web = word == "web" && next.is_some_and(|n| matches!(n, "dl" | "rip" | "dlrip") || technical(n));
        if i > 0 && (web || technical(word)) {
            end = i;
            break;
        }
    }
    // The last year there is: a title can hold one of its own, or start with one.
    let year = (1..end).rev().find_map(|i| number(words[i]).filter(|y| (1900..=this_year + 1).contains(y)).map(|y| (i, y)));
    let guess = |end: usize, year| Guess { title: words[..end].join(" "), year, series, season, episode };
    let mut found = Vec::new();
    if let Some((at, year)) = year {
        found.push(guess(at, Some(year)));
    }
    // Without a year, or with what looked like one taken as part of the title.
    if end > 0 {
        found.push(guess(year.map_or(end, |(at, _)| at + 1), None));
    }
    found
}

/// Titles compare by their letters and digits alone.
pub fn plain(title: &str) -> String {
    title.to_lowercase().replace('&', "and").replace('ё', "е").chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names() {
        for (name, title, year, season, episode) in [
            ("The.Matrix.1999.2160p.UHD.BluRay.x265-GROUP", "The Matrix", Some(1999), None, None),
            ("Blade Runner 2049 (2017) [1080p]", "Blade Runner 2049", Some(2017), None, None),
            ("2001.A.Space.Odyssey.1968.BDRip.mkv", "2001 A Space Odyssey", Some(1968), None, None),
            ("Blade.Runner.2049.1080p", "Blade Runner 2049", None, None, None),
            ("1917.2019.WEB-DL.1080p", "1917", Some(2019), None, None),
            ("Breaking.Bad.S01E02.720p.HDTV", "Breaking Bad", None, Some(1), Some(2)),
            ("Breaking Bad Season 3 Complete", "Breaking Bad", None, Some(3), None),
            ("Во все тяжкие (2 сезон) 1080p", "Во все тяжкие", None, Some(2), None),
            ("[Group] Some_Show_1x02", "Some Show", None, Some(1), Some(2)),
            ("Charlotte's Web 2006 DVDRip", "Charlotte's Web", Some(2006), None, None),
            ("Spider-Man.Web.x264", "Spider Man", None, None, None),
        ] {
            let found = &guesses(name, 2026)[0];
            assert_eq!((found.title.as_str(), found.year, found.season, found.episode), (title, year, season, episode), "{name}");
            assert_eq!(found.series, season.is_some(), "{name}");
        }
        let second = &guesses("Wonder.Woman.1984.1080p", 2026)[1];
        assert_eq!((second.title.as_str(), second.year), ("Wonder Woman 1984", None));
        assert!(guesses("S01E01.mkv", 2026).is_empty());
        assert!(guesses("", 2026).is_empty());
        assert_eq!(plain("Tom & Jerry: Ёлка!"), "tomandjerryелка");
    }
}
