use std::str::FromStr;

use crate::error::Error;
use crate::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};
use crate::runtime::{Event, Recorder};
use crate::server::client::{
    JsonEntity, JsonMessage, fail_query_with_error, process_send_animation_query,
    process_send_audio_query, process_send_document_query, process_send_live_photo_query,
    process_send_message_query, process_send_paid_media_query, process_send_photo_query,
    process_send_shared_widget_query, process_send_video_query, process_send_voice_query,
    process_send_widget_query,
};
use crate::server::query::Query;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_content::get_message_content_text;
use crate::tdlib::message_entity::{FormattedText, get_input_message_entities};
use crate::tdlib::messages_manager::{
    Message, get_message_object, on_update_sent_text_message, parse_telegram_api_message,
    process_input_message_content,
};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdlib::telegram_api::{
    self, Document, DocumentAttribute, InputUser, MessageEntity, MessageMedia,
};
use crate::tdlib::user_id::UserId;
use crate::tdlib::user_manager::UserManager;
use crate::tdutils::status::Status;
use crate::tdutils::utf8::utf8_utf16_length;
use crate::verdict::{Accepted, Entity, EntityKind, Mark, MarkKind, MarkScope, Refused, Verdict};

/// The pins of the code that decides each verdict.
pub const PIN: Pin = Pin {
    bot_api_version: BOT_API_VERSION,
    bot_api_commit: BOT_API_COMMIT,
    tdlib_version: TDLIB_VERSION,
    tdlib_commit: TDLIB_COMMIT,
};

const METHODS: [(Method, &str); 11] = [
    (Method::SendMessage, "sendMessage"),
    (Method::SendAnimation, "sendAnimation"),
    (Method::SendAudio, "sendAudio"),
    (Method::SendDocument, "sendDocument"),
    (Method::SendLivePhoto, "sendLivePhoto"),
    (Method::SendPhoto, "sendPhoto"),
    (Method::SendVideo, "sendVideo"),
    (Method::SendVoice, "sendVoice"),
    (Method::SendPaidMedia, "sendPaidMedia"),
    (Method::SendWidget, "sendWidget"),
    (Method::SendSharedWidget, "sendSharedWidget"),
];

const ENTITY_KINDS: [EntityKind; 13] = [
    EntityKind::Bold,
    EntityKind::Italic,
    EntityKind::Underline,
    EntityKind::Strikethrough,
    EntityKind::Spoiler,
    EntityKind::Code,
    EntityKind::Pre,
    EntityKind::TextLink,
    EntityKind::TextMention,
    EntityKind::CustomEmoji,
    EntityKind::Blockquote,
    EntityKind::ExpandableBlockquote,
    EntityKind::DateTime,
];

/// The Bot API's documented limit of `sendMessage`'s `text`, in UTF-16 code
/// units.
const TEXT_LENGTH_MAX: usize = 4096;

/// The Bot API's documented limit of a media send's `caption`, in UTF-16 code
/// units.
const CAPTION_LENGTH_MAX: usize = 1024;

// Any user's private chat would do, since the chat changes no verdict.
const CHAT_USER_ID: i64 = 1_234_567_890;

// Any other valid ID would do, since no verdict depends on its value, and a
// login always leaves a valid one (td/telegram/AuthManager.cpp,
// AuthManager::on_get_authorization()).
const BOT_USER_ID: i64 = 987_654_321;

/// The releases and the commits of the Bot API server and of the TDLib it runs.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Pin {
    /// The Bot API version the pinned server implements, such as `10.5`.
    pub bot_api_version: &'static str,
    /// The pinned commit of telegram-bot-api, 40 hexadecimal digits.
    pub bot_api_commit: &'static str,
    /// The release of the pinned TDLib, such as `1.8.71`.
    pub tdlib_version: &'static str,
    /// The pinned commit of TDLib, 40 hexadecimal digits.
    pub tdlib_commit: &'static str,
}

/// A Bot API method whose formatted-text field a check covers.
///
/// A method parses from its name as the Bot API's documentation writes it, in
/// any case of its ASCII letters, as the server lowercases a name before it
/// looks the method up (telegram-bot-api/Query.cpp, Query::Query()).
///
/// # Examples
///
/// ```
/// use verdigram::Method;
///
/// assert_eq!("sendmessage".parse::<Method>()?, Method::SendMessage);
/// # Ok::<(), verdigram::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Method {
    /// `sendMessage`, whose field is its `text`.
    SendMessage,
    /// `sendAnimation`, whose field is its `caption`.
    SendAnimation,
    /// `sendAudio`, whose field is its `caption`.
    SendAudio,
    /// `sendDocument`, whose field is its `caption`.
    SendDocument,
    /// `sendLivePhoto`, whose field is its `caption`.
    SendLivePhoto,
    /// `sendPhoto`, whose field is its `caption`.
    SendPhoto,
    /// `sendVideo`, whose field is its `caption`.
    SendVideo,
    /// `sendVoice`, whose field is its `caption`.
    SendVoice,
    /// `sendPaidMedia`, whose field is its `caption`.
    SendPaidMedia,
    /// `sendWidget`, whose field is its `caption`.
    SendWidget,
    /// `sendSharedWidget`, whose field is its `caption`.
    SendSharedWidget,
}

impl FromStr for Method {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        METHODS
            .iter()
            .find(|(_, method_name)| name.eq_ignore_ascii_case(method_name))
            .map(|&(method, _)| method)
            .ok_or_else(|| Error::unsupported_method(name))
    }
}

/// A request of a method: its formatted-text field with the field's parse mode
/// and entities, each as the server holds it once its HTTP layer has decoded
/// the request, and each other parameter at its default.
#[derive(Clone, Debug)]
pub struct Request<'a> {
    method: Method,
    field: &'a [u8],
    parse_mode: &'a [u8],
    entities: &'a [u8],
}

impl<'a> Request<'a> {
    /// Returns a request of `method` whose formatted-text field holds `field`,
    /// without a parse mode or entities.
    pub fn new(method: Method, field: &'a [u8]) -> Self {
        Self {
            method,
            field,
            parse_mode: &[],
            entities: &[],
        }
    }

    /// Returns the request with the field's `parse_mode`, which names its
    /// markup.
    ///
    /// The server reads the markup of `HTML`, `MarkdownV2`, and `Markdown`, and
    /// ignores the request's entities. An empty parse mode, or `none`, leaves the
    /// field as it is, and the server refuses any other. It matches each name in
    /// any case of its ASCII letters, and ignores an empty caption's parse mode,
    /// reading the caption's entities.
    ///
    /// # Examples
    ///
    /// ```
    /// use verdigram::{EntityKind, Method, Request, Verdict, check};
    ///
    /// let request = Request::new(Method::SendMessage, b"<b>Hello</b>, world")
    ///     .parse_mode(b"HTML");
    /// let Verdict::Accepted(accepted) = check(&request) else {
    ///     panic!("the server refuses the text");
    /// };
    /// assert_eq!(accepted.text(), "Hello, world");
    /// let bold = &accepted.entities()[0];
    /// assert_eq!(
    ///     (bold.kind(), bold.offset(), bold.length()),
    ///     (EntityKind::Bold, 0, 5)
    /// );
    /// ```
    #[must_use]
    pub fn parse_mode(mut self, parse_mode: &'a [u8]) -> Self {
        self.parse_mode = parse_mode;
        self
    }

    /// Returns the request with the field's entities, the JSON array of the
    /// parameter beside the field, such as `entities` beside `sendMessage`'s
    /// `text`.
    ///
    /// The server ignores entities that are not a JSON array.
    ///
    /// # Examples
    ///
    /// ```
    /// use verdigram::{EntityKind, Method, Request, Verdict, check};
    ///
    /// let request = Request::new(Method::SendMessage, b"Hello, world")
    ///     .entities(br#"[{"type":"bold","offset":0,"length":5}]"#);
    /// let Verdict::Accepted(accepted) = check(&request) else {
    ///     panic!("the server refuses the entities");
    /// };
    /// let bold = &accepted.entities()[0];
    /// assert_eq!(
    ///     (bold.kind(), bold.offset(), bold.length()),
    ///     (EntityKind::Bold, 0, 5)
    /// );
    /// ```
    #[must_use]
    pub fn entities(mut self, entities: &'a [u8]) -> Self {
        self.entities = entities;
        self
    }
}

type Handler = fn(&Query<'_>, &mut Recorder) -> Result<td_api::InputMessageContent, Status>;

struct SendPath {
    field_name: &'static [u8],
    entities_name: &'static [u8],
    handler: Handler,
    length_max: usize,
    /// The media Telegram's servers return with the sent message, none for a
    /// text.
    media: Option<MessageMedia>,
}

impl SendPath {
    fn text(handler: Handler) -> Self {
        Self {
            field_name: b"text",
            entities_name: b"entities",
            handler,
            length_max: TEXT_LENGTH_MAX,
            media: None,
        }
    }

    fn caption(handler: Handler, media: MessageMedia) -> Self {
        Self {
            field_name: b"caption",
            entities_name: b"caption_entities",
            handler,
            length_max: CAPTION_LENGTH_MAX,
            media: Some(media),
        }
    }
}

fn path(method: Method) -> SendPath {
    // Telegram's servers return a media send's message with media of the kind
    // its content takes, a document's kind read from its attributes
    // (td/telegram/DocumentsManager.cpp, DocumentsManager::on_get_document()).
    match method {
        Method::SendMessage => SendPath::text(process_send_message_query),
        Method::SendAnimation => SendPath::caption(
            process_send_animation_query,
            document(vec![
                DocumentAttribute::DocumentAttributeAnimated,
                DocumentAttribute::DocumentAttributeVideo,
            ]),
        ),
        Method::SendAudio => SendPath::caption(
            process_send_audio_query,
            document(vec![DocumentAttribute::DocumentAttributeAudio {
                voice: false,
            }]),
        ),
        Method::SendDocument => {
            SendPath::caption(process_send_document_query, document(Vec::new()))
        }
        Method::SendLivePhoto => SendPath::caption(
            process_send_live_photo_query,
            MessageMedia::MessageMediaPhoto,
        ),
        Method::SendPhoto => {
            SendPath::caption(process_send_photo_query, MessageMedia::MessageMediaPhoto)
        }
        Method::SendVideo => SendPath::caption(
            process_send_video_query,
            document(vec![DocumentAttribute::DocumentAttributeVideo]),
        ),
        Method::SendVoice => SendPath::caption(
            process_send_voice_query,
            document(vec![DocumentAttribute::DocumentAttributeAudio {
                voice: true,
            }]),
        ),
        Method::SendPaidMedia => SendPath::caption(
            process_send_paid_media_query,
            MessageMedia::MessageMediaPaidMedia,
        ),
        Method::SendWidget => {
            SendPath::caption(process_send_widget_query, MessageMedia::MessageMediaWidget)
        }
        Method::SendSharedWidget => SendPath::caption(
            process_send_shared_widget_query,
            MessageMedia::MessageMediaWidget,
        ),
    }
}

fn document(attributes: Vec<DocumentAttribute>) -> MessageMedia {
    MessageMedia::MessageMediaDocument {
        document: Document::Document { attributes },
    }
}

fn send(path: SendPath, request: &Request<'_>) -> Verdict {
    let query = Query {
        args: vec![
            (path.field_name, request.field),
            (b"parse_mode".as_slice(), request.parse_mode),
            (path.entities_name, request.entities),
        ],
    };

    // The handler's error leaves through the server's dispatch
    // (telegram-bot-api/Client.cpp, Client::on_cmd()).
    let mut recorder = Recorder::default();
    let input_message_content = match (path.handler)(&query, &mut recorder) {
        Ok(input_message_content) => input_message_content,
        // No refusal here depends on the build: a parse mode drops a link that
        // fails its check rather than refusing the text
        // (td/telegram/MessageEntity.cpp, parse_markdown(), parse_markdown_v2(),
        // parse_html()).
        Err(status) => return refused(&status, Vec::new()),
    };

    // The server sends the content to TDLib, whose error the request's
    // callback reports (telegram-bot-api/Client.cpp,
    // Client::TdOnSendMessageCallback::on_result(); td/telegram/Td.cpp,
    // Td::send_error()).
    let td = td();
    let dialog_id = DialogId::from(UserId::new(CHAT_USER_ID));
    let content = match process_input_message_content(
        &td,
        dialog_id,
        Some(input_message_content),
        &mut recorder,
    ) {
        Ok(content) => content,
        Err(status) => {
            let mut marks = build_marks(&recorder);
            // No order of tied entities changes a refusal.
            marks.retain(|mark| mark.kind() != MarkKind::EntityOrder);
            return refused(&status, marks);
        }
    };

    // The send query encodes the field's entities
    // (td/telegram/MessagesManager.cpp, SendMessageQuery::send(),
    // SendMediaQuery::send()), an empty text where the content holds none
    // (td/telegram/MessagesManager.cpp,
    // MessagesManager::on_text_message_ready_to_send()).
    let empty_text = FormattedText::default();
    let text = get_message_content_text(&content.content).unwrap_or(&empty_text);
    let sent = get_input_message_entities(&td.user_manager, &text.entities, &mut recorder);
    let mut marks = length_marks(&text.text, path.length_max);
    marks.extend(entity_marks(&sent));
    let entities = echo(&td, sent);

    // TDLib reads the sent message back, and the server writes it as the bot
    // gets it (telegram-bot-api/Client.cpp, Client::on_message_send_succeeded()).
    let m = match path.media {
        // Telegram's servers answer a text with a link preview at most, which
        // keeps the text (td/telegram/MessageContent.cpp, get_message_content()).
        None => {
            let mut m = Message::new(content.content);
            on_update_sent_text_message(&td, &mut m, None, entities, &mut recorder);
            m
        }
        // They answer a media send with its message whole
        // (td/telegram/MessagesManager.cpp,
        // MessagesManager::parse_telegram_api_message()).
        Some(media) => {
            let message = telegram_api::Message::Message {
                message: text.text.clone(),
                media: Some(media),
                entities,
            };
            Message::new(parse_telegram_api_message(&td, message, &mut recorder).content)
        }
    };
    marks.extend(build_marks(&recorder));
    let message = get_message_object(&td, &m);
    let (text, json_entities) = JsonMessage { message: &message }.store();
    // TDLib refuses a text that is not UTF-8, so nothing is replaced.
    Verdict::Accepted(Accepted::new(
        String::from_utf8_lossy(text).into_owned(),
        json_entities
            .unwrap_or_default()
            .into_iter()
            .filter_map(entity)
            .collect(),
        marks,
    ))
}

fn entity(json_entity: JsonEntity) -> Option<Entity> {
    // The read-back skips each entity TDLib finds, so the server writes only
    // the kinds a bot sets (td/telegram/MessagesManager.cpp,
    // MessagesManager::on_update_sent_text_message(),
    // MessagesManager::parse_telegram_api_message()).
    let kind = ENTITY_KINDS
        .into_iter()
        .find(|kind| kind.as_str().as_bytes() == json_entity.r#type)?;
    // TDLib refuses a string of an entity that is not UTF-8, so nothing is
    // replaced.
    let string =
        |bytes: Option<Vec<u8>>| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    Some(Entity {
        kind,
        offset: json_entity.offset,
        length: json_entity.length,
        url: string(json_entity.url),
        user_id: json_entity.user,
        language: string(json_entity.language),
        custom_emoji_id: string(json_entity.custom_emoji_id),
        unix_time: json_entity.unix_time,
        date_time_format: string(json_entity.date_time_format),
    })
}

fn td() -> Td {
    Td {
        documents_manager: DocumentsManager,
        option_manager: OptionManager,
        user_manager: UserManager {
            my_id: UserId::new(BOT_USER_ID),
        },
    }
}

fn length_marks(text: &[u8], length_max: usize) -> Vec<Mark> {
    // TDLib's own check counts code points, so a field it sends may pass the
    // limit in UTF-16 code units (td/telegram/MessageContent.cpp,
    // create_input_message_content(), get_input_message_content()).
    if utf8_utf16_length(text) > length_max {
        vec![Mark::new(MarkKind::FieldLength, MarkScope::Field)]
    } else {
        Vec::new()
    }
}

fn entity_marks(sent: &[MessageEntity]) -> Vec<Mark> {
    // Keeping or dropping a text mention or a custom emoji also changes the
    // bold, italic, underline, strikethrough, and spoiler entities split at its
    // edges, and the text where trimming stops at it, so the whole field
    // depends on it.
    if sent.iter().any(survival_is_decided_by_telegram) {
        vec![Mark::new(MarkKind::EntitySurvival, MarkScope::Field)]
    } else {
        Vec::new()
    }
}

fn build_marks(recorder: &Recorder) -> Vec<Mark> {
    [
        (Event::Ipv6Host, MarkKind::Ipv6Host),
        (Event::TieOrder, MarkKind::EntityOrder),
    ]
    .into_iter()
    .filter(|(event, _)| recorder.events().contains(event))
    .map(|(_, kind)| Mark::new(kind, MarkScope::Field))
    .collect()
}

fn survival_is_decided_by_telegram(entity: &MessageEntity) -> bool {
    matches!(
        entity,
        MessageEntity::InputMessageEntityMentionName { .. }
            | MessageEntity::MessageEntityCustomEmoji { .. }
    )
}

/// Returns the entities Telegram's servers send back: those the encoding sent,
/// a mention of a user in the form a message holds.
fn echo(td: &Td, entities: Vec<MessageEntity>) -> Vec<MessageEntity> {
    entities
        .into_iter()
        .map(|entity| match entity {
            MessageEntity::InputMessageEntityMentionName {
                offset,
                length,
                user_id,
            } => MessageEntity::MessageEntityMentionName {
                offset,
                length,
                user_id: match user_id {
                    InputUser::InputUserSelf => td.user_manager.my_id.get(),
                    InputUser::InputUser { user_id, .. } => user_id,
                },
            },
            entity => entity,
        })
        .collect()
}

fn refused(status: &Status, marks: Vec<Mark>) -> Verdict {
    let error = fail_query_with_error(status.code(), status.message(), &[]);
    // Each description the pinned code gives is UTF-8, so nothing is replaced.
    Verdict::Refused(Refused::new(
        error.error_code,
        String::from_utf8_lossy(&error.description).into_owned(),
        marks,
    ))
}

/// Returns the pinned Bot API server's verdict on the request's field.
///
/// It gives a verdict for any bytes and never panics. Its time and memory grow
/// about in step with the request, but links nested in HTML or MarkdownV2 that
/// take their text as their URL cost their depth times the length of their
/// text: at the server's 32,768-byte cap, such a field takes thousands of times
/// as long as a plain one, and up to about 256 MiB.
///
/// # Examples
///
/// ```
/// use verdigram::{Method, Request, Verdict, check};
///
/// let request = Request::new(Method::SendMessage, b"  Hello, world  ");
/// let Verdict::Accepted(accepted) = check(&request) else {
///     panic!("the server refuses the text");
/// };
/// assert_eq!(accepted.text(), "Hello, world");
/// ```
#[must_use]
pub fn check(request: &Request<'_>) -> Verdict {
    send(path(request.method), request)
}

#[cfg(test)]
mod tests {
    use std::mem::discriminant;

    use super::*;

    use crate::tdlib::message_content::get_message_content;

    #[test]
    fn the_media_returned_with_each_media_send_reads_back_as_the_kind_its_content_takes() {
        let td = td();
        let dialog_id = DialogId::from(UserId::new(CHAT_USER_ID));
        for (method, name) in METHODS {
            let path = path(method);
            if path.media.is_none() {
                continue;
            }
            let query = Query {
                args: vec![(path.field_name, b"a".as_slice())],
            };
            let mut recorder = Recorder::default();
            let input_message_content = (path.handler)(&query, &mut recorder).expect(name);
            let sent = process_input_message_content(
                &td,
                dialog_id,
                Some(input_message_content),
                &mut recorder,
            )
            .expect(name)
            .content;

            let read_back = get_message_content(&td, FormattedText::default(), path.media);

            assert_eq!(
                discriminant(&read_back),
                discriminant(&sent),
                "{name} reads back as {read_back:?}, but sends {sent:?}"
            );
        }
    }

    #[test]
    fn echo_sends_back_a_mention_in_the_form_a_message_holds() {
        let td = Td {
            documents_manager: DocumentsManager,
            option_manager: OptionManager,
            user_manager: UserManager {
                my_id: UserId::new(42),
            },
        };
        let entities = vec![
            MessageEntity::InputMessageEntityMentionName {
                offset: 0,
                length: 1,
                user_id: InputUser::InputUser {
                    user_id: 7,
                    access_hash: 0,
                },
            },
            MessageEntity::InputMessageEntityMentionName {
                offset: 1,
                length: 1,
                user_id: InputUser::InputUserSelf,
            },
            MessageEntity::MessageEntityBold {
                offset: 2,
                length: 1,
            },
        ];

        assert_eq!(
            echo(&td, entities),
            [
                MessageEntity::MessageEntityMentionName {
                    offset: 0,
                    length: 1,
                    user_id: 7,
                },
                MessageEntity::MessageEntityMentionName {
                    offset: 1,
                    length: 1,
                    user_id: 42,
                },
                MessageEntity::MessageEntityBold {
                    offset: 2,
                    length: 1,
                },
            ]
        );
    }

    #[test]
    fn entity_gives_a_text_mention_the_id_of_its_user() {
        let json_entity = JsonEntity {
            offset: 0,
            length: 3,
            r#type: b"text_mention",
            user: Some(7),
            ..JsonEntity::default()
        };

        assert_eq!(
            entity(json_entity),
            Some(Entity {
                kind: EntityKind::TextMention,
                offset: 0,
                length: 3,
                url: None,
                user_id: Some(7),
                language: None,
                custom_emoji_id: None,
                unix_time: None,
                date_time_format: None,
            })
        );
    }
}
