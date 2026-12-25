/// Days since year 0 for a game date (`2303.02.14`). Every month has 30 days, as in the game.
pub fn day(date: &str) -> Option<i64> {
    let mut it = date.trim().split('.').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    (it.next().is_none() && (1..=12).contains(&m) && (1..=31).contains(&d))
        .then_some(y * 360 + (m - 1) * 30 + (d - 1))
}

/// The date of a [`day`].
pub(crate) fn date(day: i64) -> String {
    let (y, r) = (day.div_euclid(360), day.rem_euclid(360));
    format!("{y}.{:02}.{:02}", r / 30 + 1, r % 30 + 1)
}

#[cfg(test)]
mod tests {
    use super::{date, day};

    #[test]
    fn dates_order() {
        for d in ["2200.01.01", "2303.02.14", "2299.12.30"] {
            assert_eq!(date(day(d).unwrap()), d);
        }
        assert!(day("2303.02.14").unwrap() > day("2303.01.24").unwrap());
        assert_eq!(day("2201.01.01").unwrap() - day("2200.01.01").unwrap(), 360);
        for bad in ["", "2303", "2303.02", "2303.13.01", "2303.02.14.1", "x.y.z"] {
            assert_eq!(day(bad), None, "{bad}");
        }
    }
}
