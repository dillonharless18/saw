use std::fmt;

pub const BACKUPS_FOLDER: &str = "Backups";

pub const BACKUPS_KEPT: usize = 10;

const SECONDS_IN_A_DAY: i64 = 86_400;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalTime {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl LocalTime {
    pub fn at(unix_seconds: i64, offset_seconds: i64) -> LocalTime {
        let local = unix_seconds + offset_seconds;
        let (days, of_day) = (local.div_euclid(SECONDS_IN_A_DAY), local.rem_euclid(SECONDS_IN_A_DAY));
        let (year, month, day) = civil_from_days(days);
        let of_day = of_day as u32;
        LocalTime { year, month, day, hour: of_day / 3_600, minute: of_day / 60 % 60, second: of_day % 60 }
    }

    pub fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn read(date: &str, time: &str) -> Option<LocalTime> {
        let [year, month, day] = numbers_split::<3>(date, '-')?;
        let [hour, minute, second] = numbers_split::<3>(time, '.')?;
        let at = LocalTime { year: year.into(), month, day, hour, minute, second };
        at.makes_sense().then_some(at)
    }

    fn makes_sense(&self) -> bool {
        (1..=12).contains(&self.month) && (1..=31).contains(&self.day) && self.hour < 24 && self.minute < 60 && self.second < 60
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_from_march + 2) / 5 + 1) as u32;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn number(text: &str) -> Option<u32> {
    text.chars().all(|c| c.is_ascii_digit()).then(|| text.parse().ok()).flatten()
}

fn numbers_split<const N: usize>(text: &str, between: char) -> Option<[u32; N]> {
    let parts: Vec<u32> = text.split(between).map(number).collect::<Option<_>>()?;
    parts.try_into().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BackupName {
    at: LocalTime,
    nth: u32,
}

impl BackupName {
    pub fn read(name: &str) -> Option<BackupName> {
        let mut parts = name.split(' ');
        let at = LocalTime::read(parts.next()?, parts.next()?)?;
        let nth = match parts.next() {
            None => 1,
            Some(nth) => number(nth).filter(|nth| *nth >= 2)?,
        };
        parts.next().is_none().then_some(BackupName { at, nth })
    }

    pub fn at(&self) -> LocalTime {
        self.at
    }

    pub fn label(&self) -> String {
        let LocalTime { year, month, day, hour, minute, second } = self.at;
        let (hour_on_the_clock, half) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            _ => (hour - 12, "PM"),
        };
        let said = format!("{} {day}, {year} at {hour_on_the_clock}:{minute:02}:{second:02} {half}", MONTHS[month as usize - 1]);
        match self.nth {
            1 => said,
            nth => format!("{said} ({nth})"),
        }
    }
}

impl fmt::Display for BackupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let LocalTime { year, month, day, hour, minute, second } = self.at;
        write!(f, "{year:04}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}")?;
        match self.nth {
            1 => Ok(()),
            nth => write!(f, " {nth}"),
        }
    }
}

pub fn backup_name_free(at: LocalTime, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|nth| BackupName { at, nth }.to_string())
        .find(|name| !taken(name))
        .expect("some number is free")
}

pub fn backups_newest_first<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut read: Vec<(BackupName, &str)> = names.into_iter().filter_map(|name| Some((BackupName::read(name)?, name))).collect();
    read.sort_by_key(|one| std::cmp::Reverse(one.0));
    read.into_iter().map(|(_, name)| name.to_string()).collect()
}

pub fn backups_beyond_kept<'a>(names: impl IntoIterator<Item = &'a str>, made: &str) -> Vec<String> {
    let mut others: Vec<String> = backups_newest_first(names).into_iter().filter(|name| name != made).collect();
    others.split_off((BACKUPS_KEPT - 1).min(others.len()))
}

pub fn backup_label(name: &str) -> Option<String> {
    BackupName::read(name).map(|read| read.label())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_17_2026_14_03_22_UTC: i64 = 1_797_516_202;

    fn at(unix_seconds: i64) -> LocalTime {
        LocalTime::at(unix_seconds, 0)
    }

    #[test]
    fn a_backup_is_named_by_its_local_date_and_time_with_dots_between_the_hours_minutes_and_seconds() {
        assert_eq!(backup_name_free(at(DEC_17_2026_14_03_22_UTC), |_| false), "2026-12-17 14.03.22");
        assert_eq!(backup_name_free(LocalTime::at(DEC_17_2026_14_03_22_UTC, -8 * 3_600), |_| false), "2026-12-17 06.03.22");
        assert_eq!(backup_name_free(LocalTime::at(DEC_17_2026_14_03_22_UTC, 10 * 3_600), |_| false), "2026-12-18 00.03.22");
    }

    #[test]
    fn dates_are_right_across_years_leap_days_and_before_1970() {
        assert_eq!(backup_name_free(at(0), |_| false), "1970-01-01 00.00.00");
        assert_eq!(backup_name_free(at(951_782_400), |_| false), "2000-02-29 00.00.00");
        assert_eq!(backup_name_free(at(-1), |_| false), "1969-12-31 23.59.59");
        assert_eq!(backup_name_free(at(1_798_761_599), |_| false), "2026-12-31 23.59.59");
    }

    #[test]
    fn a_local_time_gives_its_date_with_dashes() {
        assert_eq!(at(DEC_17_2026_14_03_22_UTC).date(), "2026-12-17");
        assert_eq!(LocalTime::at(DEC_17_2026_14_03_22_UTC, 10 * 3_600).date(), "2026-12-18");
        assert_eq!(at(951_782_400).date(), "2000-02-29");
    }

    #[test]
    fn a_second_backup_in_the_same_second_is_numbered() {
        let taken = ["2026-12-17 14.03.22", "2026-12-17 14.03.22 2"];
        assert_eq!(backup_name_free(at(DEC_17_2026_14_03_22_UTC), |name| taken.contains(&name)), "2026-12-17 14.03.22 3");
    }

    #[test]
    fn backups_are_listed_newest_first_and_numbered_ones_after_their_first() {
        let names = ["2026-12-17 14.03.22 2", "2025-01-01 00.00.00", "2026-12-17 14.03.22 10", "2026-12-17 14.03.22", "2026-12-17 09.00.00"];
        assert_eq!(
            backups_newest_first(names),
            ["2026-12-17 14.03.22 10", "2026-12-17 14.03.22 2", "2026-12-17 14.03.22", "2026-12-17 09.00.00", "2025-01-01 00.00.00"]
        );
    }

    #[test]
    fn only_names_that_read_as_backups_are_listed() {
        let names = ["notes.txt", "2026-12-17 14.03.22.saving", "2026-13-17 14.03.22", "2026-12-17 14:03:22", "2026-12-17 14.03.22 1", "2026-12-17 14.03.22 x", "../2026-12-17 14.03.22", "2026-12-17 14.03.22"];
        assert_eq!(backups_newest_first(names), ["2026-12-17 14.03.22"]);
    }

    #[test]
    fn the_newest_ten_are_kept_and_the_older_ones_go() {
        let names: Vec<String> = (0..12).map(|n| backup_name_free(at(DEC_17_2026_14_03_22_UTC + n * 60), |_| false)).collect();
        assert_eq!(backups_beyond_kept(names.iter().map(String::as_str), &names[11]), [names[1].clone(), names[0].clone()]);
        assert_eq!(backups_beyond_kept(names[..10].iter().map(String::as_str), &names[9]), Vec::<String>::new());
    }

    #[test]
    fn the_backup_just_made_is_kept_even_when_its_name_is_the_oldest() {
        let names: Vec<String> = (0..11).map(|n| backup_name_free(at(DEC_17_2026_14_03_22_UTC + n * 60), |_| false)).collect();
        assert_eq!(backups_beyond_kept(names.iter().map(String::as_str), &names[0]), [names[1].clone()]);
        assert_eq!(BACKUPS_KEPT, 10);
    }

    #[test]
    fn a_backup_is_labelled_as_a_mac_menu_says_a_date_and_time() {
        assert_eq!(backup_label("2026-12-17 14.03.22").as_deref(), Some("Dec 17, 2026 at 2:03:22 PM"));
        assert_eq!(backup_label("2026-01-05 00.07.09").as_deref(), Some("Jan 5, 2026 at 12:07:09 AM"));
        assert_eq!(backup_label("2026-06-30 12.00.00 2").as_deref(), Some("Jun 30, 2026 at 12:00:00 PM (2)"));
        assert_eq!(backup_label("notes"), None);
    }
}
