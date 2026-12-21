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
    marks: Vec<Mark>,
}

impl Accepted {
    pub(crate) fn new(text: String, marks: Vec<Mark>) -> Self {
        Self { text, marks }
    }

    /// Returns the text the bot reads back.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns each point of the verdict that the pinned code leaves to
    /// another party, in no particular order.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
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
}

impl Mark {
    pub(crate) fn new(kind: MarkKind) -> Self {
        Self { kind }
    }

    /// Returns what the mark concerns.
    pub fn kind(&self) -> MarkKind {
        self.kind
    }

    /// Returns the party that decides what the mark concerns.
    pub fn depends_on(&self) -> DependsOn {
        match self.kind {
            MarkKind::FieldLength => DependsOn::Backend,
        }
    }
}

/// What a mark concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkKind {
    /// The field's length, which Telegram's servers may refuse though the
    /// pinned server accepts it.
    FieldLength,
}

impl MarkKind {
    /// Returns the kind's name, such as `field_length`, as the program's
    /// verdict line writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FieldLength => "field_length",
        }
    }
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
