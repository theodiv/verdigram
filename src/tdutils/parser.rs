// Ported from tdutils/td/utils/Parser.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::mem;

use crate::tdutils::status::{Result, Status};

// Ported from tdutils/td/utils/Parser.h, ParserImpl, as ConstParser
// instantiates it.
pub(crate) struct ConstParser<'a> {
    data: &'a [u8],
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

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::empty().
    pub(crate) fn empty(&self) -> bool {
        self.data.is_empty()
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

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::read_while().
    pub(crate) fn read_while(&mut self, f: impl Fn(u8) -> bool) -> &'a [u8] {
        let till = self.data.iter().position(|&c| !f(c));
        let (result, rest) = self
            .data
            .split_at_checked(till.unwrap_or(self.data.len()))
            .unwrap_or_default();
        self.data = rest;
        result
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::read_all().
    pub(crate) fn read_all(&mut self) -> &'a [u8] {
        mem::take(&mut self.data)
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::peek_char().
    pub(crate) fn peek_char(&self) -> u8 {
        self.data.first().copied().unwrap_or(0)
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::skip().
    pub(crate) fn skip(&mut self, c: u8) {
        if self.status.is_err() {
            return;
        }
        if self.data.first() != Some(&c) {
            self.status = Err(Status::error(
                0,
                [b"Skip '".as_slice(), &[c], b"' failed"].concat(),
            ));
            return;
        }
        self.advance(1);
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::try_skip(char c).
    pub(crate) fn try_skip_char(&mut self, c: u8) -> bool {
        if self.data.first() == Some(&c) {
            self.advance(1);
            return true;
        }
        false
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::try_skip(Slice prefix).
    pub(crate) fn try_skip(&mut self, prefix: &[u8]) -> bool {
        if !self.data.starts_with(prefix) {
            return false;
        }
        self.advance(prefix.len());
        true
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::skip_till_not().
    fn skip_till_not(&mut self, str: &[u8]) {
        while let [c, rest @ ..] = self.data {
            if !str.contains(c) {
                break;
            }
            self.data = rest;
        }
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::skip_whitespaces().
    pub(crate) fn skip_whitespaces(&mut self) {
        self.skip_till_not(b" \t\r\n");
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::data().
    pub(crate) fn data(&self) -> &'a [u8] {
        self.data
    }

    // Ported from tdutils/td/utils/Parser.h, ParserImpl::advance().
    pub(crate) fn advance(&mut self, diff: usize) {
        self.data = self.data.get(diff..).unwrap_or_default();
    }
}

// Ported from tdutils/td/utils/Parser.h, Parser, without its mutable data.
pub(crate) type Parser<'a> = ConstParser<'a>;
