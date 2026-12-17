use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::quoted_name;

pub(crate) const THE_OLD_REVERB_WAS_TAKEN_OUT: &str = "SAW's old shared reverb was taken out";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripSending {
    Track,
    Bus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentToTheReverb {
    pub strip: StripSending,
    pub name: String,
    pub amount: u8,
    pub changed_over_the_song: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReverbLeftBehind {
    pub sent: Vec<SentToTheReverb>,
}

#[derive(Deserialize, Default)]
struct OldFile {
    #[serde(default)]
    tracks: Vec<OldStrip>,
    #[serde(default)]
    buses: Vec<OldStrip>,
}

#[derive(Deserialize)]
struct OldStrip {
    #[serde(default)]
    name: String,
    #[serde(default)]
    reverb_send: u8,
    #[serde(default)]
    reverb_send_curve: Vec<IgnoredAny>,
}

impl OldStrip {
    fn sent(self, strip: StripSending) -> Option<SentToTheReverb> {
        let changed_over_the_song = !self.reverb_send_curve.is_empty();
        (self.reverb_send > 0 || changed_over_the_song).then(|| SentToTheReverb { strip, name: self.name.trim().to_string(), amount: self.reverb_send, changed_over_the_song })
    }
}

impl ReverbLeftBehind {
    pub(crate) fn in_file_text(text: &str) -> ReverbLeftBehind {
        let old: OldFile = serde_json::from_str(text).unwrap_or_default();
        let tracks = old.tracks.into_iter().filter_map(|track| track.sent(StripSending::Track));
        let buses = old.buses.into_iter().filter_map(|bus| bus.sent(StripSending::Bus));
        ReverbLeftBehind { sent: tracks.chain(buses).collect() }
    }

    pub fn notice(&self) -> Option<String> {
        (!self.sent.is_empty()).then(|| {
            let sent: Vec<String> = self.sent.iter().map(SentToTheReverb::in_words).collect();
            format!(
                "{THE_OLD_REVERB_WAS_TAKEN_OUT}, so this project plays drier than it did. What sent to it: {}. \
                 To hear reverb again, put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send these to that bus.",
                sent.join(", ")
            )
        })
    }
}

impl SentToTheReverb {
    fn in_words(&self) -> String {
        let called = match self.strip {
            StripSending::Track => quoted_name(&self.name),
            StripSending::Bus => format!("the bus {}", quoted_name(&self.name)),
        };
        if self.changed_over_the_song { format!("{called}, by an amount that changed over the song") } else { format!("{called} at {}", self.amount) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(strip: StripSending, name: &str, amount: u8, changed_over_the_song: bool) -> SentToTheReverb {
        SentToTheReverb { strip, name: name.to_string(), amount, changed_over_the_song }
    }

    #[test]
    fn each_track_and_bus_that_sent_or_had_a_send_curve_is_read_in_order_and_the_rest_are_left_out() {
        let text = r#"{"tracks": [
            {"name": "Keys", "reverb_send": 30},
            {"name": "Bass"},
            {"name": "Pad", "reverb_send": 0, "reverb_send_curve": [{"tick": 0, "value": 40}]}
        ], "buses": [{"name": "Drums", "reverb_send": 20}, {"name": "Dry", "reverb_send": 0}]}"#;
        assert_eq!(
            ReverbLeftBehind::in_file_text(text).sent,
            vec![sent(StripSending::Track, "Keys", 30, false), sent(StripSending::Track, "Pad", 0, true), sent(StripSending::Bus, "Drums", 20, false)]
        );
    }

    #[test]
    fn a_file_that_sent_nothing_leaves_nothing_behind_and_tells_nothing() {
        let left = ReverbLeftBehind::in_file_text(r#"{"tracks": [{"name": "Keys"}]}"#);
        assert_eq!(left, ReverbLeftBehind::default());
        assert_eq!(left.notice(), None);
    }

    #[test]
    fn the_notice_names_what_sent_and_how_much_and_says_a_reverb_plugin_on_a_bus_gives_it_back() {
        let left = ReverbLeftBehind { sent: vec![sent(StripSending::Track, "Keys", 30, false), sent(StripSending::Track, "Pad", 0, true), sent(StripSending::Bus, "Drums", 20, false)] };
        assert_eq!(
            left.notice().as_deref(),
            Some(
                "SAW's old shared reverb was taken out, so this project plays drier than it did. What sent to it: \"Keys\" at 30, \
                 \"Pad\", by an amount that changed over the song, the bus \"Drums\" at 20. To hear reverb again, put a reverb on a bus, \
                 SAW's Reverb with its Mix at 100 or a reverb plugin, and send these to that bus."
            )
        );
    }
}
