//! Months for the calendar page. Weekdays count from Monday, 0 to 6.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    pub day: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self { year: 2026, month: 1, day: 1 }
    }
}

/// What the calendar page shows. The words come from Windows, in the user's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calendar {
    pub today: Date,
    /// Months away from this one.
    pub away: i32,
    /// "Thursday, 31 December 2026"
    pub long: String,
    /// "December 2026"
    pub title: String,
    /// Short weekday names from Monday.
    pub names: Vec<String>,
    /// The weekday that weeks begin with.
    pub first: u32,
    /// A day of this month that was clicked.
    pub picked: Option<u32>,
    /// A bit for each day of this month with something on it.
    pub busy: u32,
    /// What there is on that day, or comes next.
    pub list: Vec<super::agenda::Entry>,
    /// Those that the list has no room for.
    pub more: usize,
}

pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Zeller's rule, shifted to start from Monday.
pub fn weekday(d: Date) -> u32 {
    let (m, y) = if d.month < 3 { (d.month as i32 + 12, d.year - 1) } else { (d.month as i32, d.year) };
    (d.day as i32 + 13 * (m + 1) / 5 + y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + 5).rem_euclid(7) as u32
}

/// ISO week number.
pub fn week(d: Date) -> u32 {
    let of_year = |d: Date| (1..d.month).map(|m| days_in(d.year, m)).sum::<u32>() + d.day;
    let weeks = |y: i32| if weekday(Date { year: y, month: 12, day: 31 }) == 3 || weekday(Date { year: y, month: 1, day: 1 }) == 3 { 53 } else { 52 };
    let w = (of_year(d) + 9 - weekday(d)) / 7;
    if w == 0 { weeks(d.year - 1) } else if w > weeks(d.year) { 1 } else { w }
}

impl Calendar {
    pub fn month(&self) -> (i32, u32) {
        let m = self.today.year * 12 + self.today.month as i32 - 1 + self.away;
        (m.div_euclid(12), m.rem_euclid(12) as u32 + 1)
    }

    /// Empty places before the first day.
    pub fn lead(&self) -> u32 {
        let (year, month) = self.month();
        (weekday(Date { year, month, day: 1 }) + 7 - self.first % 7) % 7
    }

    pub fn rows(&self) -> u32 {
        let (y, m) = self.month();
        (self.lead() + days_in(y, m)).div_ceil(7)
    }

    /// Weekday of a column.
    pub fn column(&self, i: u32) -> u32 {
        (self.first + i) % 7
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn d(year: i32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn weekdays_and_weeks() {
        assert_eq!([weekday(d(2026, 12, 31)), weekday(d(2000, 1, 1)), weekday(d(2024, 2, 29)), weekday(d(2026, 2, 1))], [3, 5, 3, 6]);
        assert_eq!([week(d(2026, 12, 31)), week(d(2027, 1, 1)), week(d(2025, 12, 29)), week(d(2024, 1, 1)), week(d(2021, 1, 3))], [53, 53, 1, 1, 53]);
    }

    #[test]
    fn months() {
        let mut c = Calendar { today: d(2026, 12, 31), ..Default::default() };
        assert_eq!((c.month(), c.lead(), c.rows()), ((2026, 12), 1, 5));
        c.first = 6; // Weeks that begin on Sunday.
        assert_eq!((c.lead(), c.column(0), c.column(1)), (2, 6, 0));
        c.away = 1;
        assert_eq!(c.month(), (2027, 1));
        c.away = -23;
        assert_eq!((c.month(), days_in(2025, 1)), ((2025, 1), 31));
        c = Calendar { today: d(2027, 2, 1), ..Default::default() };
        assert_eq!(c.rows(), 4);
    }
}
