// Ported from td/telegram/FormattedDate.h and td/telegram/FormattedDate.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::td_api::{DateTimeFormattingType, DateTimePartPrecision};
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

    // Ported from td/telegram/FormattedDate.cpp,
    // FormattedDate::FormattedDate(int32 date, int32 date_flags).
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
}

// Ported from td/telegram/FormattedDate.cpp,
// operator==(const FormattedDate &lhs, const FormattedDate &rhs).
impl PartialEq for FormattedDate {
    fn eq(&self, other: &Self) -> bool {
        self.date == other.date && self.date_flags == other.date_flags
    }
}
