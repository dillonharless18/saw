use std::ops::RangeInclusive;

pub const HARD_SIDE: i8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pan {
    towards_the_right: i8,
}

impl Pan {
    pub const CENTRE: Pan = Pan { towards_the_right: 0 };

    pub const RANGE: RangeInclusive<i8> = -HARD_SIDE..=HARD_SIDE;

    pub fn of(towards_the_right: i8) -> Option<Pan> {
        Self::RANGE.contains(&towards_the_right).then_some(Pan { towards_the_right })
    }

    pub const fn towards_the_right(self) -> i8 {
        self.towards_the_right
    }

    pub fn in_words(self) -> String {
        match self.towards_the_right {
            0 => "C".to_string(),
            left if left < 0 => format!("L{}", left.unsigned_abs()),
            right => format!("R{right}"),
        }
    }
}
