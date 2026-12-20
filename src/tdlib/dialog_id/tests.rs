use super::*;

#[test]
fn get_type_reads_the_kind_of_chat_from_the_range_of_its_id() {
    let cases: &[(&str, i64, DialogType)] = &[
        ("zero", 0, DialogType::None),
        ("the first user", 1, DialogType::User),
        ("the last user", 1099511627775, DialogType::User),
        ("past the last user", 1099511627776, DialogType::None),
        ("the first basic group", -1, DialogType::Chat),
        ("the last basic group", -999999999999, DialogType::Chat),
        ("the zero channel", -1000000000000, DialogType::SecretChat),
        ("the first channel", -1000000000001, DialogType::Channel),
        ("the last channel", -1997852516352, DialogType::Channel),
        (
            "past the last channel",
            -1997852516353,
            DialogType::SecretChat,
        ),
        ("the zero secret chat", -2000000000000, DialogType::Channel),
        (
            "the last secret chat",
            -2002147483648,
            DialogType::SecretChat,
        ),
        (
            "past the last secret chat",
            -2002147483649,
            DialogType::Channel,
        ),
        ("the last monoforum", -4000000000000, DialogType::Channel),
        ("past the last monoforum", -4000000000001, DialogType::None),
        ("the least ID", i64::MIN, DialogType::None),
        ("the greatest ID", i64::MAX, DialogType::None),
    ];
    for (case, id, expected) in cases {
        assert_eq!(DialogId { id: *id }.get_type(), *expected, "{case}");
    }
}

#[test]
fn a_dialog_id_from_a_user_id_is_valid_where_the_user_id_is() {
    let cases: &[(&str, i64, bool)] = &[
        ("a valid user", 1234567890, true),
        ("zero", 0, false),
        ("a negative ID", -1, false),
        ("past the last user", 1099511627776, false),
    ];
    for (case, user_id, expected) in cases {
        let dialog_id = DialogId::from(UserId::new(*user_id));
        assert_eq!(dialog_id.is_valid(), *expected, "{case}");
    }
}
