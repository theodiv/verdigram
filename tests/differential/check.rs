use crate::support::fields::draw_fields;
use crate::{compare, count, seeds};

#[test]
#[ignore = "runs the pinned telegram-bot-api"]
fn check_gives_each_generated_text_the_verdict_of_the_pinned_server() {
    for seed in seeds() {
        compare("sendMessage", &draw_fields(seed, count()), seed);
    }
}
