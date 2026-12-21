// Ported from tdutils/td/utils/algorithm.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::mem;

// Ported from tdutils/td/utils/algorithm.h, remove_if().
pub(crate) fn remove_if<T>(v: &mut Vec<T>, f: impl Fn(&T) -> bool) -> bool {
    let size = v.len();
    // Retaining keeps the remaining elements in their order, as upstream's
    // moves do.
    v.retain(|x| !f(x));
    v.len() != size
}

// Ported from tdutils/td/utils/algorithm.h,
// combine(vector<T> &destination, vector<T> &&source).
pub(crate) fn combine<T>(destination: &mut Vec<T>, mut source: Vec<T>) {
    if destination.len() < source.len() {
        mem::swap(destination, &mut source);
    }
    if source.is_empty() {
        return;
    }
    // Extending moves each element in order and consumes source, as upstream's
    // loop and its reset_to_empty() do.
    destination.extend(source);
}

#[cfg(test)]
mod tests;
