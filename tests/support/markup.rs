use crate::support::fields::{
    CAPTION_CODE_POINTS_MAX, Class, Random, TEXT_BYTES_MAX, TEXT_CODE_POINTS_MAX,
    count_code_points, draw_palette, draw_piece,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Syntax {
    Html,
    MarkdownV2,
    Markdown,
}

const SYNTAXES: [(Syntax, &[u8]); 3] = [
    (Syntax::Html, b"HTML"),
    (Syntax::MarkdownV2, b"MarkdownV2"),
    (Syntax::Markdown, b"Markdown"),
];

// Parse modes the server reads as none, or refuses
// (telegram-bot-api/Client.cpp, Client::get_formatted_text()).
const OTHER_MODES: [&[u8]; 9] = [
    b"",
    b"none",
    b"NONE",
    b"markdownv3",
    b"htm",
    b"html ",
    b"markdown2",
    b"HTML\xff",
    b"MAR\xe2\x84\xaaDOWN",
];

const DEPTH_MAX: usize = 4;

// Links that take their text as their URL each copy it as they close, so their
// depth times the text's length stays under this
// (td/telegram/MessageEntity.cpp, parse_markdown_v2(), parse_html()).
const NESTED_LINK_WORK_MAX: usize = 1 << 16;

const TIED_LINKS_MAX: usize = 40;

const URLS: [&[u8]; 16] = [
    b"https://example.com/",
    b"http://example.com/a/b?c=d&e=f#g",
    b"HTTPS://EXAMPLE.COM",
    b"example.com",
    b"t.me/username",
    b"tg://user?id=7",
    b"tg://user?id=987654321", // the bot's own ID
    b"tg://resolve?domain=username",
    b"ton://example",
    b"tonsite://example.ton",
    b"https://\xd0\xbf\xd1\x80\xd0\xb8\xd0\xbc\xd0\xb5\xd1\x80.\xd1\x80\xd1\x84/",
    b"https://user:pass@example.com:8080/path",
    b"http://127.0.0.1/",
    b"http://[::1]/",
    b"https://[2001:db8::1]:443/",
    b"http://[::ffff:1.2.3.4]/",
];

const OTHER_URLS: [&[u8]; 15] = [
    b"",
    b"example",
    b"http://",
    b"tg://user?id=0",
    b"tg:user?id=7",
    b"tg://exa.mple",
    b"tg://us@example",
    b"https://example.com:0/",
    b"javascript:alert(1)",
    b"http://exa mple.com/",
    b"http://example.com/\xff",
    b"http://[::1%lo0]/",
    b"http://[::01.2.3.4]/",
    b"http://[1::2::3]/",
    b"http://[]/",
];

const EMOJI_IDS: [&[u8]; 3] = [b"5368324170671202286", b"1", b"9223372036854775807"];

const OTHER_EMOJI_IDS: [&[u8]; 5] = [b"0", b"-1", b"x", b"", b"9223372036854775808"];

const UNIX_TIMES: [&[u8]; 3] = [b"1", b"1700000000", b"2147483647"];

const OTHER_UNIX_TIMES: [&[u8]; 5] = [b"0", b"-1", b"x", b"", b"2147483648"];

const FORMATS: [&[u8]; 9] = [b"", b"r", b"R", b"t", b"T", b"d", b"D", b"wDT", b"tTdDwW"];

const OTHER_FORMATS: [&[u8]; 4] = [b"x", b"rt", b"wdt ", b"Rr"];

const LANGUAGES: [&[u8]; 6] = [
    b"python",
    b"c++",
    b"Rust",
    b"\xd1\x8f\xd0\xb7\xd1\x8b\xd0\xba",
    b"a-b_c.d",
    b"js x",
];

// What may follow a code block's language
// (td/telegram/MessageEntity.cpp, parse_markdown(), parse_markdown_v2()).
const PRE_BREAKS: [&[u8]; 6] = [b"\n", b"\r\n", b"\n\r", b"\r", b" ", b""];

const HTML_TAGS: [&[u8]; 10] = [
    b"b",
    b"strong",
    b"i",
    b"em",
    b"u",
    b"ins",
    b"s",
    b"strike",
    b"del",
    b"tg-spoiler",
];

const SPAN_CLASSES: [&[u8]; 2] = [b"tg-spoiler", b"tg-x"];

// Each form the HTML parser decodes, or leaves as text from its ampersand
// (td/telegram/MessageEntity.cpp, decode_html_entity()).
const REFERENCES: [&[u8]; 23] = [
    b"&lt;",
    b"&gt;",
    b"&amp;",
    b"&quot;",
    b"&lt",
    b"&LT;",
    b"&nbsp;",
    b"&#60;",
    b"&#x3C;",
    b"&#X3c;",
    b"&#0000060;",
    b"&#00000060;",
    b"&#x00003C;",
    b"&#x000003C;",
    b"&#128512;",
    b"&#x1F600;",
    b"&#0;",
    b"&#x10FFFE;",
    b"&#x10FFFF;",
    b"&#xD800;",
    b"&#;",
    b"&#x;",
    b"&",
];

const HTML_FLAWS: [&[u8]; 17] = [
    b"<x>",
    b"<br>",
    b"<b/>",
    b"<b />",
    b"<b =x>",
    b"<a href=http://x>",
    b"<b x=\"",
    b"<b x=",
    b"<b x",
    b"<b",
    b"<",
    b"</b>",
    b"</b x>",
    b"</b",
    b"<span>",
    b"<span class=\"x\">",
    b"<tg-emoji emoji-id=\"x\">a</tg-emoji>",
];

// The characters MarkdownV2 reserves outside code, but the line feed, which a
// quote's lines take as their own
// (td/telegram/MessageEntity.cpp, parse_markdown_v2()).
const MARKDOWN_V2_RESERVED: &[u8] = b"_*[]()~`>#+-=|{}.!";

// Markup MarkdownV2's parser refuses: a reserved character, which `>` is but
// at a line's start, or an entity that nothing closes.
const MARKDOWN_V2_FLAWS: [&[u8]; 20] = [
    b".",
    b"!",
    b"-",
    b"#",
    b"+",
    b"=",
    b"{",
    b"}",
    b"(",
    b")",
    b"]",
    b"|",
    b">",
    b"![a]",
    b"*a",
    b"`a",
    b"```\na",
    b"```python\na",
    b"[a](https://example.com/",
    b"![a](tg://emoji?id=1",
];

// The characters Markdown escapes outside an entity
// (td/telegram/MessageEntity.cpp, parse_markdown()).
const MARKDOWN_RESERVED: &[u8] = b"_*`[";

// Markup Markdown's parser refuses where nothing closes it.
const MARKDOWN_FLAWS: [&[u8]; 3] = [b"*a", b"[a", b"```a"];

const FILLER: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

pub(crate) struct Markup {
    pub(crate) parse_mode: Vec<u8>,
    pub(crate) field: Vec<u8>,
}

struct Writer {
    syntax: Syntax,
    palette: Vec<Class>,
    escaped: bool,
    quoted: bool,
    out: Vec<u8>,
    code_points: usize,
    // Each form taken from a list, and each markup the tests look for, so they
    // hold each to the code that writes it.
    forms: Vec<(Syntax, &'static [u8])>,
}

impl Writer {
    fn new(syntax: Syntax, palette: Vec<Class>, escaped: bool) -> Self {
        Self {
            syntax,
            palette,
            escaped,
            quoted: false,
            out: Vec::new(),
            code_points: 0,
            forms: Vec::new(),
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }

    fn form(&mut self, form: &'static [u8]) {
        self.forms.push((self.syntax, form));
        self.write(form);
    }

    fn pick(&mut self, random: &mut Random, items: &[&'static [u8]]) -> &'static [u8] {
        let item = random.pick(items);
        self.forms.push((self.syntax, item));
        item
    }

    fn pick_mostly(
        &mut self,
        random: &mut Random,
        valid: &[&'static [u8]],
        others: &[&'static [u8]],
    ) -> &'static [u8] {
        if random.below(4) == 0 {
            self.pick(random, others)
        } else {
            self.pick(random, valid)
        }
    }

    fn draw(&mut self, random: &mut Random, items: &[&'static [u8]]) {
        let item = self.pick(random, items);
        self.write(item);
    }

    fn fill(&mut self, random: &mut Random) {
        self.out.push(random.pick(FILLER));
        self.code_points += 1;
    }

    fn text(&mut self, random: &mut Random) {
        let piece = draw_piece(random, &self.palette);
        self.code_points += count_code_points(&piece);
        if !self.escaped {
            self.write(&piece);
            return;
        }
        for &byte in &piece {
            match self.syntax {
                Syntax::Html => match byte {
                    b'<' => self.write(b"&lt;"),
                    b'&' => self.write(b"&amp;"),
                    _ => self.out.push(byte),
                },
                Syntax::MarkdownV2 => {
                    if MARKDOWN_V2_RESERVED.contains(&byte) || byte == b'\\' {
                        self.out.push(b'\\');
                    }
                    self.out.push(byte);
                    if byte == b'\n' && self.quoted {
                        self.out.push(b'>');
                    }
                }
                Syntax::Markdown => {
                    if MARKDOWN_RESERVED.contains(&byte) {
                        self.out.push(b'\\');
                    }
                    self.out.push(byte);
                }
            }
        }
    }

    // Text inside code, where only a backquote and a backslash take an escape
    // in MarkdownV2, and where Markdown ends at the entity's own character.
    fn code_text(&mut self, random: &mut Random, end: u8) {
        for _ in 0..=random.below(3) {
            let mut piece = draw_piece(random, &self.palette);
            if self.syntax == Syntax::Markdown {
                piece.retain(|&byte| byte != end);
            }
            self.code_points += count_code_points(&piece);
            for &byte in &piece {
                if self.syntax == Syntax::MarkdownV2
                    && self.escaped
                    && (byte == b'`' || byte == b'\\')
                {
                    self.out.push(b'\\');
                }
                self.out.push(byte);
            }
        }
    }

    fn node(&mut self, random: &mut Random, depth: usize) {
        match self.syntax {
            Syntax::Html => self.html_node(random, depth),
            Syntax::MarkdownV2 => self.markdown_v2_node(random, depth),
            Syntax::Markdown => self.markdown_node(random),
        }
    }

    fn html_node(&mut self, random: &mut Random, depth: usize) {
        match random.below(60) {
            0..4 => {
                self.draw(random, &REFERENCES);
                self.code_points += 1;
            }
            4..26 if depth < DEPTH_MAX => self.html_element(random, depth),
            26 => self.draw(random, &HTML_FLAWS),
            27 if depth == 0 => self.tied_links(random),
            _ => self.text(random),
        }
    }

    fn html_element(&mut self, random: &mut Random, depth: usize) {
        let (start, end) = self.html_tag(random);
        self.write(&start);
        for _ in 0..random.below(4) {
            self.html_node(random, depth + 1);
        }
        match random.below(40) {
            0 => self.form(b"</>"),
            1 => self.form(b"</i>"),
            _ => self.write(&end),
        }
    }

    fn html_tag(&mut self, random: &mut Random) -> (Vec<u8>, Vec<u8>) {
        let (name, attributes): (&[u8], Vec<Vec<u8>>) = match random.below(16) {
            0..6 => {
                let name = self.pick(random, &HTML_TAGS);
                let mut attributes = Vec::new();
                if random.below(10) == 0 {
                    attributes.push(
                        random
                            .pick(&[b" x=\"1\"".as_slice(), b" disabled"])
                            .to_vec(),
                    );
                }
                (name, attributes)
            }
            6 => {
                let class = self.pick(random, &SPAN_CLASSES);
                (b"span", vec![attribute(random, b"class", class)])
            }
            7 | 8 => {
                let url = self.pick_mostly(random, &URLS, &OTHER_URLS);
                (b"a", vec![attribute(random, b"href", url)])
            }
            9 => {
                // An attribute's name keeps its case, so HREF names no link.
                let mut attributes = Vec::new();
                if random.below(2) == 0 {
                    let url = self.pick(random, &URLS);
                    attributes.push(attribute(random, b"HREF", url));
                }
                (b"a", attributes)
            }
            10 => {
                let language = [b"language-".as_slice(), self.pick(random, &LANGUAGES)].concat();
                (b"code", vec![attribute(random, b"class", &language)])
            }
            11 => (b"pre", Vec::new()),
            12 => {
                let language = [b"language-".as_slice(), self.pick(random, &LANGUAGES)].concat();
                let class = attribute(random, b"class", &language);
                return (
                    [b"<pre><code".as_slice(), class.as_slice(), b">"].concat(),
                    b"</code></pre>".to_vec(),
                );
            }
            13 => {
                let id = self.pick_mostly(random, &EMOJI_IDS, &OTHER_EMOJI_IDS);
                (b"tg-emoji", vec![attribute(random, b"emoji-id", id)])
            }
            14 => {
                let unix = self.pick_mostly(random, &UNIX_TIMES, &OTHER_UNIX_TIMES);
                let mut attributes = vec![attribute(random, b"unix", unix)];
                if random.below(4) != 0 {
                    let format = self.pick_mostly(random, &FORMATS, &OTHER_FORMATS);
                    attributes.push(attribute(random, b"format", format));
                }
                (b"tg-time", attributes)
            }
            _ => {
                let attributes = match random.below(3) {
                    0 => vec![b" expandable".to_vec()],
                    1 => vec![attribute(random, b"expandable", b"")],
                    _ => Vec::new(),
                };
                (b"blockquote", attributes)
            }
        };
        // The parser lowercases a tag's name.
        let name: Vec<u8> = if random.below(8) == 0 {
            name.to_ascii_uppercase()
        } else {
            name.to_vec()
        };
        let mut start = [
            b"<".as_slice(),
            name.as_slice(),
            attributes.concat().as_slice(),
        ]
        .concat();
        if random.below(8) == 0 {
            self.forms.push((self.syntax, b" >"));
            start.push(b' ');
        }
        start.push(b'>');
        (start, [b"</".as_slice(), name.as_slice(), b">"].concat())
    }

    fn markdown_v2_node(&mut self, random: &mut Random, depth: usize) {
        match random.below(60) {
            0..3 => {
                // Any byte but NUL and DEL takes an escape.
                let byte = 1 + random.below(126) as u8;
                self.write(&[b'\\', byte]);
                self.code_points += 1;
            }
            3..24 if depth < DEPTH_MAX => self.markdown_v2_element(random, depth),
            24..27 if depth == 0 => self.markdown_v2_quote(random),
            27 => self.draw(random, &MARKDOWN_V2_FLAWS),
            28 if depth == 0 => self.tied_links(random),
            _ => self.text(random),
        }
    }

    fn markdown_v2_element(&mut self, random: &mut Random, depth: usize) {
        let (open, close): (&[u8], &[u8]) = match random.below(12) {
            0 => (b"*", b"*"),
            1 => (b"_", b"_"),
            2 => (b"__", b"__"),
            3 => (b"~", b"~"),
            4 => (b"||", b"||"),
            5 => {
                self.write(b"`");
                self.code_text(random, b'`');
                self.write(b"`");
                return;
            }
            6 => {
                self.write(b"```");
                if random.below(2) == 0 {
                    self.draw(random, &LANGUAGES);
                }
                self.draw(random, &PRE_BREAKS);
                self.code_text(random, b'`');
                self.write(b"```");
                return;
            }
            7..9 => (b"[", b"]"),
            9 => {
                self.write(b"[");
                self.children(random, depth);
                self.write(b"]");
                return;
            }
            10 => {
                self.write(b"![");
                self.children(random, depth);
                let url = self.emoji_url(random);
                self.markdown_v2_url(random, &url);
                return;
            }
            _ => {
                self.write(b"![");
                self.children(random, depth);
                let url = self.time_url(random);
                self.markdown_v2_url(random, &url);
                return;
            }
        };
        self.write(open);
        self.children(random, depth);
        if open == b"[" {
            let url = self.pick_mostly(random, &URLS, &OTHER_URLS);
            self.markdown_v2_url(random, url);
        } else {
            self.write(close);
        }
    }

    fn children(&mut self, random: &mut Random, depth: usize) {
        for _ in 0..random.below(4) {
            self.node(random, depth + 1);
        }
    }

    // A URL's `)` and `\` take an escape, and so may any other ASCII byte.
    fn markdown_v2_url(&mut self, random: &mut Random, url: &[u8]) {
        let escapes_all = random.below(8) == 0;
        self.write(b"](");
        for &byte in url {
            if self.escaped
                && (byte == b')' || byte == b'\\' || (escapes_all && byte.is_ascii_alphanumeric()))
            {
                self.out.push(b'\\');
            }
            self.out.push(byte);
        }
        self.write(b")");
    }

    fn emoji_url(&mut self, random: &mut Random) -> Vec<u8> {
        let id = self.pick_mostly(random, &EMOJI_IDS, &OTHER_EMOJI_IDS);
        tg_url(random, b"emoji", &[b"id=".as_slice(), id].concat())
    }

    fn time_url(&mut self, random: &mut Random) -> Vec<u8> {
        let unix = self.pick_mostly(random, &UNIX_TIMES, &OTHER_UNIX_TIMES);
        let mut query = [b"unix=".as_slice(), unix].concat();
        if random.below(4) != 0 {
            query.extend_from_slice(b"&format=");
            query.extend_from_slice(self.pick_mostly(random, &FORMATS, &OTHER_FORMATS));
        }
        tg_url(random, b"time", &query)
    }

    // A quote opens at a line's start, its other lines each open with `>`,
    // and `||` at its end makes it expandable
    // (td/telegram/MessageEntity.cpp, parse_markdown_v2()).
    fn markdown_v2_quote(&mut self, random: &mut Random) {
        if !self.out.is_empty() && !self.out.ends_with(b"\n") {
            self.write(b"\n");
            self.code_points += 1;
        }
        if random.below(4) == 0 {
            self.form(b"**>");
        } else {
            self.form(b">");
        }
        self.quoted = true;
        for _ in 0..=random.below(4) {
            self.markdown_v2_node(random, 1);
            if random.below(4) == 0 {
                self.write(b"\n>");
                self.code_points += 1;
            }
        }
        self.quoted = false;
        // The field's end, or the next node, may end the quote's line.
        let expandable = random.below(2) == 0;
        match random.below(8) {
            0 if expandable => self.form(b"||"),
            0 => {}
            1 if expandable => {
                self.form(b"||\r\n");
                self.code_points += 2;
            }
            _ if expandable => {
                self.form(b"||\n");
                self.code_points += 1;
            }
            _ => {
                self.write(b"\n");
                self.code_points += 1;
            }
        }
    }

    fn markdown_node(&mut self, random: &mut Random) {
        match random.below(20) {
            0..9 => self.markdown_element(random, true),
            9 => self.markdown_element(random, false),
            _ => self.text(random),
        }
    }

    fn markdown_element(&mut self, random: &mut Random, closed: bool) {
        let (open, end): (&[u8], u8) = match random.below(7) {
            0 => (b"*", b'*'),
            1 => (b"_", b'_'),
            2 => (b"`", b'`'),
            3 => {
                self.write(b"```");
                if random.below(2) == 0 {
                    self.draw(random, &LANGUAGES);
                }
                self.draw(random, &PRE_BREAKS);
                self.code_text(random, b'`');
                if closed {
                    self.write(b"```");
                }
                return;
            }
            _ => (b"[", b']'),
        };
        self.write(open);
        self.code_text(random, end);
        if !closed {
            return;
        }
        self.out.push(end);
        if open == b"[" && random.below(3) != 0 {
            let mut url = self.pick_mostly(random, &URLS, &OTHER_URLS).to_vec();
            url.retain(|&byte| byte != b')');
            self.write(b"(");
            self.write(&url);
            self.write(b")");
        }
    }

    // Links over one text, of which a build's sort decides the one that stays,
    // on each side of the 16 that libstdc++ keeps in their order. A bold
    // entity around them, longer by a character, sorts first and closes last,
    // so the parse sorts them (td/telegram/MessageEntity.cpp, sort_entities()).
    fn tied_links(&mut self, random: &mut Random) {
        let count = 2 + random.below(TIED_LINKS_MAX - 1);
        let bold = random.below(4) != 0;
        let mut urls = Vec::with_capacity(count);
        for _ in 0..count {
            urls.push(self.pick(random, &URLS));
        }
        match self.syntax {
            Syntax::Html => {
                if bold {
                    self.write(b"<b>");
                }
                for url in &urls {
                    self.write(b"<a href=\"");
                    self.write(url);
                    self.write(b"\">");
                }
                self.fill(random);
                for _ in &urls {
                    self.write(b"</a>");
                }
                if bold {
                    self.fill(random);
                    self.write(b"</b>");
                }
            }
            Syntax::MarkdownV2 => {
                if bold {
                    self.write(b"*");
                }
                for _ in &urls {
                    self.write(b"[");
                }
                self.fill(random);
                for url in &urls {
                    self.markdown_v2_url(random, url);
                }
                if bold {
                    self.fill(random);
                    self.write(b"*");
                }
            }
            Syntax::Markdown => self.fill(random),
        }
    }

    fn nested_links(&mut self, random: &mut Random) {
        let depth = 2 + random.below(1023);
        let length = 1 + random.below((NESTED_LINK_WORK_MAX / depth).min(TEXT_BYTES_MAX / 2));
        // The text of a valid link, which each level keeps, or of none, which
        // each drops.
        let mut text = Vec::with_capacity(length);
        if random.below(2) == 0 {
            text.extend_from_slice(b"example.com/");
        }
        text.resize(length, b'a');
        self.code_points += length;
        let (open, close): (&[u8], &[u8]) = match self.syntax {
            Syntax::Html => (b"<a>", b"</a>"),
            Syntax::MarkdownV2 => (b"[", b"]"),
            Syntax::Markdown => {
                self.write(b"[");
                self.write(&text);
                self.write(b"]");
                return;
            }
        };
        for _ in 0..depth {
            self.write(open);
        }
        self.write(&text);
        for _ in 0..depth {
            self.write(close);
        }
    }

    // A field may end in a flaw, where a parser reads past its last byte, or
    // in MarkdownV2 in a quote that the parse drops as empty.
    fn ending(&mut self, random: &mut Random) {
        match self.syntax {
            Syntax::Html => self.draw(random, &HTML_FLAWS),
            Syntax::MarkdownV2 if random.below(8) == 0 => self.form(b"\n>"),
            Syntax::MarkdownV2 => self.draw(random, &MARKDOWN_V2_FLAWS),
            Syntax::Markdown => self.draw(random, &MARKDOWN_FLAWS),
        }
    }
}

pub(crate) fn draw_markups(seed: u64, count: usize) -> Vec<Option<Markup>> {
    // A stream of its own, so a seed's fields and entities stay as their own
    // streams draw them.
    let mut random = Random(seed.rotate_left(32));
    (0..count)
        .map(|_| {
            if random.below(2) == 0 {
                None
            } else {
                Some(draw_markup(&mut random))
            }
        })
        .collect()
}

fn draw_markup(random: &mut Random) -> Markup {
    let (syntax, name) = random.pick(&SYNTAXES);
    let parse_mode = if random.below(8) == 0 {
        random.pick(&OTHER_MODES).to_vec()
    } else if random.below(4) == 0 {
        name.iter()
            .map(|&byte| {
                if random.below(2) == 0 {
                    byte.to_ascii_uppercase()
                } else {
                    byte.to_ascii_lowercase()
                }
            })
            .collect()
    } else {
        name.to_vec()
    };
    Markup {
        parse_mode,
        field: draw_field(random, syntax).out,
    }
}

fn draw_field(random: &mut Random, syntax: Syntax) -> Writer {
    let mut palette = draw_palette(random);
    // The server refuses a text that is no UTF-8 before it parses it, so most
    // fields hold none.
    if random.below(10) != 0 {
        palette.retain(|&class| class != Class::Invalid);
    }
    if palette.is_empty() {
        palette.push(Class::Ascii);
    }
    let mut writer = Writer::new(syntax, palette, random.below(10) != 0);
    match random.below(1000) {
        0..10 => {}
        10..110 => {
            let limit = random.pick(&[TEXT_CODE_POINTS_MAX, CAPTION_CODE_POINTS_MAX]);
            let target = limit - 2 + random.below(5);
            while writer.code_points + 256 < target {
                writer.node(random, 0);
            }
            while writer.code_points < target {
                writer.fill(random);
            }
        }
        110..140 => {
            let target = TEXT_BYTES_MAX - 2 + random.below(5);
            while writer.out.len() + 1024 < target {
                writer.node(random, 0);
            }
            while writer.out.len() < target {
                writer.fill(random);
            }
            if random.below(2) == 0 {
                writer.out.truncate(target);
            }
        }
        140..145 => {
            while writer.out.len() < 4 * TEXT_BYTES_MAX {
                writer.node(random, 0);
            }
        }
        145..155 => writer.nested_links(random),
        _ => {
            let most = random.pick(&[1, 2, 3, 5, 8, 16, 40, 100]);
            for _ in 0..=random.below(most) {
                writer.node(random, 0);
            }
            if random.below(20) == 0 {
                writer.ending(random);
            }
        }
    }
    writer
}

// An attribute in each form the parser reads: quoted either way, with its
// references decoded, or unquoted, which takes letters, digits, dots, and
// hyphens alone, lowercased (td/telegram/MessageEntity.cpp, parse_html()).
fn attribute(random: &mut Random, name: &[u8], value: &[u8]) -> Vec<u8> {
    let space = random.pick(&[b" ".as_slice(), b"  ", b"\n"]);
    let equals = random.pick(&[b"=".as_slice(), b"=", b" = "]);
    let bare = !value.is_empty()
        && value
            .iter()
            .all(|&byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
    match random.below(6) {
        0 if bare => [space, name, equals, value].concat(),
        1 if !value.contains(&b'\'') => [space, name, equals, b"'", value, b"'"].concat(),
        _ => {
            let mut quoted = Vec::with_capacity(value.len());
            for &byte in value {
                match byte {
                    b'"' => quoted.extend_from_slice(b"&quot;"),
                    b'&' => quoted.extend_from_slice(b"&amp;"),
                    _ => quoted.push(byte),
                }
            }
            [space, name, equals, b"\"", quoted.as_slice(), b"\""].concat()
        }
    }
}

// A URL in each form the checks of a tg://emoji or a tg://time link read
// (td/telegram/LinkManager.cpp, LinkManager::check_tg_url_host()).
fn tg_url(random: &mut Random, host: &[u8], query: &[u8]) -> Vec<u8> {
    match random.below(16) {
        0 => [
            b"TG://".as_slice(),
            host.to_ascii_uppercase().as_slice(),
            b"?",
            query,
        ]
        .concat(),
        1 => [b"tg:".as_slice(), host, b"?", query].concat(),
        2 => [b"tg://".as_slice(), host, b"/?", query].concat(),
        3 => [b"tg://".as_slice(), host, b"?", query, b"#x"].concat(),
        4 => [b"tg://".as_slice(), host, b"?x=1&", query].concat(),
        5 => [b"tg://".as_slice(), host, b"s?", query].concat(),
        6 => [b"tg://".as_slice(), host].concat(),
        7 => [b"tg://".as_slice(), host, b"?x=1"].concat(),
        8 => [b"https://example.com/".as_slice(), host, b"?", query].concat(),
        _ => [b"tg://".as_slice(), host, b"?", query].concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::HashSet;

    fn holds(field: &[u8], piece: &[u8]) -> bool {
        field.windows(piece.len()).any(|window| window == piece)
    }

    fn writers(count: usize) -> Vec<Writer> {
        let mut random = Random(1);
        (0..count)
            .map(|index| draw_field(&mut random, SYNTAXES[index % 3].0))
            .collect()
    }

    fn written(syntax: Syntax, write: impl Fn(&mut Writer, &mut Random)) -> Vec<Writer> {
        let mut random = Random(1);
        (0..300)
            .map(|_| {
                let mut writer = Writer::new(syntax, vec![Class::Ascii], true);
                write(&mut writer, &mut random);
                writer
            })
            .collect()
    }

    #[test]
    fn a_seed_draws_the_same_markups_each_time() {
        let pairs = |markups: Vec<Option<Markup>>| -> Vec<Option<(Vec<u8>, Vec<u8>)>> {
            markups
                .into_iter()
                .map(|markup| markup.map(|markup| (markup.parse_mode, markup.field)))
                .collect()
        };

        assert_eq!(pairs(draw_markups(7, 300)), pairs(draw_markups(7, 300)));
    }

    #[test]
    fn the_markups_of_a_seed_hold_each_parse_mode() {
        let drawn = draw_markups(1, 2_000);
        let parse_modes: Vec<&[u8]> = drawn
            .iter()
            .flatten()
            .map(|markup| markup.parse_mode.as_slice())
            .collect();

        assert!(drawn.iter().any(Option::is_none), "a request without one");
        for (_, name) in SYNTAXES {
            assert!(parse_modes.contains(&name), "{}", name.escape_ascii());
            assert!(
                parse_modes
                    .iter()
                    .any(|mode| mode.eq_ignore_ascii_case(name) && *mode != name),
                "{} in another case",
                name.escape_ascii()
            );
        }
        for mode in OTHER_MODES {
            assert!(parse_modes.contains(&mode), "{}", mode.escape_ascii());
        }
    }

    #[test]
    fn each_listed_form_is_drawn_in_each_syntax_that_takes_it() {
        let writers = writers(9_000);
        let forms: HashSet<(Syntax, &[u8])> = writers
            .iter()
            .flat_map(|writer| writer.forms.iter().copied())
            .collect();
        let (html, v2, markdown) = (Syntax::Html, Syntax::MarkdownV2, Syntax::Markdown);
        let lists: [(&[Syntax], &[&[u8]]); 18] = [
            (&[html], &REFERENCES),
            (&[html], &HTML_FLAWS),
            (&[html], &HTML_TAGS),
            (&[html], &SPAN_CLASSES),
            (&[v2], &MARKDOWN_V2_FLAWS),
            (&[markdown], &MARKDOWN_FLAWS),
            (&[v2, markdown], &PRE_BREAKS),
            (&[html, v2, markdown], &LANGUAGES),
            (&[html, v2, markdown], &URLS),
            (&[html, v2, markdown], &OTHER_URLS),
            (&[html, v2], &EMOJI_IDS),
            (&[html, v2], &OTHER_EMOJI_IDS),
            (&[html, v2], &UNIX_TIMES),
            (&[html, v2], &OTHER_UNIX_TIMES),
            (&[html, v2], &FORMATS),
            (&[html, v2], &OTHER_FORMATS),
            (&[html], &[b"</>".as_slice(), b"</i>", b" >"]),
            (
                &[v2],
                &[b">".as_slice(), b"**>", b"||", b"||\n", b"||\r\n", b"\n>"],
            ),
        ];

        for (syntaxes, list) in lists {
            for &syntax in syntaxes {
                for &form in list {
                    assert!(
                        forms.contains(&(syntax, form)),
                        "{syntax:?}: {}",
                        form.escape_ascii()
                    );
                }
            }
        }
    }

    #[test]
    fn each_form_of_a_tag_and_a_tg_url_is_drawn() {
        let writers = writers(9_000);
        let held = |piece: &[u8]| writers.iter().any(|writer| holds(&writer.out, piece));

        // Markup that no other code writes.
        for piece in [
            b"HREF=".as_slice(),
            b"<pre><code",
            b" expandable",
            b"<blockquote>",
            b"TG://",
            b"tg:emoji",
            b"/?id=",
            b"#x)",
            b"?x=1&",
            b"tg://emojis",
            b"tg://emoji?x=1)",
            b"tg://time?x=1)",
            b"](\\t\\g:",
        ] {
            assert!(held(piece), "{}", piece.escape_ascii());
        }
    }

    #[test]
    fn the_fields_of_a_seed_reach_each_length_the_path_checks() {
        let writers = writers(6_000);

        for (case, found) in [
            (
                "an empty field",
                writers.iter().any(|writer| writer.out.is_empty()),
            ),
            (
                "a field at the server's cap",
                writers
                    .iter()
                    .any(|writer| writer.out.len() == TEXT_BYTES_MAX),
            ),
            (
                "a field one byte past it",
                writers
                    .iter()
                    .any(|writer| writer.out.len() == TEXT_BYTES_MAX + 1),
            ),
            (
                "a field far past it",
                writers
                    .iter()
                    .any(|writer| writer.out.len() >= 4 * TEXT_BYTES_MAX),
            ),
            (
                "a text at TDLib's limit",
                writers
                    .iter()
                    .any(|writer| writer.code_points == TEXT_CODE_POINTS_MAX),
            ),
            (
                "a text one code point past it",
                writers
                    .iter()
                    .any(|writer| writer.code_points == TEXT_CODE_POINTS_MAX + 1),
            ),
            (
                "a text at TDLib's limit on a caption",
                writers
                    .iter()
                    .any(|writer| writer.code_points == CAPTION_CODE_POINTS_MAX),
            ),
            (
                "a text one code point past a caption's limit",
                writers
                    .iter()
                    .any(|writer| writer.code_points == CAPTION_CODE_POINTS_MAX + 1),
            ),
        ] {
            assert!(found, "{case}");
        }
    }

    #[test]
    fn nested_links_reach_past_16_within_their_bound() {
        for (syntax, open) in [
            (Syntax::Html, b"<a>".as_slice()),
            (Syntax::MarkdownV2, b"["),
        ] {
            let writers = written(syntax, Writer::nested_links);

            let depths: Vec<usize> = writers
                .iter()
                .map(|writer| {
                    writer
                        .out
                        .chunks(open.len())
                        .take_while(|chunk| *chunk == open)
                        .count()
                })
                .collect();
            for (writer, depth) in writers.iter().zip(&depths) {
                assert!(
                    depth * writer.code_points <= NESTED_LINK_WORK_MAX,
                    "{syntax:?}: {depth} links around {} bytes",
                    writer.code_points
                );
            }
            assert!(depths.iter().any(|&depth| depth > 16), "{syntax:?}");
        }
    }

    #[test]
    fn tied_links_reach_each_side_of_16_inside_a_longer_bold_entity() {
        for (syntax, link, bold_end) in [
            (Syntax::Html, b"<a href".as_slice(), b"</b>".as_slice()),
            (Syntax::MarkdownV2, b"](", b"*"),
        ] {
            let writers = written(syntax, Writer::tied_links);

            let counts: Vec<usize> = writers
                .iter()
                .map(|writer| {
                    writer
                        .out
                        .windows(link.len())
                        .filter(|window| *window == link)
                        .count()
                })
                .collect();
            assert!(
                counts.iter().any(|&count| (2..=16).contains(&count)),
                "{syntax:?}"
            );
            assert!(counts.iter().any(|&count| count > 16), "{syntax:?}");
            let link_end: &[u8] = if syntax == Syntax::Html {
                b"</a>"
            } else {
                b")"
            };
            for writer in &writers {
                if let Some(rest) = writer.out.strip_suffix(bold_end) {
                    let after_links = rest.len() - 1;
                    assert!(rest[..after_links].ends_with(link_end), "{syntax:?}");
                    assert!(FILLER.contains(&rest[after_links]), "{syntax:?}");
                }
            }
        }
    }
}
