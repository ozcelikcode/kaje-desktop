//! Dosya adından bülten ve tarih tanıma. Sonuç yalnız bilgi/uyarı içindir
//! (AGENTS.md kural 7).
//!
//! `recognize_bulletin` yalnız **sıralama** dosyaları için çağrılır: haber
//! dosyası adları bülten içermez ve benzerlik eşleşmesi onlarda yanlış pozitif
//! verir (ör. `DÜNYA AJANDASI` ~ `DUNYA` alias'ı). `recognize_date` iki tür için
//! de çağrılır; aradaki fark `FileKind` ile verilir.

use std::ops::Range;

use chrono::{Datelike, NaiveDate, Timelike};

use super::filename::{Token, normalize_filename, normalize_phrase};
use super::{Bulletin, BulletinId, BulletinRecognition, DateRecognition};

/// Adın türü: tek başına sayı sıralamada bülten saati, haberde ayın günüdür.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Ranking,
    News,
}

const FILLERS: [&str; 7] = [
    "SIRALAMA",
    "SIRALAMASI",
    "BULTEN",
    "BULTENI",
    "KJ",
    "HABER",
    "DOCX",
];

const MONTHS: [&str; 12] = [
    "OCAK", "SUBAT", "MART", "NISAN", "MAYIS", "HAZIRAN", "TEMMUZ", "AGUSTOS", "EYLUL", "EKIM",
    "KASIM", "ARALIK",
];

/// Benzerlik eşiği: kalıp kelime 5+ harfse 1 düzenleme, daha kısaysa tam eşleşme.
const FUZZY_MIN_CHARS: usize = 5;

fn levenshtein_at_most_one(a: &[char], b: &[char]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if long.len() - short.len() > 1 {
        return false;
    }
    let Some(first_diff) = short.iter().zip(long).position(|(x, y)| x != y) else {
        return true;
    };
    if short.len() == long.len() {
        short[first_diff + 1..] == long[first_diff + 1..]
    } else {
        short[first_diff..] == long[first_diff + 1..]
    }
}

fn word_matches(pattern: &str, word: &str) -> bool {
    if pattern == word {
        return true;
    }
    let p: Vec<char> = pattern.chars().collect();
    if p.len() < FUZZY_MIN_CHARS {
        return false;
    }
    let w: Vec<char> = word.chars().collect();
    levenshtein_at_most_one(&p, &w)
}

fn token_matches(pattern: &Token, token: &Token) -> bool {
    match (pattern, token) {
        (Token::Word(p), Token::Word(w)) => word_matches(p, w),
        (Token::Number(p), Token::Number(n)) => p == n,
        (p, t) => p == t,
    }
}

fn is_filler(token: &Token) -> bool {
    matches!(token, Token::Word(w) if FILLERS.iter().any(|f| word_matches(f, w)))
}

/// Ay adının numarası (1–12). İki aya eşit yakınsa ay sayılmaz.
fn month_number(word: &str) -> Option<u32> {
    if let Some(i) = MONTHS.iter().position(|m| *m == word) {
        return u32::try_from(i + 1).ok();
    }
    let mut hits = MONTHS
        .iter()
        .enumerate()
        .filter(|(_, m)| word_matches(m, word));
    let (i, _) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    u32::try_from(i + 1).ok()
}

fn day_number(token: &Token) -> Option<u32> {
    match token {
        Token::Number(n) if (1..=2).contains(&n.len()) => {
            n.parse().ok().filter(|d| (1..=31).contains(d))
        }
        _ => None,
    }
}

struct DateSpan {
    span: Range<usize>,
    day: u32,
    month: u32,
    year: Option<i32>,
}

/// Ad içindeki tarih kalıpları: sayısal tarih token'ı veya `dd AY [yyyy]`.
fn date_spans(tokens: &[Token]) -> Vec<DateSpan> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if let Token::Date { day, month, year } = &tokens[i] {
            out.push(DateSpan {
                span: i..i + 1,
                day: *day,
                month: *month,
                year: *year,
            });
            i += 1;
            continue;
        }
        let month = match tokens.get(i + 1) {
            Some(Token::Word(w)) => month_number(w),
            _ => None,
        };
        if let (Some(day), Some(month)) = (day_number(&tokens[i]), month) {
            let year = match tokens.get(i + 2) {
                Some(Token::Number(y)) if y.len() == 4 => y.parse().ok(),
                _ => None,
            };
            let end = if year.is_some() { i + 3 } else { i + 2 };
            out.push(DateSpan {
                span: i..end,
                day,
                month,
                year,
            });
            i = end;
            continue;
        }
        i += 1;
    }
    out
}

/// Yılsız tarihte önceki/aynı/sonraki yıl adaylarından `today`'e en yakın geçerli
/// olanı seçilir (Aralık sonunda `02 OCAK` → gelecek yıl).
fn resolve_date(d: &DateSpan, today: NaiveDate) -> Option<NaiveDate> {
    if let Some(year) = d.year {
        return NaiveDate::from_ymd_opt(year, d.month, d.day);
    }
    [today.year() - 1, today.year(), today.year() + 1]
        .into_iter()
        .filter_map(|y| NaiveDate::from_ymd_opt(y, d.month, d.day))
        .min_by_key(|date| (*date - today).num_days().abs())
}

/// Dosya adından tarihi tanır. Farklı iki tarih bulunursa `Unknown`.
pub fn recognize_date(name: &str, kind: FileKind, today: NaiveDate) -> DateRecognition {
    let tokens = normalize_filename(name).tokens;
    let mut dates: Vec<NaiveDate> = date_spans(&tokens)
        .iter()
        .filter_map(|d| resolve_date(d, today))
        .collect();
    if dates.is_empty() && kind == FileKind::News {
        dates.extend(lone_day(&tokens, today));
    }
    dates.dedup();
    match dates.as_slice() {
        [only] => DateRecognition::Recognized(*only),
        _ => DateRecognition::Unknown,
    }
}

/// Haber dosyası: dolgu kelimeleri dışında tek bir 1–2 haneli sayı → bu ayın o günü.
fn lone_day(tokens: &[Token], today: NaiveDate) -> Option<NaiveDate> {
    let mut rest = tokens.iter().filter(|t| !is_filler(t));
    let day = day_number(rest.next()?)?;
    if rest.next().is_some() {
        return None;
    }
    NaiveDate::from_ymd_opt(today.year(), today.month(), day)
}

struct Hit {
    span: Range<usize>,
    bulletin: usize,
    /// Benzerlikle (tam değil) eşleşen token sayısı; 0 = tam eşleşme.
    fuzzy: usize,
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

/// Ad ve alias eşleşmeleri; kelime sınırlıdır (token dizisi olarak eşlenir).
fn phrase_hits(tokens: &[Token], bulletins: &[Bulletin]) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (b, bulletin) in bulletins.iter().enumerate() {
        let phrases = std::iter::once(&bulletin.name).chain(&bulletin.aliases);
        for phrase in phrases {
            let pattern = normalize_phrase(phrase).tokens;
            if pattern.is_empty() || pattern.len() > tokens.len() {
                continue;
            }
            for start in 0..=tokens.len() - pattern.len() {
                let window = &tokens[start..start + pattern.len()];
                if pattern.iter().zip(window).all(|(p, t)| token_matches(p, t)) {
                    hits.push(Hit {
                        span: start..start + pattern.len(),
                        bulletin: b,
                        fuzzy: pattern.iter().zip(window).filter(|(p, t)| p != t).count(),
                    });
                }
            }
        }
    }
    hits
}

/// `15`, `08`, `8` → (15|8, None); `1500`, `800` → (saat, dakika).
fn parse_time(token: &Token) -> Option<(u32, Option<u32>)> {
    let Token::Number(n) = token else {
        return None;
    };
    let value: u32 = n.parse().ok()?;
    let (hour, minute) = match n.len() {
        1 | 2 => (value, None),
        3 | 4 => (value / 100, Some(value % 100)),
        _ => return None,
    };
    (hour < 24 && minute.is_none_or(|m| m < 60)).then_some((hour, minute))
}

fn starts_at(bulletin: &Bulletin, hour: u32, minute: Option<u32>) -> bool {
    bulletin.start.hour() == hour && minute.is_none_or(|m| bulletin.start.minute() == m)
}

/// Kalan sayılardan saat eşleşmeleri. `15 00` gibi ayrı yazılmış dakika da okunur.
fn hour_hits(tokens: &[Token], free: &[bool], bulletins: &[Bulletin]) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let Some((hour, minute)) = free[i].then(|| parse_time(&tokens[i])).flatten() else {
            i += 1;
            continue;
        };
        let mut span = i..i + 1;
        let mut minute = minute;
        if minute.is_none()
            && free.get(i + 1) == Some(&true)
            && let Some(Token::Number(m)) = tokens.get(i + 1)
            && let Some(m) = (m.len() == 2)
                .then(|| m.parse::<u32>().ok())
                .flatten()
                .filter(|m| *m == 0 || bulletins.iter().any(|b| starts_at(b, hour, Some(*m))))
        {
            minute = Some(m);
            span = i..i + 2;
        }
        for (b, bulletin) in bulletins.iter().enumerate() {
            if starts_at(bulletin, hour, minute) {
                hits.push(Hit {
                    span: span.clone(),
                    bulletin: b,
                    fuzzy: 0,
                });
            }
        }
        i = span.end;
    }
    hits
}

/// Dosya adından bülteni tanır.
///
/// Ad/alias eşleşmelerinde en uzun olan kazanır ve token'larını tüketir
/// (`ANA HABERE DOGRU` ⊃ `ANA HABER`); aynı uzunlukta tam eşleşme benzerlik
/// eşleşmesinden önce gelir (`ANA HABER` → 19, `ANA HABERE` alias'ı → 18). Kalan
/// sayılar saat olarak okunur, tarih içindeki sayılar hariç. Kalan bilgiler
/// farklı bültenleri gösteriyorsa her zaman `Ambiguous` (sessiz seçim yok).
pub fn recognize_bulletin(name: &str, bulletins: &[Bulletin]) -> BulletinRecognition {
    let tokens = normalize_filename(name).tokens;
    let mut free = vec![true; tokens.len()];
    for d in date_spans(&tokens) {
        free[d.span].fill(false);
    }

    let mut phrases = phrase_hits(&tokens, bulletins);
    phrases.retain(|h| free[h.span.clone()].iter().all(|f| *f));
    phrases.sort_by_key(|h| (std::cmp::Reverse(h.span.len()), h.fuzzy, h.span.start));
    let mut accepted: Vec<Hit> = Vec::new();
    for hit in phrases {
        let clashes = accepted
            .iter()
            .any(|a| overlaps(&a.span, &hit.span) && (a.span != hit.span || a.fuzzy < hit.fuzzy));
        if !clashes {
            accepted.push(hit);
        }
    }
    for hit in &accepted {
        free[hit.span.clone()].fill(false);
    }
    accepted.extend(hour_hits(&tokens, &free, bulletins));

    let mut winners: Vec<usize> = accepted.iter().map(|h| h.bulletin).collect();
    winners.sort_unstable();
    winners.dedup();
    let ids: Vec<BulletinId> = winners.iter().map(|&b| bulletins[b].id.clone()).collect();
    match ids.as_slice() {
        [] => BulletinRecognition::Unknown,
        [only] => BulletinRecognition::Recognized(only.clone()),
        _ => BulletinRecognition::Ambiguous(ids),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bir_duzenleme_mesafesi() {
        assert!(word_matches("SIRALAMA", "SIRALMA"));
        assert!(word_matches("BULTENI", "BULTNI"));
        assert!(word_matches("SABAHLAR", "SABAHLR"));
        assert!(word_matches("SUBAT", "UUBAT"));
        assert!(word_matches("SUBAT", "SUBT"));
        assert!(!word_matches("SUBAT", "SBT"));
        assert!(!word_matches("OGLE", "OGLA"), "4 harfte tam eşleşme");
        assert!(!word_matches("KJ", "K"));
    }

    #[test]
    fn ay_adlari() {
        assert_eq!(month_number("SUBAT"), Some(2));
        assert_eq!(month_number("UUBAT"), Some(2));
        assert_eq!(month_number("SUBT"), Some(2));
        assert_eq!(month_number("TEMUZ"), Some(7));
        assert_eq!(month_number("OCAK"), Some(1));
        assert_eq!(month_number("OCK"), None);
        assert_eq!(month_number("SABAH"), None);
    }

    #[test]
    fn saat_okuma() {
        assert_eq!(parse_time(&Token::Number("08".into())), Some((8, None)));
        assert_eq!(
            parse_time(&Token::Number("1500".into())),
            Some((15, Some(0)))
        );
        assert_eq!(parse_time(&Token::Number("2460".into())), None);
        assert_eq!(
            parse_time(&Token::Number("99999999999999999999".into())),
            None
        );
    }
}
