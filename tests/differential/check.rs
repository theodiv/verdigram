use crate::support::entities::draw_entities;
use crate::support::fields::draw_fields;
use crate::{compare, count, seeds};

#[test]
#[ignore = "runs the pinned telegram-bot-api"]
fn check_gives_each_generated_request_the_verdict_of_the_pinned_server() {
    for seed in seeds() {
        let fields = draw_fields(seed, count());
        let entities = draw_entities(seed, &fields);
        compare("sendMessage", fields, entities, seed);
    }
}
