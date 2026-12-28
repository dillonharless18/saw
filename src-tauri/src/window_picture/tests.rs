use super::*;

const WINDOW: NSSize = NSSize::new(1200.0, 800.0);

fn sized(width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::ZERO, NSSize::new(width, height))
}

#[test]
fn a_web_view_nothing_covers_is_pictured_whole() {
    assert_eq!(page_rect(WINDOW, NO_INSETS), sized(1200.0, 800.0));
}

#[test]
fn the_part_a_title_bar_covers_is_left_out_of_the_picture() {
    let title_bar = NSEdgeInsets { top: 32.0, ..NO_INSETS };

    assert_eq!(page_rect(WINDOW, title_bar), sized(1200.0, 768.0));
}

#[test]
fn a_taller_title_bar_or_a_window_of_another_size_is_followed() {
    let toolbar = NSEdgeInsets { top: 52.0, ..NO_INSETS };

    assert_eq!(page_rect(NSSize::new(1512.0, 945.0), toolbar), sized(1512.0, 893.0));
}

#[test]
fn the_picture_starts_at_the_page_s_corner_whatever_covers_each_side() {
    let all_round = NSEdgeInsets { top: 10.0, left: 20.0, bottom: 30.0, right: 40.0 };

    assert_eq!(page_rect(WINDOW, all_round), sized(1140.0, 760.0));
}

#[test]
fn insets_larger_than_the_web_view_leave_an_empty_picture_rather_than_a_negative_one() {
    let swamped = NSEdgeInsets { top: 500.0, left: 700.0, bottom: 500.0, right: 700.0 };

    assert_eq!(page_rect(WINDOW, swamped), sized(0.0, 0.0));
}
