pub fn starting_on<T>(sorted_by_tick: &[T], tick: u64, tick_of: impl Fn(&T) -> u64 + Copy) -> impl Iterator<Item = &T> {
    let first_starting_on_it = sorted_by_tick.partition_point(|item| tick_of(item) < tick);
    sorted_by_tick[first_starting_on_it..].iter().take_while(move |item| tick_of(item) == tick)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_items_starting_on_a_tick_are_those_of_that_tick_alone_in_their_order() {
        let items: [(u64, char); 5] = [(0, 'a'), (10, 'b'), (10, 'c'), (10, 'd'), (20, 'e')];
        let on_tick = |tick| starting_on(&items, tick, |&(t, _)| t).map(|&(_, name)| name).collect::<String>();

        assert_eq!([0, 5, 10, 20, 30].map(on_tick), ["a", "", "bcd", "e", ""]);
    }
}
