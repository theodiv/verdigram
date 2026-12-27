// Ported from td/telegram/DocumentsManager.h and
// td/telegram/DocumentsManager.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::document::{Document, Type};
use crate::tdlib::telegram_api;

// Ported from td/telegram/DocumentsManager.h, DocumentsManager, without its
// members.
pub(crate) struct DocumentsManager;

// Ported from td/telegram/DocumentsManager.h, DocumentsManager::RemoteDocument,
// with its attributes alone.
pub(crate) struct RemoteDocument {
    attributes: Vec<telegram_api::DocumentAttribute>,
}

// Ported from td/telegram/DocumentsManager.h,
// DocumentsManager::RemoteDocument::RemoteDocument(
//     telegram_api::object_ptr<telegram_api::document> &&server_document),
// its attributes alone.
impl From<telegram_api::Document> for RemoteDocument {
    fn from(server_document: telegram_api::Document) -> Self {
        let telegram_api::Document::Document { attributes } = server_document;
        Self { attributes }
    }
}

impl DocumentsManager {
    // Ported from td/telegram/DocumentsManager.cpp,
    // DocumentsManager::on_get_document(RemoteDocument remote_document, ...),
    // its type, for the default type and subtype.
    pub(crate) fn on_get_document(&self, remote_document: RemoteDocument) -> Document {
        let mut animated = false;
        let mut video = false;
        let mut audio = None;
        let mut type_attributes: i32 = 0;
        for attribute in remote_document.attributes {
            match attribute {
                telegram_api::DocumentAttribute::DocumentAttributeAnimated => {
                    animated = true;
                    type_attributes = type_attributes.wrapping_add(1);
                }
                telegram_api::DocumentAttribute::DocumentAttributeVideo => {
                    video = true;
                    type_attributes = type_attributes.wrapping_add(1);
                }
                telegram_api::DocumentAttribute::DocumentAttributeAudio { voice } => {
                    audio = Some(voice);
                    type_attributes = type_attributes.wrapping_add(1);
                }
            }
        }
        if video {
            if audio.is_some() {
                type_attributes = type_attributes.wrapping_sub(1);
                audio = None;
            }

            if animated {
                type_attributes = type_attributes.wrapping_sub(1);
                video = false;
            }
        }
        if animated && audio.is_some() {
            type_attributes = type_attributes.wrapping_sub(1);
            audio = None;
        }

        let mut document_type = Type::General;
        if type_attributes == 1 {
            if animated {
                document_type = Type::Animation;
            } else if let Some(is_voice_note) = audio {
                if is_voice_note {
                    document_type = Type::VoiceNote;
                } else {
                    document_type = Type::Audio;
                }
            } else if video {
                document_type = Type::Video;
            }
        }
        Document {
            r#type: document_type,
        }
    }
}

#[cfg(test)]
mod tests;
