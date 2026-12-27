/// The pinned Bot API server's verdict on a formatted-text field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The server accepts the field and sends the message.
    Accepted(Accepted),
    /// The server refuses the field and sends nothing.
    Refused(Refused),
}

/// A field the pinned server accepts, as the bot reads it back from the sent
/// message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    text: String,
    entities: Vec<Entity>,
    marks: Vec<Mark>,
}

impl Accepted {
    pub(crate) fn new(text: String, entities: Vec<Entity>, marks: Vec<Mark>) -> Self {
        Self {
            text,
            entities,
            marks,
        }
    }

    /// Returns the text the bot reads back.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the entities the bot reads back, in the order the server writes
    /// them, without those found in the text itself, such as URLs, mentions,
    /// and hashtags, which the bot also reads back from the sent message.
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    /// Returns each point of the verdict that the pinned code leaves to
    /// another party, in no particular order.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }
}

/// An entity of the text the bot reads back, as the Bot API gives it.
///
/// A method that reads a field of one kind alone, such as [`url`](Self::url),
/// returns `None` for every other kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entity {
    pub(crate) kind: EntityKind,
    pub(crate) offset: i32,
    pub(crate) length: i32,
    pub(crate) url: Option<String>,
    pub(crate) user_id: Option<i64>,
    pub(crate) language: Option<String>,
    pub(crate) custom_emoji_id: Option<String>,
    pub(crate) unix_time: Option<i32>,
    pub(crate) date_time_format: Option<String>,
}

impl Entity {
    /// Returns what the entity marks the text as.
    pub fn kind(&self) -> EntityKind {
        self.kind
    }

    /// Returns where the entity starts, in UTF-16 code units from the text's
    /// start.
    pub fn offset(&self) -> i32 {
        self.offset
    }

    /// Returns the entity's length, in UTF-16 code units.
    pub fn length(&self) -> i32 {
        self.length
    }

    /// Returns the URL a [`TextLink`](EntityKind::TextLink) opens.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Returns the ID of the user a [`TextMention`](EntityKind::TextMention)
    /// names.
    pub fn user_id(&self) -> Option<i64> {
        self.user_id
    }

    /// Returns the programming language a [`Pre`](EntityKind::Pre) names, and
    /// `None` for one that names none.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// Returns the ID of a [`CustomEmoji`](EntityKind::CustomEmoji)'s emoji, a
    /// signed decimal integer, as the Bot API writes it.
    pub fn custom_emoji_id(&self) -> Option<&str> {
        self.custom_emoji_id.as_deref()
    }

    /// Returns the Unix time a [`DateTime`](EntityKind::DateTime) shows.
    pub fn unix_time(&self) -> Option<i32> {
        self.unix_time
    }

    /// Returns the format a [`DateTime`](EntityKind::DateTime) shows its time
    /// in, such as `wDT`, and an empty string where it names none.
    pub fn date_time_format(&self) -> Option<&str> {
        self.date_time_format.as_deref()
    }
}

/// What an entity marks its text as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntityKind {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Underlined text.
    Underline,
    /// Struck-through text.
    Strikethrough,
    /// Text hidden as a spoiler.
    Spoiler,
    /// Monospaced text within a line.
    Code,
    /// A block of monospaced text.
    Pre,
    /// Text that opens a URL.
    TextLink,
    /// Text that mentions a user by their ID.
    TextMention,
    /// A custom emoji.
    CustomEmoji,
    /// A quotation.
    Blockquote,
    /// A collapsible quotation.
    ExpandableBlockquote,
    /// A date and time.
    DateTime,
}

impl EntityKind {
    /// Returns the kind's name, such as `text_link`, as the Bot API writes it
    /// in an entity's `type`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strikethrough => "strikethrough",
            Self::Spoiler => "spoiler",
            Self::Code => "code",
            Self::Pre => "pre",
            Self::TextLink => "text_link",
            Self::TextMention => "text_mention",
            Self::CustomEmoji => "custom_emoji",
            Self::Blockquote => "blockquote",
            Self::ExpandableBlockquote => "expandable_blockquote",
            Self::DateTime => "date_time",
        }
    }
}

/// A field the pinned server refuses, with the error the bot gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    error_code: i32,
    description: String,
    marks: Vec<Mark>,
}

impl Refused {
    pub(crate) fn new(error_code: i32, description: String, marks: Vec<Mark>) -> Self {
        Self {
            error_code,
            description,
            marks,
        }
    }

    /// Returns the error's code, such as `400`.
    pub fn error_code(&self) -> i32 {
        self.error_code
    }

    /// Returns the error's description, such as
    /// `Bad Request: message text is empty`.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns each point of the verdict that the pinned code leaves to
    /// another party, in no particular order.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }
}

/// A point of a verdict that the pinned code cannot settle, since another
/// party decides it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    kind: MarkKind,
    scope: MarkScope,
}

impl Mark {
    pub(crate) fn new(kind: MarkKind, scope: MarkScope) -> Self {
        Self { kind, scope }
    }

    /// Returns what the mark concerns.
    pub fn kind(&self) -> MarkKind {
        self.kind
    }

    /// Returns the party that decides what the mark concerns.
    pub fn depends_on(&self) -> DependsOn {
        match self.kind {
            MarkKind::FieldLength | MarkKind::EntitySurvival => DependsOn::Backend,
            MarkKind::Ipv6Host | MarkKind::EntityOrder => DependsOn::Build,
        }
    }

    /// Returns the part of the verdict that the mark concerns.
    pub fn scope(&self) -> &MarkScope {
        &self.scope
    }
}

/// What a mark concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkKind {
    /// The field's length, which Telegram's servers may refuse though the
    /// pinned server accepts it.
    FieldLength,
    /// A text mention or a custom emoji that the pinned server sends, which
    /// Telegram's servers may drop.
    ///
    /// A verdict leaves each text mention out, since a check knows no user,
    /// where a bot whose server knows the user reads it back.
    EntitySurvival,
    /// A link's bracketed IPv6 host, which the pinned server built with glibc
    /// or musl refuses, and a server built on macOS or Windows may parse.
    Ipv6Host,
    /// Entities that tie in the pinned server's sort yet differ, such as two
    /// links over one text, of which the verdict keeps the first the request
    /// lists, or with a parse mode the one its markup closes first, where the
    /// server's build decides which one stays.
    EntityOrder,
}

impl MarkKind {
    /// Returns the kind's name, such as `field_length`, as the program's
    /// verdict line writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FieldLength => "field_length",
            Self::EntitySurvival => "entity_survival",
            Self::Ipv6Host => "ipv6_host",
            Self::EntityOrder => "entity_order",
        }
    }
}

/// The part of a verdict that a mark concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkScope {
    /// The whole field: its text, its entities, and whether it is accepted.
    Field,
}

/// The party that decides what a mark concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependsOn {
    /// Telegram's servers, which receive what the pinned server sends.
    Backend,
    /// The pinned server's build: its compiler and its C library, which
    /// decide what the pinned source leaves to them.
    Build,
}

impl DependsOn {
    /// Returns the party's name, such as `backend`, as the program's verdict
    /// line writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backend => "backend",
            Self::Build => "build",
        }
    }
}
