//! Dosya adını tanıma için normalize eder: uzantı atılır, Türkçe büyük harf,
//! ASCII katlama, ayraçlar tek boşluk. Saat (`15:00`, `15.00`) ve sayısal
//! tarih (`13.07.2026`, `04-02-2026`, `13.07`) biçimleri tek token kalır.

use crate::text::tr_upper;

/// Bu kadar karakterden sonrası işlenmez; dosya adları 255 karakteri geçmez.
const MAX_NAME_CHARS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Harflerden oluşan kelime, ASCII katlanmış büyük harf (ör. `SUBAT`).
    Word(String),
    /// Yalnız ASCII rakam; saat biçimleri birleşik gelir (`15.00` → `1500`).
    Number(String),
    /// Sayısal tarih. Yıl yoksa `None`. Geçerlilik tanıma sırasında denetlenir.
    Date {
        day: u32,
        month: u32,
        year: Option<i32>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedName {
    pub tokens: Vec<Token>,
    /// Token'ların tek boşlukla birleşimi; tarih `13.07.2026` biçiminde yazılır.
    pub folded: String,
}

/// Dosya adını normalize eder (uzantı atılır).
/// Dosya adı bir sıralama dosyasını mı gösteriyor? Yalnız adında `SIRALAMA` /
/// `SIRALAMASI` sözcüğü geçen ve DSF olmayan dosyalar sıralama sayılır. Adında bülten adı
/// geçmesi yetmez: haber dosyaları da sıklıkla bülten adıyla adlandırılır ("SABAH.docx").
pub fn is_ranking_name(name: &str) -> bool {
    if name.to_uppercase().contains("DSF") {
        return false;
    }
    normalize_filename(name).tokens.iter().any(
        |token| matches!(token, Token::Word(word) if matches!(word.as_str(), "SIRALAMA" | "SIRALAMASI")),
    )
}

pub fn normalize_filename(name: &str) -> NormalizedName {
    normalize_phrase(strip_extension(name))
}

/// Uzantısız ifadeyi (bülten adı, alias) dosya adıyla aynı kurallarla normalize eder.
pub(crate) fn normalize_phrase(text: &str) -> NormalizedName {
    let limited: String = text.chars().take(MAX_NAME_CHARS).collect();
    let folded_chars: String = tr_upper(&limited).chars().filter_map(fold_char).collect();
    let tokens = tokenize(&lex(&folded_chars));
    let folded = tokens
        .iter()
        .map(|t| match t {
            Token::Word(w) | Token::Number(w) => w.clone(),
            Token::Date { day, month, year } => match year {
                Some(y) => format!("{day:02}.{month:02}.{y}"),
                None => format!("{day:02}.{month:02}"),
            },
        })
        .collect::<Vec<_>>()
        .join(" ");
    NormalizedName { tokens, folded }
}

/// Son noktadan sonrası 1–5 ASCII harf/rakamsa ve en az bir harf içeriyorsa uzantıdır.
/// Böylece `13.07.2026` ve `15.00` uzantı sanılmaz.
fn strip_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext))
            if (1..=5).contains(&ext.chars().count())
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic()) =>
        {
            stem
        }
        _ => name,
    }
}

/// Büyük harfe çevrilmiş karakteri ASCII'ye katlar; kesme işaretleri ve
/// birleşen işaretler silinir (`None`).
fn fold_char(c: char) -> Option<char> {
    match c {
        '\'' | '\u{2019}' | '\u{2018}' | '\u{00B4}' | '`' => None,
        '\u{0300}'..='\u{036F}' => None,
        'İ' | 'Î' | 'Ì' | 'Í' | 'Ï' => Some('I'),
        'Ş' => Some('S'),
        'Ğ' => Some('G'),
        'Ü' | 'Û' | 'Ù' | 'Ú' => Some('U'),
        'Ö' | 'Ô' | 'Ò' | 'Ó' => Some('O'),
        'Ç' => Some('C'),
        'Â' | 'À' | 'Á' | 'Ä' => Some('A'),
        'Ê' | 'È' | 'É' | 'Ë' => Some('E'),
        other => Some(other),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Lex {
    Letters(String),
    Digits(String),
    /// Tek başına duran `.`, `-` veya `:`; tarih/saat kalıbı için saklanır.
    Sep(char),
    Space,
}

/// Harf/rakam dizilerine böler; harf→rakam geçişi de sınırdır (`15SIRALAMA`).
fn lex(s: &str) -> Vec<Lex> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut run = String::from(c);
            while let Some(&n) = chars.peek().filter(|n| n.is_ascii_digit()) {
                run.push(n);
                chars.next();
            }
            out.push(Lex::Digits(run));
        } else if c.is_alphabetic() {
            let mut run = String::from(c);
            while let Some(&n) = chars.peek().filter(|n| n.is_alphabetic()) {
                run.push(n);
                chars.next();
            }
            out.push(Lex::Letters(run));
        } else {
            let mut run_len = 1;
            while chars
                .peek()
                .is_some_and(|n| !n.is_ascii_digit() && !n.is_alphabetic())
            {
                run_len += 1;
                chars.next();
            }
            if run_len == 1 && matches!(c, '.' | '-' | ':') {
                out.push(Lex::Sep(c));
            } else {
                out.push(Lex::Space);
            }
        }
    }
    out
}

fn digits_at(lex: &[Lex], i: usize) -> Option<&str> {
    match lex.get(i) {
        Some(Lex::Digits(d)) => Some(d.as_str()),
        _ => None,
    }
}

fn sep_at(lex: &[Lex], i: usize) -> Option<char> {
    match lex.get(i) {
        Some(Lex::Sep(c)) => Some(*c),
        _ => None,
    }
}

fn small(d: &str, max_len: usize) -> Option<u32> {
    if (1..=max_len).contains(&d.len()) {
        d.parse().ok()
    } else {
        None
    }
}

/// `dd.mm.yyyy` / `dd-mm-yyyy` (aynı ayraç) → 5 lex tüketir.
fn full_date(lex: &[Lex], i: usize) -> Option<Token> {
    let sep = sep_at(lex, i + 1).filter(|c| matches!(c, '.' | '-'))?;
    if sep_at(lex, i + 3) != Some(sep) {
        return None;
    }
    let day = small(digits_at(lex, i)?, 2)?;
    let month = small(digits_at(lex, i + 2)?, 2)?;
    let year_str = digits_at(lex, i + 4).filter(|y| y.len() == 4)?;
    let year = year_str.parse().ok()?;
    ((1..=31).contains(&day) && (1..=12).contains(&month)).then_some(Token::Date {
        day,
        month,
        year: Some(year),
    })
}

/// `HH:MM`, `HH.MM` (saat) veya `dd.mm` (yılsız tarih) → 3 lex tüketir.
/// `.` ile yazılmışta geçerli gün.ay önce gelir; `15.00` ayı 0 olduğu için saattir.
fn short_pair(lex: &[Lex], i: usize) -> Option<Token> {
    let sep = sep_at(lex, i + 1).filter(|c| matches!(c, '.' | ':'))?;
    let a_str = digits_at(lex, i)?;
    let b_str = digits_at(lex, i + 2).filter(|b| b.len() == 2)?;
    let a = small(a_str, 2)?;
    let b = small(b_str, 2)?;
    if sep == '.' && (1..=31).contains(&a) && (1..=12).contains(&b) {
        return Some(Token::Date {
            day: a,
            month: b,
            year: None,
        });
    }
    (a < 24 && b < 60).then(|| Token::Number(format!("{a_str}{b_str}")))
}

fn tokenize(lex: &[Lex]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lex.len() {
        // Kalıbın önü ve arkası rakama yapışık olmamalı (`1.2.3.2026` tarih değil).
        let after_ok =
            |end: usize| !(sep_at(lex, end).is_some() && digits_at(lex, end + 1).is_some());
        let before_ok = i < 2 || !(sep_at(lex, i - 1).is_some() && digits_at(lex, i - 2).is_some());
        if before_ok {
            if let Some(t) = full_date(lex, i).filter(|_| after_ok(i + 5)) {
                out.push(t);
                i += 5;
                continue;
            }
            if let Some(t) = short_pair(lex, i).filter(|_| after_ok(i + 3)) {
                out.push(t);
                i += 3;
                continue;
            }
        }
        match &lex[i] {
            Lex::Letters(w) => out.push(Token::Word(w.clone())),
            Lex::Digits(d) => out.push(Token::Number(d.clone())),
            Lex::Sep(_) | Lex::Space => {}
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folded(name: &str) -> String {
        normalize_filename(name).folded
    }

    #[test]
    fn uzanti_ve_turkce_katlama() {
        assert_eq!(folded("HAYIRLI SABAHLAR.docx"), "HAYIRLI SABAHLAR");
        assert_eq!(folded("ANA HABER'E DOĞRU"), "ANA HABERE DOGRU");
        assert_eq!(folded("günün içinden.pdf"), "GUNUN ICINDEN");
        assert_eq!(folded("öğle ARASI Çay Şı"), "OGLE ARASI CAY SI");
    }

    #[test]
    fn nfd_girdi_nfc_gibi() {
        assert_eq!(folded("04 S\u{0327}UBAT 2026.docx"), "04 SUBAT 2026");
        assert_eq!(folded("04 u\u{0302}UBAT 2026.docx"), "04 UUBAT 2026");
        assert_eq!(folded("I\u{0307}C\u{0327}"), "IC");
    }

    #[test]
    fn ayraclar_tek_bosluk() {
        assert_eq!(folded("15_SIRALAMA"), "15 SIRALAMA");
        assert_eq!(folded("04-SUBAT-SIRALAMA"), "04 SUBAT SIRALAMA");
        assert_eq!(folded("  a , b -- c  "), "A B C");
        assert_eq!(folded("15SIRALAMA"), "15 SIRALAMA");
    }

    #[test]
    fn saat_tek_token() {
        assert_eq!(folded("15.00 sıralama"), "1500 SIRALAMA");
        assert_eq!(folded("15:00 SIRALAMA"), "1500 SIRALAMA");
    }

    #[test]
    fn ranking_name_requires_siralama_word() {
        assert!(is_ranking_name("SABAH SIRALAMA.docx"));
        assert!(is_ranking_name("13.00 sıralama.docx"));
        assert!(is_ranking_name("04-SUBAT-SIRALAMA.docx"));
        assert!(is_ranking_name("15SIRALAMA.docx"));
        assert!(!is_ranking_name("SABAH.docx"));
        assert!(!is_ranking_name("ANA HABER HABERLERİ.docx"));
        assert!(!is_ranking_name("DSF SIRALAMA.docx"));
        assert!(!is_ranking_name("04 ŞUBAT 2026.docx"));
        assert_eq!(
            normalize_filename("15.00").tokens,
            vec![Token::Number("1500".into())]
        );
    }

    #[test]
    fn tarih_tek_token() {
        assert_eq!(
            normalize_filename("13.07.2026").tokens,
            vec![Token::Date {
                day: 13,
                month: 7,
                year: Some(2026)
            }]
        );
        assert_eq!(folded("04-02-2026.docx"), "04.02.2026");
        assert_eq!(
            folded("HAFTA BAŞI 13.07.2026.docx"),
            "HAFTA BASI 13.07.2026"
        );
        assert_eq!(folded("13.07 X"), "13.07 X");
        assert_eq!(folded("1.2.3.2026"), "1 2 3 2026");
    }

    #[test]
    fn bos_ve_noktalama_panik_yok() {
        assert_eq!(normalize_filename("").tokens, vec![]);
        assert_eq!(normalize_filename(".docx").tokens, vec![]);
        assert_eq!(normalize_filename("!!!...---").tokens, vec![]);
        assert_eq!(folded("📰 15 🎉"), "15");
        let long = "Ş".repeat(100_000);
        assert_eq!(folded(&long).chars().count(), MAX_NAME_CHARS);
    }
}
