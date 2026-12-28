// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Country codes, and the country a server's name gives. The window reads names the same way (`country.ts`).

/// ISO 3166-1 alpha-2, and XK for Kosovo.
const CODES: &str = "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW XK";
/// Pairs in server names that mean something else than a country.
const NOT_COUNTRY: &[&str] = &["CF", "ID", "LA", "SS", "TV", "WS"];
/// Codes that are also English words. They count only next to a number or a separator, as in NO-1.
const ALSO_WORDS: &[&str] = &["AM", "AS", "AT", "BE", "DO", "IN", "IS", "IT", "ME", "MY", "NO", "SO", "TO"];

/// Whether `code` is a country's two capital letters.
pub fn valid(code: &str) -> bool {
    code.len() == 2 && CODES.split(' ').any(|c| c == code)
}

/// A code as someone may write it, in the form used everywhere else.
pub fn normal(code: &str) -> Option<String> {
    let c = code.trim().to_ascii_uppercase();
    let c = if c == "UK" { "GB".to_string() } else { c };
    valid(&c).then_some(c)
}

/// The country a server's name gives, from a flag emoji or a separate code such as DE.
pub fn named(name: &str) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    let flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c).then(|| (b'A' + (c as u32 - 0x1F1E6) as u8) as char);
    if let Some(code) = chars.windows(2).find_map(|w| Some(String::from_iter([flag(w[0])?, flag(w[1])?]))) {
        return normal(&code);
    }
    let mut start = 0;
    let mut words = Vec::new();
    for i in 0..=chars.len() {
        if i == chars.len() || !chars[i].is_ascii_alphabetic() {
            // A letter or digit right before means it's part of a longer word.
            if i > start && (start == 0 || !chars[start - 1].is_ascii_digit()) {
                words.push((start, i));
            }
            start = i + 1;
        }
    }
    let text = |(a, b): (usize, usize)| chars[a..b].iter().collect::<String>();
    if words.iter().any(|&w| text(w) == "USA") {
        return Some("US".into());
    }
    words.into_iter().find_map(|w| {
        let code = text(w);
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_uppercase()) || NOT_COUNTRY.contains(&code.as_str()) {
            return None;
        }
        let before = chars[..w.0].iter().rev().find(|c| !c.is_whitespace());
        let after = chars[w.1..].iter().find(|c| !c.is_whitespace());
        // 50 GB is an amount of data.
        if code == "GB" && before.is_some_and(char::is_ascii_digit) {
            return None;
        }
        let beside = before.is_some_and(|c| "-_|[(".contains(*c)) || after.is_some_and(|c| c.is_ascii_digit() || "-_|])".contains(*c));
        if ALSO_WORDS.contains(&code.as_str()) && !beside {
            return None;
        }
        normal(&code)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_its_country() {
        let is = |name: &str, code: &str| assert_eq!(named(name).as_deref(), Some(code), "{name}");
        is("🇩🇪 Frankfurt", "DE");
        is("DE-1", "DE");
        is("[NL] fast", "NL");
        is("vip | UK 3", "GB");
        is("USA 2", "US");
        is("DE1", "DE");
        is("NO-1", "NO");
        is("Server IR", "IR");
        for name in ["50 GB left", "Come to me", "TO THE MOON", "WS TLS", "SS 443", "CF-1", "LA 2", "Frankfurt", "VIP", "1DE", "", "Германия"] {
            assert_eq!(named(name), None, "{name}");
        }
    }

    #[test]
    fn codes_are_read_in_any_case() {
        assert_eq!(normal(" de "), Some("DE".into()));
        assert_eq!(normal("uk"), Some("GB".into()));
        assert_eq!(normal("ZZ"), None);
        assert!(!valid("D") && !valid("D ") && valid("IR"));
    }
}
