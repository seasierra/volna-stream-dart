//! The magnet links an addon found, checked before the interface sees them.

use librqbit::Magnet;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Debug)]
pub struct Offer {
    /// The torrent's info hash, in lower case, read from the link.
    #[serde(skip_deserializing)]
    pub hash: String,
    pub magnet: String,
    pub title: String,
    /// The wanted video's name, in a torrent that holds several.
    pub filename: Option<String>,
    /// Its place among the torrent's files.
    pub file: Option<u64>,
    /// `4k`, `1080p` and the like, or empty.
    #[serde(default)]
    pub quality: String,
    pub seeders: Option<u64>,
    /// Bytes of the wanted video.
    pub size: Option<u64>,
}

fn read(value: Value) -> Result<Offer, String> {
    let mut offer: Offer = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if !offer.magnet.starts_with("magnet:?") {
        return Err("its magnet is not a magnet link".into());
    }
    let magnet = Magnet::parse(&offer.magnet).map_err(|e| format!("its magnet could not be read: {e:#}"))?;
    offer.hash = magnet.as_id20().ok_or("its magnet has no BitTorrent v1 hash")?.as_string();
    Ok(offer)
}

/// The usable offers, once each, and what is wrong with the others.
pub fn check(answer: Value) -> Result<(Vec<Offer>, Vec<String>), &'static str> {
    let Value::Array(values) = answer else { return Err("the addon did not answer with a list") };
    let (mut found, mut wrong) = (Vec::<Offer>::new(), Vec::new());
    for (i, value) in values.into_iter().enumerate() {
        match read(value) {
            Ok(offer) if found.iter().any(|o| o.hash == offer.hash) => {}
            Ok(offer) => found.push(offer),
            Err(problem) => wrong.push(format!("result {i} is left out: {problem}")),
        }
    }
    Ok((found, wrong))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_what_can_be_used() {
        let link = format!("magnet:?xt=urn:btih:{}", "A".repeat(40));
        let (found, wrong) = check(json!([
            { "magnet": link, "title": "One", "seeders": 3 },
            { "magnet": link, "title": "Again" },
            { "magnet": "https://a.test/x.torrent", "title": "Two" },
            { "title": "Three" },
        ]))
        .unwrap();
        assert_eq!((found.len(), found[0].hash.as_str(), found[0].seeders, found[0].file), (1, "a".repeat(40).as_str(), Some(3), None));
        assert_eq!(wrong.len(), 2, "{wrong:?}");
        assert!(check(json!({})).is_err());
    }
}
