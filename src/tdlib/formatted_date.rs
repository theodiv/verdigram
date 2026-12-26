// Ported from td/telegram/FormattedDate.h and td/telegram/FormattedDate.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::td_api::{DateTimeFormattingType, DateTimePartPrecision};
use crate::tdlib::telegram_api;
use crate::tdutils::status::{Result, Status};

// Ported from td/telegram/FormattedDate.h, FormattedDate::DateFlags.
enum DateFlags {
    Relative = 1,
    ShortTime = 2,
    LongTime = 4,
    ShortDate = 8,
    LongDate = 16,
    DayOfWeek = 32,
}

// Ported from td/telegram/FormattedDate.h, FormattedDate.
#[derive(Clone, Debug, Default)]
pub(crate) struct FormattedDate {
    date: i32,
    date_flags: i32,
}

impl FormattedDate {
    // Ported from td/telegram/FormattedDate.h, FormattedDate::is_valid().
    pub(crate) fn is_valid(&self) -> bool {
        self.date > 0
    }

    // Ported from td/telegram/FormattedDate.h, FormattedDate::get_date().
    pub(crate) fn get_date(&self) -> i32 {
        self.date
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::FormattedDate(int32 date, bool relative, bool short_time,
    //     bool long_time, bool short_date, bool long_date, bool day_of_week).
    pub(crate) fn with_formats(
        date: i32,
        relative: bool,
        short_time: bool,
        long_time: bool,
        short_date: bool,
        long_date: bool,
        day_of_week: bool,
    ) -> Self {
        let mut date_flags = 0;
        if relative {
            date_flags = DateFlags::Relative as i32;
        } else {
            if short_time {
                date_flags |= DateFlags::ShortTime as i32;
            } else if long_time {
                date_flags |= DateFlags::LongTime as i32;
            }
            if short_date {
                date_flags |= DateFlags::ShortDate as i32;
            } else if long_date {
                date_flags |= DateFlags::LongDate as i32;
            }
            if day_of_week {
                date_flags |= DateFlags::DayOfWeek as i32;
            }
        }
        Self { date, date_flags }
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::FormattedDate(int32 date, int32 date_flags).
    #[cfg(test)]
    pub(crate) fn new(date: i32, date_flags: i32) -> Self {
        Self { date, date_flags }
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::get_formatted_date(int32 date,
    //     const td_api::object_ptr<td_api::DateTimeFormattingType> &type_ptr).
    pub(crate) fn get_formatted_date(
        date: i32,
        type_ptr: Option<&DateTimeFormattingType>,
    ) -> Result<Self> {
        if date <= 0 {
            return Err(Status::error(400, "Invalid date specified"));
        }
        let mut date_flags = 0;
        if let Some(r#type) = type_ptr {
            match r#type {
                DateTimeFormattingType::DateTimeFormattingTypeRelative => {
                    date_flags = DateFlags::Relative as i32;
                }
                DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
                    time_precision,
                    date_precision,
                    show_day_of_week,
                } => {
                    if let Some(time_precision) = time_precision {
                        match time_precision {
                            DateTimePartPrecision::DateTimePartPrecisionNone => {}
                            DateTimePartPrecision::DateTimePartPrecisionShort => {
                                date_flags |= DateFlags::ShortTime as i32;
                            }
                            DateTimePartPrecision::DateTimePartPrecisionLong => {
                                date_flags |= DateFlags::LongTime as i32;
                            }
                        }
                    }
                    if let Some(date_precision) = date_precision {
                        match date_precision {
                            DateTimePartPrecision::DateTimePartPrecisionNone => {}
                            DateTimePartPrecision::DateTimePartPrecisionShort => {
                                date_flags |= DateFlags::ShortDate as i32;
                            }
                            DateTimePartPrecision::DateTimePartPrecisionLong => {
                                date_flags |= DateFlags::LongDate as i32;
                            }
                        }
                    }
                    if *show_day_of_week {
                        date_flags |= DateFlags::DayOfWeek as i32;
                    }
                }
            }
        }

        Ok(Self { date, date_flags })
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::get_formatted_date(int32 date, const string &date_format).
    pub(crate) fn get_formatted_date_from_format(date: i32, date_format: &[u8]) -> Result<Self> {
        let date_flags = Self::get_date_flags(date_format)?;
        Ok(Self { date, date_flags })
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::get_date_flags().
    fn get_date_flags(date_format: &[u8]) -> Result<i32> {
        if date_format == b"r" || date_format == b"R" {
            return Ok(DateFlags::Relative as i32);
        }
        let mut date_flags = 0;
        for &c in date_format {
            match c {
                b't' => date_flags |= DateFlags::ShortTime as i32,
                b'T' => date_flags |= DateFlags::LongTime as i32,
                b'd' => date_flags |= DateFlags::ShortDate as i32,
                b'D' => date_flags |= DateFlags::LongDate as i32,
                b'w' | b'W' => date_flags |= DateFlags::DayOfWeek as i32,
                _ => return Err(Status::error(400, "Invalid date format used")),
            }
        }
        Ok(date_flags)
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::get_date_time_formatting_type_object().
    pub(crate) fn get_date_time_formatting_type_object(&self) -> Option<DateTimeFormattingType> {
        if self.date_flags == 0 {
            return None;
        }
        if (self.date_flags & DateFlags::Relative as i32) != 0 {
            return Some(DateTimeFormattingType::DateTimeFormattingTypeRelative);
        }
        let time_precision = if (self.date_flags & DateFlags::ShortTime as i32) != 0 {
            DateTimePartPrecision::DateTimePartPrecisionShort
        } else if (self.date_flags & DateFlags::LongTime as i32) != 0 {
            DateTimePartPrecision::DateTimePartPrecisionLong
        } else {
            DateTimePartPrecision::DateTimePartPrecisionNone
        };

        let date_precision = if (self.date_flags & DateFlags::ShortDate as i32) != 0 {
            DateTimePartPrecision::DateTimePartPrecisionShort
        } else if (self.date_flags & DateFlags::LongDate as i32) != 0 {
            DateTimePartPrecision::DateTimePartPrecisionLong
        } else {
            DateTimePartPrecision::DateTimePartPrecisionNone
        };
        let show_day_of_week = (self.date_flags & DateFlags::DayOfWeek as i32) != 0;
        Some(DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
            time_precision: Some(time_precision),
            date_precision: Some(date_precision),
            show_day_of_week,
        })
    }

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::get_input_message_entity_formatted_date().
    pub(crate) fn get_input_message_entity_formatted_date(
        &self,
        offset: i32,
        length: i32,
    ) -> telegram_api::MessageEntity {
        telegram_api::MessageEntity::MessageEntityFormattedDate {
            relative: (self.date_flags & DateFlags::Relative as i32) != 0,
            short_time: (self.date_flags & DateFlags::ShortTime as i32) != 0,
            long_time: (self.date_flags & DateFlags::LongTime as i32) != 0,
            short_date: (self.date_flags & DateFlags::ShortDate as i32) != 0,
            long_date: (self.date_flags & DateFlags::LongDate as i32) != 0,
            day_of_week: (self.date_flags & DateFlags::DayOfWeek as i32) != 0,
            offset,
            length,
            date: self.date,
        }
    }
}

// Ported from td/telegram/FormattedDate.cpp,
// operator==(const FormattedDate &lhs, const FormattedDate &rhs).
impl PartialEq for FormattedDate {
    fn eq(&self, other: &Self) -> bool {
        self.date == other.date && self.date_flags == other.date_flags
    }
}

#[cfg(test)]
mod tests;
