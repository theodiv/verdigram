use super::*;

#[test]
fn get_input_user_answers_the_bot_itself_or_any_valid_user() {
    let user_manager = UserManager {
        my_id: UserId::new(42),
    };
    let cases: &[(&str, i64, InputUser)] = &[
        ("the bot itself", 42, InputUser::InputUserSelf),
        (
            "another user",
            7,
            InputUser::InputUser {
                user_id: 7,
                access_hash: 0,
            },
        ),
    ];
    for (case, user_id, expected) in cases {
        let input_user = user_manager
            .get_input_user(UserId::new(*user_id))
            .expect(case);
        assert_eq!(input_user, *expected, "{case}");
    }
}

#[test]
fn get_input_user_refuses_an_invalid_user_that_is_not_the_bot() {
    let user_manager = UserManager {
        my_id: UserId::new(42),
    };
    for user_id in [0, -1, 1099511627776] {
        let status = user_manager
            .get_input_user(UserId::new(user_id))
            .expect_err("an invalid user");
        assert_eq!(
            (status.code(), status.message()),
            (400, b"User not found".as_slice()),
            "{user_id}"
        );
    }
}

#[test]
fn get_input_user_answers_the_bot_itself_for_its_own_id_unset() {
    let user_manager = UserManager {
        my_id: UserId::default(),
    };
    let input_user = user_manager
        .get_input_user(UserId::new(0))
        .expect("the bot's own ID");
    assert_eq!(input_user, InputUser::InputUserSelf);
}
