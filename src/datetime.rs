use crate::{Result, Tag};
use alloc::format;
#[cfg(not(feature = "std"))]
use alloc::string::ToString;
use core::fmt;
#[cfg(feature = "datetime")]
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub enum ASN1TimeZone {
    /// No timezone provided
    Undefined,
    /// Coordinated universal time
    Z,
    /// Local zone, with offset to coordinated universal time
    ///
    /// `(offset_hour, offset_minute)`
    Offset(i8, i8),
}

#[derive(Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub struct ASN1DateTime {
    pub year: u32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub millisecond: Option<u16>,
    pub tz: ASN1TimeZone,
}

impl ASN1DateTime {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        year: u32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        millisecond: Option<u16>,
        tz: ASN1TimeZone,
    ) -> Self {
        ASN1DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            millisecond,
            tz,
        }
    }

    /// Return the same date and time, expressed in Coordinated universal time (UTC)
    ///
    /// Objects without offset are returned unmodified. Returns `None` if the year is out of range.
    pub(crate) fn to_utc(&self) -> Option<Self> {
        let mut dt = self.clone();
        if let ASN1TimeZone::Offset(hh, mm) = self.tz {
            // if signs differ, sign of hours is used
            let offset = match hh {
                0 => i32::from(mm),
                _ => i32::from(hh.signum()) * (i32::from(hh).abs() * 60 + i32::from(mm).abs()),
            };
            let minutes = i32::from(self.hour) * 60 + i32::from(self.minute) - offset;
            dt.hour = (minutes.rem_euclid(24 * 60) / 60) as u8;
            dt.minute = (minutes.rem_euclid(24 * 60) % 60) as u8;
            dt.add_days(minutes.div_euclid(24 * 60))?;
            dt.tz = ASN1TimeZone::Z;
        }
        Some(dt)
    }

    /// Add (or subtract) a small number of days. Returns `None` if the year is out of range.
    fn add_days(&mut self, days: i32) -> Option<()> {
        for _ in 0..days {
            if self.day < days_in_month(self.year, self.month) {
                self.day += 1;
            } else if self.month < 12 {
                self.month += 1;
                self.day = 1;
            } else {
                self.year = self.year.checked_add(1)?;
                self.month = 1;
                self.day = 1;
            }
        }
        for _ in days..0 {
            if self.day > 1 {
                self.day -= 1;
            } else {
                if self.month > 1 {
                    self.month -= 1;
                } else {
                    self.year = self.year.checked_sub(1)?;
                    self.month = 12;
                }
                self.day = days_in_month(self.year, self.month);
            }
        }
        Some(())
    }

    #[cfg(feature = "datetime")]
    fn to_time_datetime(
        &self,
    ) -> core::result::Result<OffsetDateTime, time::error::ComponentRange> {
        use std::convert::TryFrom;
        use time::{Date, Month, PrimitiveDateTime, Time, UtcOffset};

        let month = Month::try_from(self.month)?;
        let date = Date::from_calendar_date(self.year as i32, month, self.day)?;
        let time = Time::from_hms_milli(
            self.hour,
            self.minute,
            self.second,
            self.millisecond.unwrap_or(0),
        )?;
        let primitive_date = PrimitiveDateTime::new(date, time);
        let offset = match self.tz {
            ASN1TimeZone::Offset(h, m) => UtcOffset::from_hms(h, m, 0)?,
            ASN1TimeZone::Undefined | ASN1TimeZone::Z => UtcOffset::UTC,
        };
        Ok(primitive_date.assume_offset(offset))
    }

    #[cfg(feature = "datetime")]
    pub fn to_datetime(&self) -> Result<OffsetDateTime> {
        use crate::Error;

        self.to_time_datetime().map_err(|_| Error::InvalidDateTime)
    }
}

impl fmt::Display for ASN1DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let dt = self.to_utc().unwrap_or_else(|| self.clone());
        let fractional = match dt.millisecond {
            None => "".to_string(),
            Some(v) => format!(".{v:03}"),
        };
        write!(
            f,
            "{:04}{:02}{:02}{:02}{:02}{:02}{}Z",
            dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second, fractional,
        )
    }
}

fn days_in_month(year: u32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Decode a time differential (after the sign): `hhmm`
pub(crate) fn decode_offset(tag: Tag, negative: bool, hhmm: [u8; 4]) -> Result<ASN1TimeZone> {
    let hh = decode_decimal(tag, hhmm[0], hhmm[1])? as i8;
    let mm = decode_decimal(tag, hhmm[2], hhmm[3])? as i8;
    let tz = match (negative, hh) {
        (false, _) => ASN1TimeZone::Offset(hh, mm),
        // hours cannot hold the sign
        (true, 0) => ASN1TimeZone::Offset(0, -mm),
        (true, _) => ASN1TimeZone::Offset(-hh, mm),
    };
    Ok(tz)
}

/// Return the sign, and the absolute values of hours and minutes, of a time differential
pub(crate) fn split_offset(hh: i8, mm: i8) -> (char, u8, u8) {
    let negative = hh < 0 || (hh == 0 && mm < 0);
    let sign = if negative { '-' } else { '+' };
    (sign, hh.unsigned_abs(), mm.unsigned_abs())
}

/// Decode 2-digit decimal value
pub(crate) fn decode_decimal(tag: Tag, hi: u8, lo: u8) -> Result<u8> {
    if hi.is_ascii_digit() && lo.is_ascii_digit() {
        Ok((hi - b'0') * 10 + (lo - b'0'))
    } else {
        Err(tag.invalid_value("expected digit"))
    }
}

#[cfg(test)]
mod tests {
    use super::{ASN1DateTime, ASN1TimeZone};

    fn utc(dt: (u32, u8, u8, u8, u8), hh: i8, mm: i8) -> (u32, u8, u8, u8, u8) {
        let (year, month, day, hour, minute) = dt;
        let tz = ASN1TimeZone::Offset(hh, mm);
        let dt = ASN1DateTime::new(year, month, day, hour, minute, 0, None, tz)
            .to_utc()
            .expect("year out of range");
        assert_eq!(dt.tz, ASN1TimeZone::Z);
        (dt.year, dt.month, dt.day, dt.hour, dt.minute)
    }

    #[test]
    fn datetime_to_utc() {
        assert_eq!(utc((2024, 5, 6, 12, 0), 2, 30), (2024, 5, 6, 9, 30));
        assert_eq!(utc((2024, 5, 6, 12, 0), -2, 30), (2024, 5, 6, 14, 30));
        assert_eq!(utc((2024, 5, 6, 12, 0), 0, -30), (2024, 5, 6, 12, 30));
        // changes of day, month and year
        assert_eq!(utc((2024, 3, 1, 0, 30), 1, 0), (2024, 2, 29, 23, 30));
        assert_eq!(utc((2023, 3, 1, 0, 30), 1, 0), (2023, 2, 28, 23, 30));
        assert_eq!(utc((2100, 3, 1, 0, 30), 1, 0), (2100, 2, 28, 23, 30));
        assert_eq!(utc((2024, 1, 1, 0, 0), 0, 1), (2023, 12, 31, 23, 59));
        assert_eq!(utc((2023, 12, 31, 23, 0), -1, 0), (2024, 1, 1, 0, 0));
        assert_eq!(utc((2024, 4, 30, 23, 0), -1, 0), (2024, 5, 1, 0, 0));
    }

    #[test]
    fn datetime_to_utc_out_of_range() {
        let tz = ASN1TimeZone::Offset(1, 0);
        let dt = ASN1DateTime::new(0, 1, 1, 0, 0, 0, None, tz);
        assert_eq!(dt.to_utc(), None);
        // invalid values must not panic
        let tz = ASN1TimeZone::Offset(99, 99);
        let dt = ASN1DateTime::new(0, 0, 0, 0, 0, 0, None, tz);
        assert_eq!(dt.to_utc(), None);
        let tz = ASN1TimeZone::Offset(-128, -128);
        let dt = ASN1DateTime::new(u32::MAX, 255, 255, 255, 255, 255, None, tz);
        assert_eq!(dt.to_utc(), None);
    }

    #[cfg(feature = "std")]
    #[test]
    fn datetime_display() {
        let tz = ASN1TimeZone::Offset(1, 0);
        let dt = ASN1DateTime::new(2024, 1, 1, 0, 0, 0, Some(5), tz);
        assert_eq!(dt.to_string(), "20231231230000.005Z");
    }
}
