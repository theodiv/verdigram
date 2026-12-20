// Ported from td/telegram/FormattedDate.h and td/telegram/FormattedDate.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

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
}

// Ported from td/telegram/FormattedDate.cpp,
// operator==(const FormattedDate &lhs, const FormattedDate &rhs).
impl PartialEq for FormattedDate {
    fn eq(&self, other: &Self) -> bool {
        self.date == other.date && self.date_flags == other.date_flags
    }
}
