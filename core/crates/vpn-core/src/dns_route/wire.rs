// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! One DNS question for a TXT record, and its answer.

use anyhow::{Result, bail};

const TXT: u16 = 16;
const OPT: u16 = 41;
/// The largest answer that crosses the internet in one packet nearly everywhere.
pub const ANSWER_SIZE: u16 = 1232;

#[derive(Debug, PartialEq)]
pub enum Answer {
    Text(Vec<u8>),
    /// The resolver works, but the name has no such record.
    Missing,
    /// Too big for a packet, so it has to be asked for over TCP.
    Truncated,
}

pub fn question(id: u16, name: &str) -> Result<Vec<u8>> {
    let mut q = Vec::with_capacity(name.len() + 29);
    q.extend(id.to_be_bytes());
    q.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 1]);
    q.extend(encode_name(name)?);
    q.extend(TXT.to_be_bytes());
    q.extend([0, 1]);
    q.push(0);
    q.extend(OPT.to_be_bytes());
    q.extend(ANSWER_SIZE.to_be_bytes());
    q.extend([0; 6]);
    Ok(q)
}

fn encode_name(name: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(name.len() + 2);
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            bail!("not a name DNS can carry");
        }
        out.push(label.len() as u8);
        out.extend(label.bytes());
    }
    out.push(0);
    if out.len() > 255 {
        bail!("the name is too long");
    }
    Ok(out)
}

struct Reader<'a> {
    all: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let Some(part) = self.at.checked_add(n).and_then(|end| self.all.get(self.at..end)) else { bail!("the answer is cut short") };
        self.at += n;
        Ok(part)
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn skip_name(&mut self) -> Result<()> {
        loop {
            match self.take(1)?[0] {
                0 => return Ok(()),
                n if n & 0xC0 == 0xC0 => return self.take(1).map(drop),
                n if n & 0xC0 == 0 => drop(self.take(n as usize)?),
                _ => bail!("the answer holds a broken name"),
            }
        }
    }
}

/// The text records of the answer to `question(id, name)`. An answer to anything else is an error.
pub fn answer(id: u16, name: &str, packet: &[u8]) -> Result<Answer> {
    let mut r = Reader { all: packet, at: 0 };
    if r.u16()? != id {
        bail!("an answer to another question");
    }
    let flags = r.u16()?;
    if flags & 0x8000 == 0 {
        bail!("not an answer");
    }
    let (questions, answers) = (r.u16()?, r.u16()?);
    r.take(4)?;
    if questions != 1 || !r.take(encode_name(name)?.len())?.eq_ignore_ascii_case(&encode_name(name)?) || r.u16()? != TXT {
        bail!("an answer to another question");
    }
    r.take(2)?;
    match flags & 0xF {
        0 => {}
        3 => return Ok(Answer::Missing),
        code => bail!("the resolver answered with error {code}"),
    }
    if flags & 0x0200 != 0 {
        return Ok(Answer::Truncated);
    }
    for _ in 0..answers {
        r.skip_name()?;
        let kind = r.u16()?;
        r.take(6)?;
        let len = r.u16()? as usize;
        let data = r.take(len)?;
        if kind != TXT {
            continue;
        }
        let mut strings = Reader { all: data, at: 0 };
        let mut text = Vec::with_capacity(len);
        while strings.at < data.len() {
            let n = strings.take(1)?[0] as usize;
            text.extend(strings.take(n)?);
        }
        return Ok(Answer::Text(text));
    }
    Ok(Answer::Missing)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The packet a resolver would send back.
    pub fn reply(question: &[u8], code: u8, texts: &[&[u8]]) -> Vec<u8> {
        let end = 12 + question[12..].iter().position(|b| *b == 0).unwrap() + 5;
        let mut p = question[..end].to_vec();
        p[2] = 0x81;
        p[3] = 0x80 | code;
        p[7] = texts.len() as u8;
        p[11] = 0;
        for t in texts {
            p.extend([0xC0, 12, 0, 16, 0, 1, 0, 0, 0, 60]);
            let strings: Vec<u8> = t.chunks(255).flat_map(|c| std::iter::once(c.len() as u8).chain(c.iter().copied())).collect();
            p.extend((strings.len() as u16).to_be_bytes());
            p.extend(strings);
        }
        p
    }

    #[test]
    fn long_text_comes_back_whole() {
        let q = question(7, "12.a1.u.example").unwrap();
        let text = vec![b'x'; 1067];
        let p = reply(&q, 0, &[&text]);
        assert!(p.len() <= ANSWER_SIZE as usize);
        assert_eq!(answer(7, "12.a1.u.example", &p).unwrap(), Answer::Text(text));
    }

    #[test]
    fn other_answers_are_told_apart() {
        let q = question(7, "a.example").unwrap();
        assert_eq!(answer(7, "a.example", &reply(&q, 3, &[])).unwrap(), Answer::Missing);
        assert_eq!(answer(7, "A.Example", &reply(&q, 0, &[])).unwrap(), Answer::Missing);
        assert!(answer(7, "a.example", &reply(&q, 2, &[])).is_err());
        assert!(answer(8, "a.example", &reply(&q, 0, &[b"x"])).is_err());
        assert!(answer(7, "b.example", &reply(&q, 0, &[b"x"])).is_err());
        assert!(answer(7, "a.example", &q).is_err(), "the question itself");
        let mut cut = reply(&q, 0, &[b"x"]);
        cut[2] |= 2;
        assert_eq!(answer(7, "a.example", &cut).unwrap(), Answer::Truncated);
    }

    #[test]
    fn broken_packets_are_errors() {
        let q = question(7, "a.example").unwrap();
        let whole = reply(&q, 0, &[b"some text"]);
        for n in 0..whole.len() {
            assert!(answer(7, "a.example", &whole[..n]).is_err(), "cut at {n}");
        }
        for bad in ["", "a..b", "a b.example", &"x".repeat(64), &["abcdefgh"; 30].join(".")] {
            assert!(question(1, bad).is_err(), "{bad}");
        }
    }
}
