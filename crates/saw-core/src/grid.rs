use serde::{Deserialize, Serialize};

use crate::mix::set_reporting_change;
use crate::{PPQ, Project};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grid {
    #[serde(rename = "1/4")]
    Quarter,
    #[serde(rename = "1/8")]
    Eighth,
    #[default]
    #[serde(rename = "1/16")]
    Sixteenth,
    #[serde(rename = "1/32")]
    ThirtySecond,
}

impl Grid {
    pub const ALL: [Grid; 4] = [Grid::Quarter, Grid::Eighth, Grid::Sixteenth, Grid::ThirtySecond];

    pub fn ticks(self) -> u64 {
        match self {
            Grid::Quarter => PPQ,
            Grid::Eighth => PPQ / 2,
            Grid::Sixteenth => PPQ / 4,
            Grid::ThirtySecond => PPQ / 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Grid::Quarter => "1/4",
            Grid::Eighth => "1/8",
            Grid::Sixteenth => "1/16",
            Grid::ThirtySecond => "1/32",
        }
    }

    pub fn named(name: &str) -> Option<Grid> {
        Grid::ALL.into_iter().find(|grid| grid.name() == name)
    }

    pub fn of_ticks(ticks: u64) -> Option<Grid> {
        Grid::ALL.into_iter().find(|grid| grid.ticks() == ticks)
    }
}

impl Project {
    pub fn grid(&self) -> Grid {
        self.grid
    }

    pub fn set_grid(&mut self, grid: Grid) -> bool {
        set_reporting_change(&mut self.grid, grid)
    }
}
