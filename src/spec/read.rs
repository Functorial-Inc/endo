// @arch module core: Decide whether bytes are a spec file worth parsing, proved never to crash
//! The first code that touches a spec file, with no I/O, allocation or recursion.
//! `proofs/` translates this file to Lean with Aeneas and proves that it returns a verdict for
//! every input. Keep this file free of dependencies, and run `proofs/check` after changing it.

/// A spec file has to be smaller than this many bytes: 64 MiB.
pub const LIMIT: usize = 67_108_864;
/// Lists and objects nest at most this deep. One bit of `Reader::objects` remembers each.
pub const DEPTH: u32 = 64;

#[derive(Clone, Copy)]
pub enum Verdict {
    /// One complete JSON value.
    Accept,
    TooLarge,
    /// Offset of the bracket that nests too deep.
    TooDeep(usize),
    /// Offset of the first byte that cannot continue a JSON value in UTF-8.
    Malformed(usize),
    /// The file ends inside a value.
    Unfinished,
}

/// What the next byte may be.
#[derive(Clone, Copy)]
pub enum At {
    Value,
    /// A value, or the end of an empty list.
    First,
    /// A name, or the end of an empty object.
    FirstName,
    Name,
    Colon,
    /// After a value: a comma, a closing bracket, or only spaces at the end.
    After,
    /// Inside a string. True for a name in an object.
    Text(bool),
    Escape(bool),
    /// Inside a character of several bytes: how many follow the next one, and its bounds.
    Tail(bool, u8, u8, u8),
    /// Hexadecimal digits still to come after `\u`: this many and one more.
    Hex(bool, u8),
    Minus,
    Zero,
    Digits,
    Point,
    Fraction,
    Exponent,
    ExponentSign,
    ExponentDigits,
    /// Inside `true`, `false` or `null`.
    Tr,
    Tru,
    True,
    Fa,
    Fal,
    Fals,
    False,
    Nu,
    Nul,
    Null,
}

#[derive(Clone, Copy)]
pub struct Reader {
    pub at: At,
    pub depth: u32,
    /// A stack of bits, the innermost lowest: 1 for an object, 0 for a list.
    pub objects: u64,
}

#[derive(Clone, Copy)]
pub enum Next {
    Go(Reader),
    Deep,
    Bad,
}

fn space(b: u8) -> bool {
    b == b' ' || b == b'\n' || b == b'\r' || b == b'\t'
}

// Spelled out, so that the proof needs no model of the standard library.
#[allow(clippy::manual_is_ascii_check)]
fn digit(b: u8) -> bool {
    matches!(b, b'0'..=b'9')
}

fn hex(b: u8) -> bool {
    digit(b) || matches!(b, b'a'..=b'f' | b'A'..=b'F')
}

fn go(r: Reader, at: At) -> Next {
    Next::Go(Reader {
        at,
        depth: r.depth,
        objects: r.objects,
    })
}

fn when(ok: bool, r: Reader, at: At) -> Next {
    if ok {
        go(r, at)
    } else {
        Next::Bad
    }
}

fn enter(r: Reader, object: bool) -> Next {
    if r.depth >= DEPTH {
        return Next::Deep;
    }
    let outer = r.objects << 1;
    if object {
        Next::Go(Reader {
            at: At::FirstName,
            depth: r.depth + 1,
            objects: outer | 1,
        })
    } else {
        Next::Go(Reader {
            at: At::First,
            depth: r.depth + 1,
            objects: outer,
        })
    }
}

fn leave(r: Reader, object: bool) -> Next {
    if r.depth == 0 || (r.objects & 1 == 1) != object {
        return Next::Bad;
    }
    Next::Go(Reader {
        at: At::After,
        depth: r.depth - 1,
        objects: r.objects >> 1,
    })
}

fn value(r: Reader, b: u8) -> Next {
    match b {
        b'{' => enter(r, true),
        b'[' => enter(r, false),
        b'"' => go(r, At::Text(false)),
        b'-' => go(r, At::Minus),
        b'0' => go(r, At::Zero),
        b't' => go(r, At::Tr),
        b'f' => go(r, At::Fa),
        b'n' => go(r, At::Nu),
        _ => when(digit(b), r, At::Digits),
    }
}

fn after(r: Reader, b: u8) -> Next {
    if space(b) {
        go(r, At::After)
    } else if b == b',' {
        if r.depth == 0 {
            Next::Bad
        } else if r.objects & 1 == 1 {
            go(r, At::Name)
        } else {
            go(r, At::Value)
        }
    } else if b == b'}' {
        leave(r, true)
    } else if b == b']' {
        leave(r, false)
    } else {
        Next::Bad
    }
}

fn text(r: Reader, b: u8, name: bool) -> Next {
    if b == b'"' {
        go(r, if name { At::Colon } else { At::After })
    } else if b == b'\\' {
        go(r, At::Escape(name))
    } else if b < 0x80 {
        when(b >= 0x20, r, At::Text(name))
    } else {
        lead(r, b, name)
    }
}

/// The first byte of a character of several bytes. The bounds leave out what UTF-8 forbids:
/// longer forms than needed, surrogates and numbers past the last character.
fn lead(r: Reader, b: u8, name: bool) -> Next {
    match b {
        0xc2..=0xdf => go(r, At::Tail(name, 0, 0x80, 0xbf)),
        0xe0 => go(r, At::Tail(name, 1, 0xa0, 0xbf)),
        0xed => go(r, At::Tail(name, 1, 0x80, 0x9f)),
        0xe1..=0xef => go(r, At::Tail(name, 1, 0x80, 0xbf)),
        0xf0 => go(r, At::Tail(name, 2, 0x90, 0xbf)),
        0xf1..=0xf3 => go(r, At::Tail(name, 2, 0x80, 0xbf)),
        0xf4 => go(r, At::Tail(name, 2, 0x80, 0x8f)),
        _ => Next::Bad,
    }
}

fn tail(r: Reader, b: u8, name: bool, more: u8, low: u8, high: u8) -> Next {
    if b < low || b > high {
        Next::Bad
    } else if more == 0 {
        go(r, At::Text(name))
    } else {
        go(r, At::Tail(name, more - 1, 0x80, 0xbf))
    }
}

fn escape(r: Reader, b: u8, name: bool) -> Next {
    match b {
        b'u' => go(r, At::Hex(name, 3)),
        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => go(r, At::Text(name)),
        _ => Next::Bad,
    }
}

/// Digits of a number, then whatever may follow it.
fn number(r: Reader, b: u8, at: At, point: bool, exponent: bool) -> Next {
    if point && b == b'.' {
        go(r, At::Point)
    } else if exponent && (b == b'e' || b == b'E') {
        go(r, At::Exponent)
    } else if digit(b) {
        go(r, at)
    } else {
        after(r, b)
    }
}

// @arch node: Take one byte of a JSON value
pub fn step(r: Reader, b: u8) -> Next {
    match r.at {
        At::Value => {
            if space(b) {
                Next::Go(r)
            } else {
                value(r, b)
            }
        }
        At::First => {
            if space(b) {
                Next::Go(r)
            } else if b == b']' {
                leave(r, false)
            } else {
                value(r, b)
            }
        }
        At::FirstName => {
            if space(b) {
                Next::Go(r)
            } else if b == b'}' {
                leave(r, true)
            } else {
                when(b == b'"', r, At::Text(true))
            }
        }
        At::Name => {
            if space(b) {
                Next::Go(r)
            } else {
                when(b == b'"', r, At::Text(true))
            }
        }
        At::Colon => {
            if space(b) {
                Next::Go(r)
            } else {
                when(b == b':', r, At::Value)
            }
        }
        At::After => after(r, b),
        At::Text(name) => text(r, b, name),
        At::Tail(name, more, low, high) => tail(r, b, name, more, low, high),
        At::Escape(name) => escape(r, b, name),
        At::Hex(name, more) => {
            if !hex(b) {
                Next::Bad
            } else if more == 0 {
                go(r, At::Text(name))
            } else {
                go(r, At::Hex(name, more - 1))
            }
        }
        At::Minus => {
            if b == b'0' {
                go(r, At::Zero)
            } else {
                when(digit(b), r, At::Digits)
            }
        }
        At::Zero => {
            if digit(b) {
                Next::Bad
            } else {
                number(r, b, At::Zero, true, true)
            }
        }
        At::Digits => number(r, b, At::Digits, true, true),
        At::Point => when(digit(b), r, At::Fraction),
        At::Fraction => number(r, b, At::Fraction, false, true),
        At::Exponent => {
            if b == b'+' || b == b'-' {
                go(r, At::ExponentSign)
            } else {
                when(digit(b), r, At::ExponentDigits)
            }
        }
        At::ExponentSign => when(digit(b), r, At::ExponentDigits),
        At::ExponentDigits => number(r, b, At::ExponentDigits, false, false),
        At::Tr => when(b == b'r', r, At::Tru),
        At::Tru => when(b == b'u', r, At::True),
        At::True => when(b == b'e', r, At::After),
        At::Fa => when(b == b'a', r, At::Fal),
        At::Fal => when(b == b'l', r, At::Fals),
        At::Fals => when(b == b's', r, At::False),
        At::False => when(b == b'e', r, At::After),
        At::Nu => when(b == b'u', r, At::Nul),
        At::Nul => when(b == b'l', r, At::Null),
        At::Null => when(b == b'l', r, At::After),
    }
}

/// The input may stop here: outside every bracket, with a whole value read.
fn complete(r: Reader) -> bool {
    r.depth == 0
        && matches!(
            r.at,
            At::After | At::Zero | At::Digits | At::Fraction | At::ExponentDigits
        )
}

// @arch node: Judge a whole file before anything else reads it
pub fn check(data: &[u8]) -> Verdict {
    if data.len() >= LIMIT {
        return Verdict::TooLarge;
    }
    let mut r = Reader {
        at: At::Value,
        depth: 0,
        objects: 0,
    };
    let mut i = 0;
    while i < data.len() {
        match step(r, data[i]) {
            Next::Go(next) => r = next,
            Next::Deep => return Verdict::TooDeep(i),
            Next::Bad => return Verdict::Malformed(i),
        }
        i += 1;
    }
    if complete(r) {
        Verdict::Accept
    } else {
        Verdict::Unfinished
    }
}
