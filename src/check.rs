use std::str::FromStr;

use crate::error::Error;
use crate::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};
use crate::runtime::{Event, Recorder};
use crate::server::client::{
    JsonEntity, JsonMessage, fail_query_with_error, process_copy_message_query,
    process_edit_ephemeral_message_caption_query, process_edit_ephemeral_message_text_query,
    process_edit_message_caption_query, process_edit_message_text_query,
    process_send_animation_query, process_send_audio_query, process_send_document_query,
    process_send_live_photo_query, process_send_message_query, process_send_paid_media_query,
    process_send_photo_query, process_send_shared_widget_query, process_send_video_query,
    process_send_voice_query, process_send_widget_query,
};
use crate::server::query::Query;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_content::{
    MessageContent, get_message_content, get_message_content_text,
};
use crate::tdlib::message_copy_options::MessageCopyOptions;
use crate::tdlib::message_entity::{FormattedText, get_input_message_entities};
use crate::tdlib::message_query_manager::{edit_ephemeral_message, edit_ephemeral_message_caption};
use crate::tdlib::messages_manager::{
    Message, edit_message_caption, edit_message_text, get_forwarded_messages, get_message_object,
    on_update_sent_text_message, parse_ephemeral_message, parse_telegram_api_message,
    process_input_message_content,
};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdlib::telegram_api::{
    self, Document, DocumentAttribute, EphemeralMessage, InputUser, MessageEntity, MessageMedia,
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

const METHODS: [(Method, &str); 16] = [
    (Method::SendMessage, "sendMessage"),
    (Method::EditMessageText, "editMessageText"),
    (Method::EditEphemeralMessageText, "editEphemeralMessageText"),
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
    (Method::CopyMessage, "copyMessage"),
    (Method::EditMessageCaption, "editMessageCaption"),
    (
        Method::EditEphemeralMessageCaption,
        "editEphemeralMessageCaption",
    ),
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

/// The Bot API's documented limit of a `text`, in UTF-16 code units.
const TEXT_LENGTH_MAX: usize = 4096;

/// The Bot API's documented limit of a `caption`, in UTF-16 code units.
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
    /// `editMessageText`, whose field is its `text`.
    EditMessageText,
    /// `editEphemeralMessageText`, whose field is its `text`.
    EditEphemeralMessageText,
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
    /// `copyMessage`, whose field is its `caption`.
    CopyMessage,
    /// `editMessageCaption`, whose field is its `caption`.
    EditMessageCaption,
    /// `editEphemeralMessageCaption`, whose field is its `caption`.
    EditEphemeralMessageCaption,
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

struct Path {
    field_name: &'static [u8],
    entities_name: &'static [u8],
    length_max: usize,
    route: Route,
}

impl Path {
    fn text(route: Route) -> Self {
        Self {
            field_name: b"text",
            entities_name: b"entities",
            length_max: TEXT_LENGTH_MAX,
            route,
        }
    }

    fn caption(route: Route) -> Self {
        Self {
            field_name: b"caption",
            entities_name: b"caption_entities",
            length_max: CAPTION_LENGTH_MAX,
            route,
        }
    }
}

enum Route {
    Send(Handler, Option<MessageMedia>),
    EditMessageText,
    EditEphemeralMessageText,
    EditMessageCaption,
    EditEphemeralMessageCaption,
    CopyMessage,
}

enum Refusal {
    /// The server's handler refuses the field, through its dispatch
    /// (telegram-bot-api/Client.cpp, Client::on_cmd()).
    Server(Status),
    /// TDLib refuses it, through the request's callback, which passes the
    /// error on (telegram-bot-api/Client.cpp,
    /// Client::TdOnSendMessageCallback::on_result(),
    /// Client::TdOnEditMessageCallback::on_result(),
    /// Client::TdOnEditInlineMessageCallback::on_result(),
    /// Client::TdOnOkQueryCallback::on_result(); td/telegram/Td.cpp,
    /// Td::send_error()).
    Tdlib(Status),
}

/// The message TDLib sends or edits, and the media Telegram's servers return
/// it with, none for a text, since a link preview at most keeps the text
/// (td/telegram/MessageContent.cpp, get_message_content()).
enum Sent {
    Text(MessageContent),
    Message(Field, Option<MessageMedia>),
    EphemeralMessage(FormattedText, Option<MessageMedia>),
}

enum Field {
    Content(MessageContent),
    Text(FormattedText),
}

fn path(method: Method) -> Path {
    // Telegram's servers return a media send's message with media of the kind
    // its content takes, a document's kind read from its attributes
    // (td/telegram/DocumentsManager.cpp, DocumentsManager::on_get_document()).
    match method {
        Method::SendMessage => Path::text(Route::Send(process_send_message_query, None)),
        Method::EditMessageText => Path::text(Route::EditMessageText),
        Method::EditEphemeralMessageText => Path::text(Route::EditEphemeralMessageText),
        Method::SendAnimation => Path::caption(Route::Send(
            process_send_animation_query,
            Some(document(vec![
                DocumentAttribute::DocumentAttributeAnimated,
                DocumentAttribute::DocumentAttributeVideo,
            ])),
        )),
        Method::SendAudio => Path::caption(Route::Send(
            process_send_audio_query,
            Some(document(vec![DocumentAttribute::DocumentAttributeAudio {
                voice: false,
            }])),
        )),
        Method::SendDocument => Path::caption(Route::Send(
            process_send_document_query,
            Some(document(Vec::new())),
        )),
        Method::SendLivePhoto => Path::caption(Route::Send(
            process_send_live_photo_query,
            Some(MessageMedia::MessageMediaPhoto),
        )),
        Method::SendPhoto => Path::caption(Route::Send(
            process_send_photo_query,
            Some(MessageMedia::MessageMediaPhoto),
        )),
        Method::SendVideo => Path::caption(Route::Send(
            process_send_video_query,
            Some(document(vec![DocumentAttribute::DocumentAttributeVideo])),
        )),
        Method::SendVoice => Path::caption(Route::Send(
            process_send_voice_query,
            Some(document(vec![DocumentAttribute::DocumentAttributeAudio {
                voice: true,
            }])),
        )),
        Method::SendPaidMedia => Path::caption(Route::Send(
            process_send_paid_media_query,
            Some(MessageMedia::MessageMediaPaidMedia),
        )),
        Method::SendWidget => Path::caption(Route::Send(
            process_send_widget_query,
            Some(MessageMedia::MessageMediaWidget),
        )),
        Method::SendSharedWidget => Path::caption(Route::Send(
            process_send_shared_widget_query,
            Some(MessageMedia::MessageMediaWidget),
        )),
        Method::CopyMessage => Path::caption(Route::CopyMessage),
        Method::EditMessageCaption => Path::caption(Route::EditMessageCaption),
        Method::EditEphemeralMessageCaption => Path::caption(Route::EditEphemeralMessageCaption),
    }
}

fn document(attributes: Vec<DocumentAttribute>) -> MessageMedia {
    MessageMedia::MessageMediaDocument {
        document: Document::Document { attributes },
    }
}

fn process(
    route: Route,
    query: &Query<'_>,
    td: &Td,
    recorder: &mut Recorder,
) -> Result<Sent, Refusal> {
    let dialog_id = DialogId::from(UserId::new(CHAT_USER_ID));
    // The message a caption's edit or a copy takes holds a photo, as each
    // media that takes a caption reads it back alike.
    let photo = || Some(MessageMedia::MessageMediaPhoto);
    match route {
        Route::Send(handler, media) => {
            let input_message_content = handler(query, recorder).map_err(Refusal::Server)?;
            let content =
                process_input_message_content(td, dialog_id, Some(input_message_content), recorder)
                    .map_err(Refusal::Tdlib)?
                    .content;
            Ok(match media {
                None => Sent::Text(content),
                media => Sent::Message(Field::Content(content), media),
            })
        }
        Route::EditMessageText => {
            let input_message_text =
                process_edit_message_text_query(query, recorder).map_err(Refusal::Server)?;
            let text = edit_message_text(td, dialog_id, Some(input_message_text), recorder)
                .map_err(Refusal::Tdlib)?;
            Ok(Sent::Message(Field::Text(text), None))
        }
        Route::EditEphemeralMessageText => {
            let input_message_text = process_edit_ephemeral_message_text_query(query, recorder)
                .map_err(Refusal::Server)?;
            // TDLib sends no text only for an edit without one, which the
            // server's text edit never is.
            let text = edit_ephemeral_message(td, dialog_id, Some(input_message_text), recorder)
                .map_err(Refusal::Tdlib)?
                .unwrap_or_default();
            Ok(Sent::EphemeralMessage(text, None))
        }
        Route::EditMessageCaption => {
            let caption =
                process_edit_message_caption_query(query, recorder).map_err(Refusal::Server)?;
            let text = edit_message_caption(td, dialog_id, Some(caption), recorder)
                .map_err(Refusal::Tdlib)?;
            Ok(Sent::Message(Field::Text(text), photo()))
        }
        Route::EditEphemeralMessageCaption => {
            let caption = process_edit_ephemeral_message_caption_query(query, recorder)
                .map_err(Refusal::Server)?;
            let text = edit_ephemeral_message_caption(td, dialog_id, Some(caption), recorder)
                .map_err(Refusal::Tdlib)?;
            Ok(Sent::EphemeralMessage(text, photo()))
        }
        Route::CopyMessage => {
            let options = process_copy_message_query(query, recorder).map_err(Refusal::Server)?;
            let copy_options = MessageCopyOptions::get_message_copy_options(
                td,
                dialog_id,
                Some(options),
                recorder,
            )
            .map_err(Refusal::Tdlib)?;
            let copied = get_message_content(td, FormattedText::default(), photo());
            let forwarded = get_forwarded_messages(&[copied], vec![copy_options]);
            // TDLib sends a local copy with its caption, and a server copy as a
            // forward, which sends none, Telegram's servers keeping the copied
            // message's caption unless TDLib drops it
            // (td/telegram/MessagesManager.cpp,
            // MessagesManager::do_forward_messages()).
            let field = match (
                forwarded.copied_messages.into_iter().next(),
                forwarded.forwarded_message_contents.into_iter().next(),
            ) {
                (Some(copy), _) => Field::Content(copy.content),
                (None, Some(server_copy)) if !forwarded.drop_media_captions => {
                    Field::Content(server_copy.content)
                }
                (None, _) => Field::Text(FormattedText::default()),
            };
            Ok(Sent::Message(field, photo()))
        }
    }
}

fn entity(json_entity: JsonEntity) -> Option<Entity> {
    // The read-back skips each entity TDLib finds, so the server writes only
    // the kinds a bot sets (td/telegram/MessagesManager.cpp,
    // MessagesManager::on_update_sent_text_message(),
    // MessagesManager::parse_telegram_api_message(),
    // MessagesManager::parse_ephemeral_message()).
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
    let path = path(request.method);
    let query = Query {
        args: vec![
            (path.field_name, request.field),
            (b"parse_mode".as_slice(), request.parse_mode),
            (path.entities_name, request.entities),
        ],
    };

    let mut recorder = Recorder::default();
    let td = td();
    let sent = match process(path.route, &query, &td, &mut recorder) {
        Ok(sent) => sent,
        // No refusal here depends on the build: a parse mode drops a link that
        // fails its check rather than refusing the text
        // (td/telegram/MessageEntity.cpp, parse_markdown(), parse_markdown_v2(),
        // parse_html()).
        Err(Refusal::Server(status)) => return refused(&status, Vec::new()),
        Err(Refusal::Tdlib(status)) => {
            let mut marks = build_marks(&recorder);
            // No order of tied entities changes a refusal.
            marks.retain(|mark| mark.kind() != MarkKind::EntityOrder);
            return refused(&status, marks);
        }
    };

    // Each query encodes the field's entities (td/telegram/MessagesManager.cpp,
    // SendMessageQuery::send(), SendMediaQuery::send(),
    // EditMessageQuery::send(); td/telegram/MessageQueryManager.cpp,
    // EditEphemeralMessageQuery::send()), an empty text where a sent content
    // holds none (td/telegram/MessagesManager.cpp,
    // MessagesManager::on_text_message_ready_to_send()).
    let empty_text = FormattedText::default();
    let text = match &sent {
        Sent::Text(content) | Sent::Message(Field::Content(content), _) => {
            get_message_content_text(content).unwrap_or(&empty_text)
        }
        Sent::Message(Field::Text(text), _) | Sent::EphemeralMessage(text, _) => text,
    };
    let encoded = get_input_message_entities(&td.user_manager, &text.entities, &mut recorder);
    let mut marks = length_marks(&text.text, path.length_max);
    marks.extend(entity_marks(&encoded));
    let entities = echo(&td, encoded);

    // TDLib reads the message back, and the server writes it as the bot gets
    // it from a send or an edit that returns it (telegram-bot-api/Client.cpp,
    // Client::on_message_send_succeeded(),
    // Client::TdOnEditMessageCallback::on_result()).
    let m = match sent {
        Sent::Text(content) => {
            let mut m = Message::new(content);
            on_update_sent_text_message(&td, &mut m, None, entities, &mut recorder);
            m
        }
        Sent::Message(field, media) => {
            let message = match field {
                Field::Content(content) => get_message_content_text(&content)
                    .map(|text| text.text.clone())
                    .unwrap_or_default(),
                Field::Text(text) => text.text,
            };
            let message = telegram_api::Message::Message {
                message,
                media,
                entities,
            };
            Message::new(parse_telegram_api_message(&td, message, &mut recorder).content)
        }
        Sent::EphemeralMessage(text, media) => {
            let message = EphemeralMessage::EphemeralMessage {
                message: text.text,
                entities,
                media,
            };
            Message::new(parse_ephemeral_message(&td, message, &mut recorder).content)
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

#[cfg(test)]
mod tests {
    use std::mem::discriminant;

    use super::*;

    #[test]
    fn the_media_returned_with_each_media_send_reads_back_as_the_kind_its_content_takes() {
        let td = td();
        let dialog_id = DialogId::from(UserId::new(CHAT_USER_ID));
        for (method, name) in METHODS {
            let path = path(method);
            let Route::Send(handler, media @ Some(_)) = path.route else {
                continue;
            };
            let query = Query {
                args: vec![(path.field_name, b"a".as_slice())],
            };
            let mut recorder = Recorder::default();
            let input_message_content = handler(&query, &mut recorder).expect(name);
            let sent = process_input_message_content(
                &td,
                dialog_id,
                Some(input_message_content),
                &mut recorder,
            )
            .expect(name)
            .content;

            let read_back = get_message_content(&td, FormattedText::default(), media);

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
