// Ported from td/telegram/OptionManager.h and td/telegram/OptionManager.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdutils::strings::to_integer;

// Ported from td/telegram/OptionManager.h, OptionManager, with the options it
// sets by default that the paths read.
pub(crate) struct OptionManager;

// Ported from td/telegram/OptionManager.cpp, OptionManager::OptionManager(),
// each default the paths read as set_option_integer() stores it.
const OPTIONS: [(&str, &str); 2] = [
    ("message_caption_length_max", "I1024"),
    ("message_text_length_max", "I4096"),
];

impl OptionManager {
    // Ported from td/telegram/OptionManager.cpp,
    // OptionManager::get_option_boolean().
    pub(crate) fn get_option_boolean(&self, name: &str, default_value: bool) -> bool {
        let value = self.get_option(name);
        if value.is_empty() {
            return default_value;
        }
        if value == "Btrue" {
            return true;
        }
        if value == "Bfalse" {
            return false;
        }
        default_value
    }

    // Ported from td/telegram/OptionManager.cpp,
    // OptionManager::get_option_integer().
    pub(crate) fn get_option_integer(&self, name: &str, default_value: i64) -> i64 {
        let value = self.get_option(name);
        if value.is_empty() {
            return default_value;
        }
        let Some(integer) = value.strip_prefix('I') else {
            return default_value;
        };
        to_integer::<i64>(integer.as_bytes())
    }

    // Ported from td/telegram/OptionManager.cpp, OptionManager::get_option().
    fn get_option(&self, name: &str) -> &str {
        // The server sets none of the options the paths read.
        OPTIONS
            .iter()
            .find(|(option, _)| *option == name)
            .map_or("", |(_, value)| value)
    }
}

#[cfg(test)]
mod tests;
