use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackColour {
    Blue,
    Orange,
    Green,
    Yellow,
    Purple,
    Teal,
    Red,
    Pink,
}

impl TrackColour {
    pub const ALL: [TrackColour; 8] = [
        TrackColour::Blue,
        TrackColour::Orange,
        TrackColour::Green,
        TrackColour::Yellow,
        TrackColour::Purple,
        TrackColour::Teal,
        TrackColour::Red,
        TrackColour::Pink,
    ];

    pub const FIRST: TrackColour = TrackColour::ALL[0];

    pub fn in_turn(place: usize) -> TrackColour {
        TrackColour::ALL[place % TrackColour::ALL.len()]
    }

    pub fn after(self) -> TrackColour {
        TrackColour::in_turn(self as usize + 1)
    }

    pub fn word(self) -> &'static str {
        match self {
            TrackColour::Blue => "blue",
            TrackColour::Orange => "orange",
            TrackColour::Green => "green",
            TrackColour::Yellow => "yellow",
            TrackColour::Purple => "purple",
            TrackColour::Teal => "teal",
            TrackColour::Red => "red",
            TrackColour::Pink => "pink",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TrackColour;

    #[test]
    fn each_colours_word_is_the_one_the_file_writes() {
        for colour in TrackColour::ALL {
            assert_eq!(serde_json::to_value(colour).unwrap(), serde_json::json!(colour.word()));
        }
    }

    #[test]
    fn each_colour_sits_in_the_palette_at_its_own_place() {
        for (place, colour) in TrackColour::ALL.into_iter().enumerate() {
            assert_eq!(colour as usize, place);
        }
    }

    #[test]
    fn the_colour_after_the_last_is_the_first() {
        assert_eq!(TrackColour::Pink.after(), TrackColour::FIRST);
    }
}
