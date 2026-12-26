use super::*;

// The formats in the order the server's form gives them: relative, short time,
// long time, short date, long date, and day of the week.
type Formats = [bool; 6];

fn with_formats(date: i32, formats: Formats) -> FormattedDate {
    let [
        relative,
        short_time,
        long_time,
        short_date,
        long_date,
        day_of_week,
    ] = formats;
    FormattedDate::with_formats(
        date,
        relative,
        short_time,
        long_time,
        short_date,
        long_date,
        day_of_week,
    )
}

#[test]
fn a_date_from_the_servers_form_takes_one_precision_for_each_part() {
    let cases: &[(&str, Formats, i32)] = &[
        ("no format", [false; 6], 0),
        ("relative", [true, false, false, false, false, false], 1),
        ("relative over every other format", [true; 6], 1),
        ("a short time", [false, true, false, false, false, false], 2),
        ("a long time", [false, false, true, false, false, false], 4),
        (
            "a short time over a long one",
            [false, true, true, false, false, false],
            2,
        ),
        ("a short date", [false, false, false, true, false, false], 8),
        ("a long date", [false, false, false, false, true, false], 16),
        (
            "a short date over a long one",
            [false, false, false, true, true, false],
            8,
        ),
        (
            "the day of the week",
            [false, false, false, false, false, true],
            32,
        ),
        (
            "a long time, a long date, and the day of the week",
            [false, false, true, false, true, true],
            52,
        ),
    ];
    for (case, formats, date_flags) in cases {
        assert_eq!(
            with_formats(12345, *formats),
            FormattedDate::new(12345, *date_flags),
            "{case}"
        );
    }
}

#[test]
fn a_formatting_type_object_gives_each_part_its_precision() {
    let cases: &[(&str, i32, Option<DateTimeFormattingType>)] = &[
        ("no flag", 0, None),
        (
            "relative",
            1,
            Some(DateTimeFormattingType::DateTimeFormattingTypeRelative),
        ),
        (
            "a short time",
            2,
            Some(DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
                time_precision: Some(DateTimePartPrecision::DateTimePartPrecisionShort),
                date_precision: Some(DateTimePartPrecision::DateTimePartPrecisionNone),
                show_day_of_week: false,
            }),
        ),
        (
            "a long date and the day of the week",
            48,
            Some(DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
                time_precision: Some(DateTimePartPrecision::DateTimePartPrecisionNone),
                date_precision: Some(DateTimePartPrecision::DateTimePartPrecisionLong),
                show_day_of_week: true,
            }),
        ),
        (
            "a long time and a short date",
            12,
            Some(DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
                time_precision: Some(DateTimePartPrecision::DateTimePartPrecisionLong),
                date_precision: Some(DateTimePartPrecision::DateTimePartPrecisionShort),
                show_day_of_week: false,
            }),
        ),
    ];
    for (case, date_flags, expected) in cases {
        let date = FormattedDate::new(12345, *date_flags);
        assert_eq!(
            date.get_date_time_formatting_type_object(),
            *expected,
            "{case}"
        );
    }
}

#[test]
fn a_dates_entity_for_the_server_carries_its_flags() {
    let cases: &[(&str, i32, Formats)] = &[
        ("no flag", 0, [false; 6]),
        ("relative", 1, [true, false, false, false, false, false]),
        ("a short time", 2, [false, true, false, false, false, false]),
        ("a long time", 4, [false, false, true, false, false, false]),
        ("a short date", 8, [false, false, false, true, false, false]),
        ("a long date", 16, [false, false, false, false, true, false]),
        (
            "the day of the week",
            32,
            [false, false, false, false, false, true],
        ),
    ];
    for (case, date_flags, formats) in cases {
        let [
            relative,
            short_time,
            long_time,
            short_date,
            long_date,
            day_of_week,
        ] = *formats;
        assert_eq!(
            FormattedDate::new(12345, *date_flags).get_input_message_entity_formatted_date(3, 5),
            telegram_api::MessageEntity::MessageEntityFormattedDate {
                relative,
                short_time,
                long_time,
                short_date,
                long_date,
                day_of_week,
                offset: 3,
                length: 5,
                date: 12345,
            },
            "{case}"
        );
    }
}

#[test]
fn a_format_string_takes_each_letters_flag_and_refuses_any_other_letter() {
    let cases: &[(&str, &[u8], i32)] = &[
        ("the relative letter in lower case", b"r", 1),
        ("both time letters, neither over the other", b"tT", 6),
        ("both date letters, neither over the other", b"dD", 24),
    ];
    for (case, format, date_flags) in cases {
        let date = FormattedDate::get_formatted_date_from_format(25, format)
            .unwrap_or_else(|err| panic!("{case}: {err:?}"));
        assert_eq!(date, FormattedDate::new(25, *date_flags), "{case}");
    }

    let refused: &[(&str, &[u8])] = &[
        ("the relative letter beside another", b"rt"),
        ("a letter of no format", b"x"),
    ];
    for (case, format) in refused {
        let err = FormattedDate::get_formatted_date_from_format(25, format).expect_err(case);
        assert_eq!(
            (err.code(), err.message()),
            (400, b"Invalid date format used".as_slice()),
            "{case}"
        );
    }
}
