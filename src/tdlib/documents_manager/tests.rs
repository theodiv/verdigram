use super::*;

use crate::tdlib::telegram_api::DocumentAttribute::{
    DocumentAttributeAnimated, DocumentAttributeAudio, DocumentAttributeVideo,
};

fn document_type(attributes: Vec<telegram_api::DocumentAttribute>) -> Type {
    DocumentsManager
        .on_get_document(RemoteDocument::from(telegram_api::Document::Document {
            attributes,
        }))
        .r#type
}

#[test]
fn on_get_document_ranks_animated_over_video_over_audio() {
    let cases = [
        (
            "a video with an audio attribute",
            vec![
                DocumentAttributeVideo,
                DocumentAttributeAudio { voice: true },
            ],
            Type::Video,
        ),
        (
            "an animated audio",
            vec![
                DocumentAttributeAudio { voice: false },
                DocumentAttributeAnimated,
            ],
            Type::Animation,
        ),
        (
            "an animated video with an audio attribute",
            vec![
                DocumentAttributeAudio { voice: true },
                DocumentAttributeVideo,
                DocumentAttributeAnimated,
            ],
            Type::Animation,
        ),
    ];
    for (case, attributes, expected) in cases {
        assert_eq!(document_type(attributes), expected, "{case}");
    }
}

#[test]
fn on_get_document_reads_a_document_left_with_two_type_attributes_as_general() {
    let cases = [
        (
            "two animated attributes",
            vec![DocumentAttributeAnimated, DocumentAttributeAnimated],
        ),
        (
            "two audio attributes",
            vec![
                DocumentAttributeAudio { voice: false },
                DocumentAttributeAudio { voice: true },
            ],
        ),
        (
            "two video attributes",
            vec![DocumentAttributeVideo, DocumentAttributeVideo],
        ),
    ];
    for (case, attributes) in cases {
        assert_eq!(document_type(attributes), Type::General, "{case}");
    }
}
