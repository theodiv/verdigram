use crate::support::entities::draw_entities;
use crate::support::fields::draw_fields;
use crate::support::markup::draw_markups;
use crate::{Drawn, compare, count, seeds};

#[test]
#[ignore = "runs the pinned telegram-bot-api"]
fn check_gives_each_generated_request_the_verdict_of_the_pinned_server() {
    for seed in seeds() {
        compare("sendMessage", draw_requests(seed, count()), seed);
    }
}

fn draw_requests(seed: u64, count: usize) -> Vec<Drawn> {
    let (fields, parse_modes): (Vec<Vec<u8>>, Vec<Vec<u8>>) = draw_fields(seed, count)
        .into_iter()
        .zip(draw_markups(seed, count))
        .map(|(field, markup)| {
            markup.map_or((field, Vec::new()), |markup| {
                (markup.field, markup.parse_mode)
            })
        })
        .unzip();
    let entities = draw_entities(seed, &fields);
    fields
        .into_iter()
        .zip(parse_modes)
        .zip(entities)
        .map(|((field, parse_mode), entities)| Drawn {
            field,
            parse_mode,
            entities,
        })
        .collect()
}
