use crate::support::entities::draw_entities;
use crate::support::fields::{Random, draw_fields};
use crate::support::markup::draw_markups;
use crate::{Drawn, compare, count, seeds};

const METHODS: [&str; 16] = [
    "sendMessage",
    "editMessageText",
    "editEphemeralMessageText",
    "sendAnimation",
    "sendAudio",
    "sendDocument",
    "sendLivePhoto",
    "sendPhoto",
    "sendVideo",
    "sendVoice",
    "sendPaidMedia",
    "sendWidget",
    "sendSharedWidget",
    "copyMessage",
    "editMessageCaption",
    "editEphemeralMessageCaption",
];

#[test]
#[ignore = "runs the pinned telegram-bot-api"]
fn check_gives_each_generated_request_the_verdict_of_the_pinned_server() {
    for seed in seeds() {
        compare(draw_requests(seed, count()), seed);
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
    // A stream of its own, so the requests other parts stay as their own
    // streams draw them.
    let mut methods = Random(seed.rotate_left(16));
    fields
        .into_iter()
        .zip(parse_modes)
        .zip(entities)
        .map(|((field, parse_mode), entities)| Drawn {
            method: methods.pick(&METHODS),
            field,
            parse_mode,
            entities,
        })
        .collect()
}
