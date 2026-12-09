//! Türkçe metin normalleştirme ve karşılaştırma yardımcıları.
//!
//! `legacy/web/assets/kaje.js` metin fonksiyonlarının birebir taşımasıdır
//! (bkz. `memory-bank/port-notes.md` §2). Tek bilinçli ek: [`tr_upper`].

use std::borrow::Cow;
use std::collections::BTreeSet;

use unicode_normalization::{UnicodeNormalization, is_nfc};

/// JS `\s` / `String.prototype.trim` boşluk kümesi.
///
/// Unicode `White_Space`'ten farkı: U+FEFF (BOM) dahil, U+0085 (NEL) hariç.
pub fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | ' '
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// JS `trim()` eşdeğeri (U+FEFF dahil).
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// JS `replace(/\s+/g, ' ').trim()` eşdeğeri.
fn collapse_js_whitespace(s: &str) -> String {
    collapse_runs(s, is_js_whitespace)
}

/// `is_sep` karakterlerinden oluşan her diziyi tek boşluğa indirir ve kenarları kırpar.
fn collapse_runs(s: &str, is_sep: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending_space = false;
    for c in s.chars() {
        if is_sep(c) {
            pending_space = true;
        } else {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
        }
    }
    out
}

fn to_nfc(s: &str) -> Cow<'_, str> {
    if is_nfc(s) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.nfc().collect())
    }
}

/// `toLocaleLowerCase('tr-TR')` eşdeğeri: `I→ı`, `İ→i`, diğerleri Unicode küçük harf.
///
/// Girdi önce NFC'ye çevrilir; böylece NFD `I + U+0307` de `i` olur.
pub fn tr_lower(s: &str) -> String {
    let nfc = to_nfc(s);
    let mapped: String = nfc
        .chars()
        .map(|c| match c {
            'I' => 'ı',
            'İ' => 'i',
            other => other,
        })
        .collect();
    mapped.to_lowercase()
}

/// Türkçe kurallı büyük harf: `i→İ`, `ı→I`, diğerleri Unicode büyük harf.
///
/// Legacy'de yoktur; KJ'ler XML'e her zaman bununla yazılır (AGENTS.md kural 6).
pub fn tr_upper(s: &str) -> String {
    let nfc = to_nfc(s);
    let mut out = String::with_capacity(nfc.len());
    for c in nfc.chars() {
        match c {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            other => out.extend(other.to_uppercase()),
        }
    }
    out
}

fn is_normalize_allowed(c: char) -> bool {
    matches!(
        c,
        'a'..='z'
            | '0'..='9'
            | 'ç'
            | 'ğ'
            | 'ı'
            | 'ö'
            | 'ş'
            | 'ü'
            | 'İ'
            | 'â'
            | 'ê'
            | 'î'
            | 'ô'
            | 'û'
            | '-'
    ) || is_js_whitespace(c)
}

/// Eşleştirme için küçük harfli, noktalamasız metin (`normalizeText`, port-notes §2.1).
pub fn normalize_text(s: &str) -> String {
    let punct: String = s
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{00B4}' => '\'',
            '\u{201C}' | '\u{201D}' | '\u{201E}' => '"',
            '\u{2013}' | '\u{2014}' | '\u{2212}' => '-',
            other => other,
        })
        .collect();
    let filtered: String = tr_lower(&punct)
        .chars()
        .map(|c| if is_normalize_allowed(c) { c } else { ' ' })
        .collect();
    collapse_runs(&filtered, |c| c == '_' || c == '-' || is_js_whitespace(c))
}

/// Başlık tam eşleşme anahtarı (`normalizeHeadlineKey`, §2.2).
pub fn normalize_headline_key(s: &str) -> String {
    collapse_js_whitespace(&normalize_text(s))
}

/// Eşleştirmede yok sayılan sözcükler (§2.3, birebir).
pub const MATCH_STOPWORDS: &[&str] = &[
    "ve", "ile", "da", "de", "ya", "veya", "ama", "fakat", "ancak", "bir", "bu", "şu", "o",
    "olarak", "için", "gibi", "mi", "mı", "mu", "mü", "çok", "az", "daha", "en", "ise", "ki",
    "haber", "tur", "turu",
];

/// Sıra önemlidir: ilk uyan ek kesilir (§2.4).
const TURKISH_MATCH_SUFFIXES: &[&str] = &[
    "larındaki",
    "lerindeki",
    "larından",
    "lerinden",
    "larında",
    "lerinde",
    "larının",
    "lerinin",
    "ların",
    "lerin",
    "ları",
    "leri",
    "lar",
    "ler",
    "ından",
    "inden",
    "undan",
    "ünden",
];

fn is_stopword(token: &str) -> bool {
    MATCH_STOPWORDS.contains(&token)
}

/// Listede ilk uyan eki, kalan gövde en az 3 karakterse keser (`stemTurkishMatchToken`).
pub fn stem_turkish_match_token(token: &str) -> &str {
    let token_len = token.chars().count();
    for suffix in TURKISH_MATCH_SUFFIXES {
        if let Some(stem) = token.strip_suffix(suffix)
            && token_len - suffix.chars().count() >= 3
        {
            return stem;
        }
    }
    token
}

/// Eşleştirme token'ları (`tokenizeForMatch`, §2.5); sıra ve tekrarlar korunur.
pub fn tokenize_for_match(s: &str) -> Vec<String> {
    let keep = |t: &str| t.chars().count() > 1 && !is_stopword(t);
    normalize_text(s)
        .split(' ')
        .map(js_trim)
        .filter(|t| keep(t))
        .map(stem_turkish_match_token)
        .filter(|t| keep(t))
        .map(str::to_owned)
        .collect()
}

/// Token kümeleri üzerinde Jaccard benzerliği (`jaccardSimilarity`, §2.6).
pub fn jaccard_similarity(a: &str, b: &str) -> f64 {
    let a_set: BTreeSet<String> = tokenize_for_match(a).into_iter().collect();
    let b_set: BTreeSet<String> = tokenize_for_match(b).into_iter().collect();
    if a_set.is_empty() || b_set.is_empty() {
        return 0.0;
    }
    let inter = a_set.intersection(&b_set).count();
    let union = a_set.len() + b_set.len() - inter;
    inter as f64 / union as f64
}

/// KJ satırını `(üst, alt)` olarak böler (`splitKJ`, §2.7).
///
/// Ayraçlar öncelik sırasıyla denenir; metinde ilk bulunan ayraç türü kazanır.
pub fn split_kj(text: &str) -> (String, String) {
    const DASH_SEPARATORS: [&str; 6] = [" — ", " – ", " - ", "—", "–", "-"];
    let s = collapse_js_whitespace(text);
    for sep in DASH_SEPARATORS {
        if let Some(idx) = s.find(sep)
            && idx > 0
        {
            let upper = js_trim(&s[..idx]).to_owned();
            let lower = js_trim(&s[idx + sep.len()..]).to_owned();
            return (upper, lower);
        }
    }
    (s, String::new())
}

/// `|` ile ayrılmış KJ satırı: yalnız ilk iki parça alınır, gerisi atılır (§2.8).
///
/// Legacy yalnız satırda `|` varsa bunu, yoksa [`split_kj`]'yi çağırır; seçim çağırana aittir.
pub fn split_pipe(line: &str) -> (String, String) {
    let mut parts = line.split('|');
    let upper = parts.next().map(js_trim).unwrap_or_default().to_owned();
    let lower = parts.next().map(js_trim).unwrap_or_default().to_owned();
    (upper, lower)
}

/// XML metin düğümü kaçışı: yalnız `&`, `<`, `>` (`escapeXmlText`, §2.9).
pub fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// `"BAŞLIK - "` / `"BAŞLIK | "` biçiminde boş alt KJ var mı (`hasEmptyAltKaje`, §2.10).
///
/// Yalnız ASCII tire ve `|` sayılır.
pub fn has_empty_alt_kaje(kj_line: &str) -> bool {
    js_trim(kj_line).ends_with(['-', '|'])
}

/// Global panel araması için metin (`normalizeSearchText`, §2.11).
pub fn normalize_search_text(s: &str) -> String {
    collapse_js_whitespace(&tr_lower(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kj(upper: &str, lower: &str) -> (String, String) {
        (upper.to_owned(), lower.to_owned())
    }

    // --- js_trim / is_js_whitespace ---

    #[test]
    fn js_trim_bom_kirpar() {
        assert_eq!(js_trim("\u{FEFF}  ABC \u{FEFF}"), "ABC");
    }

    #[test]
    fn js_trim_nel_kirpmaz() {
        assert_eq!(js_trim("\u{0085}A\u{0085}"), "\u{0085}A\u{0085}");
    }

    #[test]
    fn js_trim_bos_ve_nbsp() {
        assert_eq!(js_trim(""), "");
        assert_eq!(js_trim("\u{00A0}\u{3000}\t\n"), "");
        assert_eq!(js_trim(" a b "), "a b");
    }

    // --- tr_lower ---

    #[test]
    fn tr_lower_noktasiz_ve_noktali_i() {
        assert_eq!(tr_lower("UNICEF"), "unıcef");
        assert_eq!(tr_lower("UNİCEF"), "unicef");
    }

    #[test]
    fn tr_lower_turkce_harfler() {
        assert_eq!(tr_lower("İıIiŞĞÜÖÇ"), "iııişğüöç");
    }

    #[test]
    fn tr_lower_nfd_girdi() {
        // I + U+0307 (NFD İ) ve S + U+0327 (NFD Ş)
        assert_eq!(tr_lower("I\u{0307}S\u{0327}"), "iş");
    }

    #[test]
    fn tr_lower_bos() {
        assert_eq!(tr_lower(""), "");
    }

    // --- tr_upper (bilinçli değişiklik) ---

    #[test]
    fn degisiklik_kj_buyuk_harf_i_ve_noktasiz_i() {
        assert_eq!(tr_upper("istanbul ılık"), "İSTANBUL ILIK");
    }

    #[test]
    fn degisiklik_kj_buyuk_harf_turkce_harfler() {
        assert_eq!(tr_upper("şğüöç iı"), "ŞĞÜÖÇ İI");
        assert_eq!(tr_upper("ŞĞÜÖÇİI"), "ŞĞÜÖÇİI");
    }

    #[test]
    fn degisiklik_kj_buyuk_harf_nfd_ve_diger() {
        assert_eq!(tr_upper("s\u{0327}u"), "ŞU");
        assert_eq!(tr_upper("straße"), "STRASSE");
        assert_eq!(tr_upper(""), "");
    }

    #[test]
    fn degisiklik_kj_buyuk_harf_tr_lower_ile_gidis_donus() {
        let s = "Kırıkkale'de İzmir ışığı";
        assert_eq!(tr_lower(&tr_upper(s)), tr_lower(s));
    }

    // --- normalize_text ---

    #[test]
    fn normalize_text_kesme_isareti_ayri_token() {
        assert_eq!(normalize_text("EGE'DE"), "ege de");
        assert_eq!(normalize_text("EGE\u{2019}DE"), "ege de");
    }

    #[test]
    fn normalize_text_bom_ve_bosluk() {
        assert_eq!(normalize_text("\u{FEFF}  A  B\u{FEFF}"), "a b");
        assert_eq!(normalize_text(""), "");
        assert_eq!(normalize_text("***"), "");
    }

    #[test]
    fn normalize_text_tire_alt_cizgi_ve_yabanci() {
        assert_eq!(normalize_text("F-15 a_b – c"), "f 15 a b c");
        assert_eq!(normalize_text("Café Straße"), "caf stra e");
        assert_eq!(normalize_text("ÂŞIK 2026"), "âşık 2026");
    }

    #[test]
    fn normalize_text_nfd_girdi() {
        assert_eq!(normalize_text("I\u{0307}S\u{0327}"), "iş");
    }

    #[test]
    fn normalize_text_cok_uzun_metin() {
        let long = "İSTANBUL'DA ".repeat(10_000);
        let out = normalize_text(&long);
        assert!(out.starts_with("istanbul da istanbul"));
        assert_eq!(out.split(' ').count(), 20_000);
    }

    // --- normalize_headline_key ---

    #[test]
    fn normalize_headline_key_ornekler() {
        assert_eq!(normalize_headline_key("  EGE'DE  GÖÇ "), "ege de göç");
        assert_eq!(normalize_headline_key(""), "");
        let once = normalize_headline_key("A – B");
        assert_eq!(normalize_headline_key(&once), once);
    }

    // --- MATCH_STOPWORDS ---

    #[test]
    fn stopwords_birebir() {
        assert_eq!(MATCH_STOPWORDS.len(), 29);
        assert!(MATCH_STOPWORDS.contains(&"haber"));
        assert!(MATCH_STOPWORDS.contains(&"şu"));
        assert!(!MATCH_STOPWORDS.contains(&"dan"));
    }

    // --- stem_turkish_match_token ---

    #[test]
    fn stem_ilk_uyan_ek() {
        assert_eq!(stem_turkish_match_token("kayıtlarında"), "kayıt");
        assert_eq!(stem_turkish_match_token("kayıtları"), "kayıt");
    }

    #[test]
    fn stem_govde_en_az_uc_karakter() {
        assert_eq!(stem_turkish_match_token("onlar"), "onlar");
        assert_eq!(stem_turkish_match_token("şular"), "şular");
        assert_eq!(stem_turkish_match_token("üçler"), "üçler");
    }

    #[test]
    fn stem_tek_ek_ve_bos() {
        // "lerinden" gövdeyi 2 karaktere indirir; sıradaki "inden" kesilir.
        assert_eq!(stem_turkish_match_token("evlerinden"), "evler");
        assert_eq!(stem_turkish_match_token("işgalcilerden"), "işgalcilerden");
        assert_eq!(stem_turkish_match_token(""), "");
    }

    // --- tokenize_for_match ---

    #[test]
    fn tokenize_stopword_ve_kisa_token() {
        assert_eq!(tokenize_for_match("EGE'DE BİR GÖÇMEN"), ["ege", "göçmen"]);
    }

    #[test]
    fn tokenize_stem_sonrasi_tekrar_filtre() {
        assert_eq!(
            tokenize_for_match("HAC KESİN KAYITLARINDA"),
            ["hac", "kesin", "kayıt"]
        );
        assert_eq!(tokenize_for_match("HABER TURU"), Vec::<String>::new());
    }

    #[test]
    fn tokenize_bos_ve_tekrar() {
        assert!(tokenize_for_match("").is_empty());
        assert_eq!(tokenize_for_match("ANKARA ANKARA"), ["ankara", "ankara"]);
    }

    // --- jaccard_similarity ---

    #[test]
    fn jaccard_bos_sifir() {
        assert_eq!(jaccard_similarity("", "ANKARA"), 0.0);
        assert_eq!(jaccard_similarity("VE", "VE"), 0.0);
    }

    #[test]
    fn jaccard_ayni_ve_kume() {
        assert_eq!(jaccard_similarity("ANKARA ANKARA", "ankara"), 1.0);
    }

    #[test]
    fn jaccard_kismi() {
        assert_eq!(
            jaccard_similarity("HAC KESİN KAYITLARINDA", "HAC KESİN KAYITLARI"),
            1.0
        );
        assert_eq!(jaccard_similarity("A1 B1 C1", "A1 D1"), 1.0 / 4.0);
        assert_eq!(
            jaccard_similarity("İŞGALCİLERDEN KURTULDU", "İŞGALCİDEN KURTULDU"),
            1.0 / 3.0
        );
    }

    // --- split_kj ---

    #[test]
    fn split_kj_ayrac_onceligi() {
        assert_eq!(
            split_kj("KASR EL-KEBİR – SALDIRIDA 3 ÖLÜ"),
            kj("KASR EL-KEBİR", "SALDIRIDA 3 ÖLÜ")
        );
    }

    #[test]
    fn split_kj_bosluksuz_tire() {
        assert_eq!(
            split_kj("ATIF HOCA KABRİ BAŞINDA ANILDI- İSKİLİPLİ"),
            kj("ATIF HOCA KABRİ BAŞINDA ANILDI", "İSKİLİPLİ")
        );
        assert_eq!(split_kj("F-15 ANLAŞMASI-X"), kj("F", "15 ANLAŞMASI-X"));
    }

    #[test]
    fn split_kj_bastaki_tire_ve_ayracsiz() {
        assert_eq!(split_kj("-ABC"), kj("-ABC", ""));
        assert_eq!(split_kj("  A \u{FEFF} B  "), kj("A B", ""));
        assert_eq!(split_kj(""), kj("", ""));
    }

    #[test]
    fn split_kj_bos_alt() {
        assert_eq!(split_kj("BAŞLIK - "), kj("BAŞLIK", ""));
    }

    // --- split_pipe ---

    #[test]
    fn split_pipe_ilk_iki_parca() {
        assert_eq!(split_pipe("a|b|c"), kj("a", "b"));
    }

    #[test]
    fn split_pipe_trim_ve_bos() {
        assert_eq!(split_pipe(" ÜST | ALT "), kj("ÜST", "ALT"));
        assert_eq!(split_pipe("ÜST|"), kj("ÜST", ""));
        assert_eq!(split_pipe("|"), kj("", ""));
    }

    #[test]
    fn split_pipe_ayracsiz() {
        assert_eq!(split_pipe(" ÜST "), kj("ÜST", ""));
    }

    // --- escape_xml_text ---

    #[test]
    fn escape_xml_temel() {
        assert_eq!(escape_xml_text("a & b < c > d"), "a &amp; b &lt; c &gt; d");
    }

    #[test]
    fn escape_xml_tirnak_kacmaz_ve_cift_kacis() {
        assert_eq!(escape_xml_text("\"'"), "\"'");
        assert_eq!(escape_xml_text("&amp;"), "&amp;amp;");
    }

    #[test]
    fn escape_xml_bos_ve_turkce() {
        assert_eq!(escape_xml_text(""), "");
        assert_eq!(escape_xml_text("ŞİĞ"), "ŞİĞ");
    }

    // --- has_empty_alt_kaje ---

    #[test]
    fn bos_alt_kaje_tire_ve_pipe() {
        assert!(has_empty_alt_kaje("BAŞLIK - "));
        assert!(has_empty_alt_kaje("BAŞLIK |\u{FEFF}"));
    }

    #[test]
    fn bos_alt_kaje_yalniz_ascii_tire() {
        assert!(!has_empty_alt_kaje("BAŞLIK – "));
        assert!(!has_empty_alt_kaje("BAŞLIK — "));
    }

    #[test]
    fn bos_alt_kaje_dolu_ve_bos() {
        assert!(!has_empty_alt_kaje("BAŞLIK - ALT"));
        assert!(!has_empty_alt_kaje(""));
        assert!(!has_empty_alt_kaje("   "));
    }

    // --- normalize_search_text ---

    #[test]
    fn search_text_kucuk_harf_ve_bosluk() {
        assert_eq!(
            normalize_search_text("  UNICEF   İzmir\u{FEFF}"),
            "unıcef izmir"
        );
    }

    #[test]
    fn search_text_noktalama_korunur() {
        assert_eq!(normalize_search_text("EGE'DE – X"), "ege'de – x");
    }

    #[test]
    fn search_text_bos_ve_nfd() {
        assert_eq!(normalize_search_text(""), "");
        assert_eq!(normalize_search_text("I\u{0307}"), "i");
    }
}
