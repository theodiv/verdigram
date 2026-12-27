use std::str::FromStr;

use crate::error::Error;
use crate::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};
use crate::runtime::{Event, Recorder};
use crate::server::client::{
    JsonEntity, JsonMessage, fail_query_with_error, process_send_message_query,
};
use crate::server::query::Query;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_content::get_message_content_text;
use crate::tdlib::message_entity::{FormattedText, get_input_message_entities};
use crate::tdlib::messages_manager::{
    Message, get_message_object, on_update_sent_text_message, process_input_message_content,
};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::td::Td;
use crate::tdlib::telegram_api::{InputUser, MessageEntity};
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

const METHODS: [(Method, &str); 1] = [(Method::SendMessage, "sendMessage")];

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

/// The longest `text` the Bot API's documentation lets `sendMessage` send, in
/// the UTF-16 code units Telegram's servers count.
const TEXT_LENGTH_MAX: usize = 4096;

// Any user's private chat would do, since the chat changes no verdict.
const CHAT_USER_ID: i64 = 1_234_567_890;

// Any other valid ID would do for the bot, since no verdict depends on its
// value, and a login always leaves a valid one
// (td/telegram/AuthManager.cpp, AuthManager::on_get_authorization()).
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

    /// Returns the request with the field's parse mode, the parameter beside
    /// the field that names its markup, such as `parse_mode` beside
    /// `sendMessage`'s `text`.
    ///
    /// The server reads the markup of `HTML`, `MarkdownV2`, and `Markdown`, and
    /// ignores the request's entities. An empty parse mode, or `none`, leaves the
    /// field as it is, and the server refuses any other. It matches each name in
    /// any case of its ASCII letters.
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

fn send_message(field: &[u8], parse_mode: &[u8], entities: &[u8]) -> Verdict {
    let query = Query {
        args: vec![
            (b"text".as_slice(), field),
            (b"parse_mode".as_slice(), parse_mode),
            (b"entities".as_slice(), entities),
        ],
    };

    // The handler's error leaves through the server's dispatch
    // (telegram-bot-api/Client.cpp, Client::on_cmd()).
    let mut recorder = Recorder::default();
    let input_message_content = match process_send_message_query(&query, &mut recorder) {
        Ok(input_message_content) => input_message_content,
        // No refusal here depends on the build: a parse mode drops a link that
        // fails its check rather than refusing the text
        // (td/telegram/MessageEntity.cpp, parse_markdown(), parse_markdown_v2(),
        // parse_html()), and no order of tied entities changes a refusal.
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

    // The send query encodes the text's entities as Telegram's servers take
    // them (td/telegram/MessagesManager.cpp, SendMessageQuery::send()), an
    // empty text where the content holds none (td/telegram/MessagesManager.cpp,
    // MessagesManager::on_text_message_ready_to_send()).
    let empty_text = FormattedText::default();
    let text = get_message_content_text(&content.content).unwrap_or(&empty_text);
    let sent = get_input_message_entities(&td.user_manager, &text.entities, &mut recorder);
    let mut marks = text_marks(&text.text);
    marks.extend(entity_marks(&sent));
    let entities = echo(&td, sent);

    // TDLib reads the sent message back, and the server writes it as the bot
    // gets it (telegram-bot-api/Client.cpp, Client::on_message_send_succeeded()).
    // Telegram's servers answer a text with a link preview at most, which keeps
    // the text (td/telegram/MessageContent.cpp, get_message_content()).
    let mut m = Message::new(content.content);
    on_update_sent_text_message(&td, &mut m, None, entities, &mut recorder);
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
    // MessagesManager::on_update_sent_text_message()).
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

/// Returns TDLib as the server runs it.
fn td() -> Td {
    Td {
        documents_manager: DocumentsManager,
        option_manager: OptionManager,
        user_manager: UserManager {
            my_id: UserId::new(BOT_USER_ID),
        },
    }
}

fn text_marks(text: &[u8]) -> Vec<Mark> {
    // TDLib's own check counts code points, so a text it sends may pass the
    // limit in UTF-16 code units (td/telegram/MessageContent.cpp,
    // create_input_message_content()).
    if utf8_utf16_length(text) > TEXT_LENGTH_MAX {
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

/// Returns the entities Telegram's servers send back with a message, which are
/// those the encoding sent them, a mention of a user in the form a message
/// holds.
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

/// Returns the refusal the server answers a failure with.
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
    match request.method {
        Method::SendMessage => send_message(request.field, request.parse_mode, request.entities),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
