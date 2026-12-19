pub const ON_A_SIDE_WITHIN_DB: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides {
    pub left: f64,
    pub right: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    Left,
    Right,
    Both,
}

pub fn averaged(powers: impl IntoIterator<Item = Sides>) -> Sides {
    let (sum, count) = powers.into_iter().fold((Sides::default(), 0usize), |(sum, count), each| (Sides { left: sum.left + each.left, right: sum.right + each.right }, count + 1));
    let count = count.max(1) as f64;
    Sides { left: sum.left / count, right: sum.right / count }
}

fn within_the_margin_of(side: f64, louder: f64) -> bool {
    side >= louder * 10f64.powf(-ON_A_SIDE_WITHIN_DB / 10.0)
}

pub fn on_a_side(power: Sides) -> Placed {
    if !within_the_margin_of(power.right, power.left) {
        Placed::Left
    } else if !within_the_margin_of(power.left, power.right) {
        Placed::Right
    } else {
        Placed::Both
    }
}

pub fn apart(one: Placed, other: Placed) -> bool {
    matches!((one, other), (Placed::Left, Placed::Right) | (Placed::Right, Placed::Left))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_down(db: f64) -> f64 {
        10f64.powf(-db / 10.0)
    }

    #[test]
    fn a_side_within_6_db_of_the_louder_side_counts_so_the_part_is_on_both() {
        assert_eq!(on_a_side(Sides { left: 1.0, right: 1.0 }), Placed::Both);
        assert_eq!(on_a_side(Sides { left: 1.0, right: db_down(5.9) }), Placed::Both);
        assert_eq!(on_a_side(Sides { left: db_down(5.9), right: 1.0 }), Placed::Both);
    }

    #[test]
    fn a_side_past_6_db_down_does_not_so_the_part_is_on_one_side_only() {
        assert_eq!(on_a_side(Sides { left: 1.0, right: db_down(6.1) }), Placed::Left);
        assert_eq!(on_a_side(Sides { left: db_down(6.1), right: 1.0 }), Placed::Right);
        assert_eq!(on_a_side(Sides { left: 0.0, right: 1.0 }), Placed::Right);
    }

    #[test]
    fn silence_on_both_sides_is_on_both() {
        assert_eq!(on_a_side(Sides::default()), Placed::Both);
    }

    #[test]
    fn a_pair_is_apart_only_when_no_side_has_both() {
        assert!(apart(Placed::Left, Placed::Right));
        assert!(apart(Placed::Right, Placed::Left));
        for together in [(Placed::Left, Placed::Left), (Placed::Right, Placed::Right), (Placed::Both, Placed::Right), (Placed::Left, Placed::Both), (Placed::Both, Placed::Both)] {
            assert!(!apart(together.0, together.1), "{together:?}");
        }
    }

    #[test]
    fn the_sides_are_power_averaged() {
        assert_eq!(averaged([Sides { left: 1.0, right: 0.0 }, Sides { left: 3.0, right: 2.0 }]), Sides { left: 2.0, right: 1.0 });
    }
}
