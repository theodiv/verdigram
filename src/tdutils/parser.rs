// Ported from tdutils/td/utils/Parser.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::mem;

use crate::tdutils::status::Result;

// Ported from tdutils/td/utils/Parser.h, ParserImpl, as ConstParser
// instantiates it.
pub(crate) struct ConstParser<'a> {
    data: &'a [u8], // from ptr_ to end_
    status: Result<()>,
}

impl<'a> ConstParser<'a> {
    // Ported from tdutils/td/utils/Parser.h, ParserImpl::ParserImpl(SliceT data).
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            status: Ok(()),
        }
    }

    // Ported from tdutils/td/utils/Parser.h,
    // ParserImpl::read_till_nofail(Slice str).
    pub(crate) fn read_till_nofail(&mut self, str: &[u8]) -> &'a [u8] {
        if self.status.is_err() {
            return &[];
        }
        let mut best_till = self.data.len();
        for &c in str {
            let till = self.data.iter().position(|&b| b == c);
            if let Some(till) = till.filter(|&till| till < best_till) {
                best_till = till;
            }
        }
        let (result, rest) = self.data.split_at_checked(best_till).unwrap_or_default();
        self.data = rest;
        result
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::read_all().
    pub(crate) fn read_all(&mut self) -> &'a [u8] {
        mem::take(&mut self.data)
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::try_skip(Slice prefix).
    pub(crate) fn try_skip(&mut self, prefix: &[u8]) -> bool {
        if !self.data.starts_with(prefix) {
            return false;
        }
        self.advance(prefix.len());
        true
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::advance().
    fn advance(&mut self, diff: usize) {
        // Upstream asserts CHECK(ptr_ <= end_) after the step.
        self.data = self.data.get(diff..).unwrap_or_default();
    }
}
