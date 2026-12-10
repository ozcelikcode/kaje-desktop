//! Sıralama dosyasını okur ve başlıkları haber bloklarıyla eşleştirir.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, BinaryHeap, btree_map::Entry},
};

use crate::{
    docx::Document,
    text::{is_js_whitespace, jaccard_similarity, js_trim, normalize_headline_key},
};

const MIN_HEADLINE_MATCH_SCORE: f64 = 0.28;

#[derive(Debug, PartialEq, Eq)]
pub struct DisplayRow {
    pub order: String,
    pub text: Option<String>,
    /// Geçişler hariç, sıfır tabanlı haber satırı indeksi.
    pub news_index: Option<usize>,
}

impl DisplayRow {
    pub fn is_transition(&self) -> bool {
        self.text.is_none()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct MatchCandidate {
    pub headline: String,
    pub match_headline: String,
    /// D23: bloğun bütün ÜST KJ'leri (`split_kj` üst kısmı, boşlar hariç). Yalnız tam
    /// eşleşmede, başlık adaylarından sonra denenir; bulanık skoru etkilemez.
    pub kj_uppers: Vec<String>,
}

impl MatchCandidate {
    fn titles(&self) -> [&str; 2] {
        [js_trim(&self.headline), js_trim(&self.match_headline)]
    }

    fn upper_keys(&self) -> impl Iterator<Item = String> + '_ {
        self.kj_uppers
            .iter()
            .map(|upper| normalize_headline_key(upper))
            .filter(|key| !key.is_empty())
    }

    /// Sıralama satırı bu bloğun başlığıyla, eşleştirme başlığıyla ya da ÜST KJ'lerinden
    /// biriyle normalize edilmiş haliyle aynı mı (DSF/VTR işaretleri yok sayılır).
    pub fn is_exact(&self, header: &str) -> bool {
        let key = normalize_headline_key(match_text(header));
        !key.is_empty()
            && (self
                .titles()
                .into_iter()
                .any(|title| normalize_headline_key(title) == key)
                || self.upper_keys().any(|upper| upper == key))
    }

    fn fuzzy_score(&self, header: &str) -> f64 {
        self.titles()
            .into_iter()
            .filter(|title| !title.is_empty())
            .map(|title| jaccard_similarity(header, title))
            .fold(-1.0, f64::max)
    }
}

#[derive(Debug, PartialEq)]
pub struct Match {
    pub item_index: usize,
    pub score: f64,
    pub exact_match: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct RowMatch {
    pub matched: Option<Match>,
    /// Tekrar edilen başlığın ilk haber satırının sıfır tabanlı indeksi.
    pub duplicate_of: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchQuality {
    Exact,
    Review,
    Low,
    Missing,
    Manual,
    Duplicate,
}

impl RowMatch {
    /// KJ bloğunda dolu bir satır olup olmadığı ve manuel KJ bilgisiyle doğrular.
    pub fn quality(&self, has_nonempty_kj: bool, has_manual_kj: bool) -> MatchQuality {
        if self.duplicate_of.is_some() {
            return MatchQuality::Duplicate;
        }
        match &self.matched {
            Some(matched) if has_nonempty_kj => match matched.score {
                score if score >= 0.95 => MatchQuality::Exact,
                score if score >= 0.3 => MatchQuality::Review,
                _ => MatchQuality::Low,
            },
            None if has_manual_kj => MatchQuality::Manual,
            _ => MatchQuality::Missing,
        }
    }
}

/// Belge sırasıyla boş olmayan, boşlukları sadeleştirilmiş paragraf metinlerini alır.
pub fn extract_lines(doc: &Document) -> Vec<String> {
    doc.paragraphs
        .iter()
        .filter_map(|paragraph| {
            let mut parts = paragraph
                .text
                .split(is_js_whitespace)
                .filter(|part| !part.is_empty());
            let mut text = parts.next()?.to_owned();
            for part in parts {
                text.push(' ');
                text.push_str(part);
            }
            Some(text)
        })
        .collect()
}

/// Açık sıra numaralarını korur ve geçişleri görüntü sırasına dahil eder.
pub fn build_display_rows(raw: &[String]) -> Vec<DisplayRow> {
    let mut next_news_index = 0;
    raw.iter()
        .enumerate()
        .map(|(index, line)| {
            let first_non_digit = line
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(line.len());
            let (digits, tail) = line.split_at(first_non_digit);
            let numbered_text = tail
                .strip_prefix(['.', '-'])
                .map(|text| text.trim_start_matches(is_js_whitespace))
                .filter(|text| {
                    !digits.is_empty() && !text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
                });
            let (order, remainder) = match numbered_text {
                Some(text) => (digits.to_owned(), text),
                None => ((index + 1).to_string(), line.as_str()),
            };
            let text = js_trim(remainder);
            let news_index = (!text.is_empty()).then(|| {
                let index = next_news_index;
                next_news_index += 1;
                index
            });
            DisplayRow {
                order,
                text: news_index.map(|_| text.to_owned()),
                news_index,
            }
        })
        .collect()
}

/// Tam eşleşmede 1, diğer adaylarda en yüksek Jaccard skorunu döndürür.
/// Adayın iki başlığı da boşsa skor -1'dir.
pub fn score_headline_item(header: &str, cand: &MatchCandidate) -> f64 {
    if cand.is_exact(header) {
        1.0
    } else {
        cand.fuzzy_score(match_text(header))
    }
}

/// Sıralamada haberin türünü gösteren işaret sözcükleri (D23).
const MARKERS: [&str; 2] = ["DSF", "VTR"];
const MARKER_SEPARATORS: [char; 8] = [':', '-', '–', '—', '/', '|', ',', '.'];

fn is_marker_gap(c: char) -> bool {
    is_js_whitespace(c) || MARKER_SEPARATORS.contains(&c)
}

fn is_marker(word: &str) -> bool {
    MARKERS
        .iter()
        .any(|marker| word.eq_ignore_ascii_case(marker))
}

/// Eşleştirmede kullanılan satır metni (D23): baştaki ya da sondaki `DSF`/`VTR` işareti
/// (`(DSF)`, `[VTR]`, `DSF:`, `- dsf` gibi) atılır. İşaret satırın tamamıysa ya da bir
/// sözcüğün parçasıysa (`DSFX`) metin değişmez. Görüntülenen satır ve XML değişmez.
pub fn match_text(header: &str) -> &str {
    let mut text = js_trim(header);
    while let Some(rest) = strip_leading_marker(text).or_else(|| strip_trailing_marker(text)) {
        if rest.is_empty() {
            break;
        }
        text = rest;
    }
    text
}

fn strip_leading_marker(text: &str) -> Option<&str> {
    let core = text.trim_start_matches(is_marker_gap);
    let rest = if let Some(inner) = core.strip_prefix('(').or_else(|| core.strip_prefix('[')) {
        let close = inner.find([')', ']'])?;
        is_marker(inner[..close].trim_matches(is_js_whitespace)).then(|| &inner[close + 1..])?
    } else {
        let word = core
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(core.len());
        let rest = &core[word..];
        (is_marker(&core[..word]) && (rest.is_empty() || rest.starts_with(is_marker_gap)))
            .then_some(rest)?
    };
    Some(rest.trim_start_matches(is_marker_gap))
}

fn strip_trailing_marker(text: &str) -> Option<&str> {
    let core = text.trim_end_matches(is_marker_gap);
    let rest = if let Some(inner) = core.strip_suffix(')').or_else(|| core.strip_suffix(']')) {
        let open = inner.rfind(['(', '['])?;
        is_marker(inner[open + 1..].trim_matches(is_js_whitespace)).then(|| &inner[..open])?
    } else {
        let word = core
            .rfind(|c: char| !c.is_ascii_alphabetic())
            .map_or(0, |index| {
                index + core[index..].chars().next().map_or(1, char::len_utf8)
            });
        let rest = &core[..word];
        (is_marker(&core[word..]) && (rest.is_empty() || rest.ends_with(is_marker_gap)))
            .then_some(rest)?
    };
    Some(rest.trim_end_matches(is_marker_gap))
}

/// Her haber satırı için en fazla bir blok döndürür.
pub fn resolve_matches(headers: &[String], cands: &[MatchCandidate]) -> Vec<Option<Match>> {
    resolve_matches_with_duplicates(headers, cands)
        .into_iter()
        .map(|row| row.matched)
        .collect()
}

/// Eşleşmelerle birlikte D16 tekrarlarının ilk satır indeksini döndürür.
pub fn resolve_matches_with_duplicates(
    headers: &[String],
    cands: &[MatchCandidate],
) -> Vec<RowMatch> {
    let mut rows: Vec<_> = headers.iter().map(|_| RowMatch::default()).collect();
    let mut available: BTreeSet<_> = (0..cands.len()).collect();
    let mut first_rows = BTreeMap::new();
    let candidate_keys: Vec<_> = cands
        .iter()
        .map(|candidate| candidate.titles().map(normalize_headline_key))
        .collect();
    let headers: Vec<&str> = headers.iter().map(|header| match_text(header)).collect();
    let mut row_keys: Vec<Option<String>> = vec![None; headers.len()];

    // Tam eşleşmeler, bulanık eşleşme için hiçbir blok ayrılmadan önce çözülür.
    for (row_index, header) in headers.iter().enumerate() {
        let key = normalize_headline_key(header);
        if key.is_empty() {
            continue;
        }
        let first_key = match first_rows.entry(key) {
            Entry::Occupied(entry) => {
                rows[row_index].duplicate_of = Some(*entry.get());
                continue;
            }
            Entry::Vacant(entry) => entry.insert_entry(row_index),
        };
        if let Some(item_index) = available
            .iter()
            .copied()
            .find(|&item_index| candidate_keys[item_index].contains(first_key.key()))
        {
            available.remove(&item_index);
            rows[row_index].matched = Some(Match {
                item_index,
                score: 1.0,
                exact_match: true,
            });
        } else {
            row_keys[row_index] = Some(first_key.key().clone());
        }
    }

    let best_for_row = |row_index: usize, available: &BTreeSet<usize>| {
        available
            .iter()
            .filter_map(|&item_index| {
                let score = cands[item_index].fuzzy_score(headers[row_index]);
                (score >= MIN_HEADLINE_MATCH_SCORE).then_some(FuzzyMatch {
                    row_index,
                    item_index,
                    score,
                })
            })
            .max()
    };

    // Her satırın en iyi adayını saklamak tüm çiftleri saklamakla aynı sırayı
    // verir. Blok başka satıra atanmışsa o satırın sıradaki adayı hesaplanır.
    let mut fuzzy_matches: BinaryHeap<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.matched.is_none() && row.duplicate_of.is_none())
        .filter_map(|(row_index, _)| best_for_row(row_index, &available))
        .collect();
    while let Some(FuzzyMatch {
        row_index,
        item_index,
        score,
    }) = fuzzy_matches.pop()
    {
        if available.remove(&item_index) {
            rows[row_index].matched = Some(Match {
                item_index,
                score,
                exact_match: false,
            });
        } else if let Some(next) = best_for_row(row_index, &available) {
            fuzzy_matches.push(next);
        }
    }
    // D23: legacy tam ve bulanık eşleşmeden sonra ÜST KJ'ler denenir; legacy atamalarından
    // hiçbiri başka bloğa geçmez. Bulanık eşleşen satırın başlığı bloğun bir ÜST KJ'siyse
    // eşleşme tam sayılır; bloksuz satır boşta kalan bir bloğun ÜST KJ'siyle tam eşleşebilir
    // (ör. kısa başlıklı DSF haberinde başlık bulunamaz, ilk KJ alıntıdır).
    for (row_index, key) in row_keys.iter().enumerate() {
        let Some(key) = key else { continue };
        if let Some(matched) = &mut rows[row_index].matched {
            if cands[matched.item_index]
                .upper_keys()
                .any(|upper| &upper == key)
            {
                matched.score = 1.0;
                matched.exact_match = true;
            }
            continue;
        }
        if let Some(item_index) = available
            .iter()
            .copied()
            .find(|&item_index| cands[item_index].upper_keys().any(|upper| &upper == key))
        {
            available.remove(&item_index);
            rows[row_index].matched = Some(Match {
                item_index,
                score: 1.0,
                exact_match: true,
            });
        }
    }
    rows
}

struct FuzzyMatch {
    row_index: usize,
    item_index: usize,
    score: f64,
}

impl Ord for FuzzyMatch {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then_with(|| other.row_index.cmp(&self.row_index))
            .then_with(|| other.item_index.cmp(&self.item_index))
    }
}

impl PartialOrd for FuzzyMatch {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for FuzzyMatch {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for FuzzyMatch {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docx::{Paragraph, ParagraphKind};

    fn candidate(headline: &str, match_headline: &str) -> MatchCandidate {
        MatchCandidate {
            headline: headline.into(),
            match_headline: match_headline.into(),
            kj_uppers: Vec::new(),
        }
    }

    fn headers(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|&line| line.into()).collect()
    }

    #[test]
    #[allow(non_snake_case)]
    fn degisiklik_D23_dsf_vtr_isaretleri_eslestirmede_yok_sayilir() {
        for (line, expected) in [
            ("DSÖ'DEN KANSER RAPORU (DSF)", "DSÖ'DEN KANSER RAPORU"),
            ("(dsf) İĞNE", "İĞNE"),
            ("[VTR] ŞEHİR", "ŞEHİR"),
            ("DSF: ÇIĞ DÜŞTÜ", "ÇIĞ DÜŞTÜ"),
            ("DSF - ÇIĞ DÜŞTÜ", "ÇIĞ DÜŞTÜ"),
            ("ÇIĞ DÜŞTÜ - dsf.", "ÇIĞ DÜŞTÜ"),
            ("ÇIĞ DÜŞTÜ / VTR / DSF", "ÇIĞ DÜŞTÜ"),
            ("ÇIĞ DÜŞTÜ\u{00A0}DSF", "ÇIĞ DÜŞTÜ"),
            ("DSF", "DSF"),
            ("(DSF)", "(DSF)"),
            ("DSFX RAPORU", "DSFX RAPORU"),
            ("RAPOR VTRS", "RAPOR VTRS"),
            ("DSF'DEN AÇIKLAMA", "DSF'DEN AÇIKLAMA"),
            ("BAŞLIK (DSF", "BAŞLIK (DSF"),
            ("", ""),
        ] {
            assert_eq!(match_text(line), expected, "{line}");
        }
        let long = format!("{} DSF", "Ş".repeat(10_000));
        assert_eq!(match_text(&long).chars().count(), 10_000);
        let nfd = "C\u{327}IG\u{306} (DSF)";
        assert_eq!(match_text(nfd), "C\u{327}IG\u{306}");

        let lines = headers(&["ÇIĞ DÜŞTÜ (DSF)", "çığ düştü", "AYRI HABER"]);
        let rows = resolve_matches_with_duplicates(&lines, &[candidate("ÇIĞ DÜŞTÜ", "")]);
        assert!(rows[0].matched.as_ref().unwrap().exact_match);
        assert_eq!(rows[1].duplicate_of, Some(0));
        assert_eq!(rows[2].matched, None);
    }

    #[test]
    #[allow(non_snake_case)]
    fn degisiklik_D23_ust_kj_tam_eslesmesi_legacy_atamayi_degistirmez() {
        let with_uppers = |headline: &str, first: &str, uppers: &[&str]| MatchCandidate {
            headline: headline.into(),
            match_headline: first.into(),
            kj_uppers: uppers.iter().map(|upper| (*upper).into()).collect(),
        };
        // Blok 0 iki haberin KJ'sini taşıyor (karışma); bulanık eşleşen satır bloğunu korur.
        let lines = headers(&["SEL FELAKETİ YARATTI", "KAR YAĞIŞI REKOR", "KISA HABER"]);
        let candidates = [
            with_uppers(
                "SEL FELAKETİ",
                "SEL FELAKETİ",
                &["SEL FELAKETİ", "KAR YAĞIŞI REKOR"],
            ),
            with_uppers(
                "UZUN SPOT CÜMLESİ",
                "\"ALINTI\"",
                &["\"ALINTI\"", "KISA HABER"],
            ),
        ];
        let rows = resolve_matches_with_duplicates(&lines, &candidates);
        let row0 = rows[0].matched.as_ref().unwrap();
        assert_eq!((row0.item_index, row0.exact_match), (0, false));
        assert_eq!(rows[1].matched, None);
        let row2 = rows[2].matched.as_ref().unwrap();
        assert_eq!(
            (row2.item_index, row2.exact_match, row2.score),
            (1, true, 1.0)
        );
        assert!(candidates[1].is_exact("KISA HABER (DSF)"));
        assert_eq!(score_headline_item("KISA HABER", &candidates[1]), 1.0);
        assert!(!candidates[1].is_exact(""));
    }

    #[test]
    #[allow(non_snake_case)]
    fn degisiklik_D16_tekrar_ayri_blok_olsa_da_eslesmez() {
        let lines = headers(&["ŞEHİR GÜNDEMİ", "şehir gündemi!", "GÜNDEM NOTLARI"]);
        let candidates = [
            candidate("ŞEHİR GÜNDEMİ", ""),
            candidate("ŞEHİR GÜNDEMİ", "GÜNDEM NOTLARI"),
        ];
        let rows = resolve_matches_with_duplicates(&lines, &candidates);
        assert_eq!(rows[0].matched.as_ref().unwrap().item_index, 0);
        assert_eq!(rows[1].matched, None);
        assert_eq!(rows[1].duplicate_of, Some(0));
        assert_eq!(rows[1].quality(false, false), MatchQuality::Duplicate);
        assert_eq!(rows[2].matched.as_ref().unwrap().item_index, 1);
        assert_eq!(resolve_matches(&lines, &candidates)[1], None);
    }

    #[test]
    #[allow(non_snake_case)]
    fn degisiklik_D16_ilk_satir_eslesmese_de_tekrar_bilgisi_doner() {
        let lines = headers(&["Ankara", "İstanbul", "ankara!", "ANKARA"]);
        let rows = resolve_matches_with_duplicates(&lines, &[]);
        assert_eq!(rows[0].quality(false, false), MatchQuality::Missing);
        assert_eq!(rows[2].duplicate_of, Some(0));
        assert_eq!(rows[3].duplicate_of, Some(0));
    }

    #[test]
    fn tam_eslesmeler_sira_ve_blok_indeksine_gore_once_atanir() {
        let lines = headers(&["sel faciası", "sel", "baskın"]);
        let candidates = [candidate("sel", "baskın"), candidate("sel", "baskın")];
        let matches = resolve_matches(&lines, &candidates);
        assert_eq!(matches[0], None);
        assert_eq!(matches[1].as_ref().unwrap().item_index, 0);
        assert_eq!(matches[2].as_ref().unwrap().item_index, 1);
        assert!(
            matches[1..]
                .iter()
                .flatten()
                .all(|matched| matched.exact_match)
        );
    }

    #[test]
    fn esit_bulanik_skorlarda_satir_ve_blok_indeksi_kullanilir() {
        let lines = headers(&["sel faciası", "sel baskını"]);
        let candidates = [candidate("sel", ""), candidate("", "sel")];
        let matches = resolve_matches(&lines, &candidates);
        for (index, matched) in matches.iter().enumerate() {
            assert_eq!(
                *matched,
                Some(Match {
                    item_index: index,
                    score: 0.5,
                    exact_match: false,
                }),
            );
        }
    }

    #[test]
    fn daha_yuksek_bulanik_skor_once_atanir() {
        let lines = headers(&["sel gece", "sel yağış kıyı"]);
        let matches = resolve_matches(&lines, &[candidate("sel yağış", "")]);
        assert_eq!(matches[0], None);
        assert_eq!(matches[1].as_ref().unwrap().score, 2.0 / 3.0);
    }

    #[test]
    fn numara_onekleri_ve_gecis_satirlari() {
        let rows = build_display_rows(&headers(&[
            "001.\u{feff}İLK  HABER",
            "1- İKİNCİ",
            "1) ÜÇÜNCÜ",
            "05.   ",
            "SONRAKİ",
            "١- Arap rakamı",
            "   ",
            "77. A\nB",
        ]));
        let expected = [
            ("001", Some("İLK  HABER"), Some(0)),
            ("1", Some("İKİNCİ"), Some(1)),
            ("3", Some("1) ÜÇÜNCÜ"), Some(2)),
            ("05", None, None),
            ("5", Some("SONRAKİ"), Some(3)),
            ("6", Some("١- Arap rakamı"), Some(4)),
            ("7", None, None),
            ("8", Some("77. A\nB"), Some(5)),
        ];
        for (row, (order, text, news_index)) in rows.iter().zip(expected) {
            assert_eq!(
                (row.order.as_str(), row.text.as_deref(), row.news_index),
                (order, text, news_index)
            );
            assert_eq!(row.is_transition(), text.is_none());
        }
        assert_eq!(rows.len(), expected.len());
    }

    #[test]
    fn belge_satirlarinda_js_bosluklari_sadelestirilir() {
        let paragraphs = ["\u{feff} ", "  Şehir\t\n  Gündemi\u{feff}", "\u{0085}"]
            .into_iter()
            .map(|text| Paragraph {
                text: text.into(),
                kind: ParagraphKind::ListItem {
                    num_id: "10".into(),
                    ilvl: 0,
                },
                has_bold_run: false,
                runs: Vec::new(),
            })
            .collect();
        assert_eq!(
            extract_lines(&Document { paragraphs }),
            ["Şehir Gündemi", "\u{0085}"]
        );
    }

    #[test]
    fn bulanik_esik_dahil_ve_esik_alti_reddedilir() {
        let words = (10..35)
            .map(|number| format!("k{number}"))
            .collect::<Vec<_>>();
        let full = words.join(" ");
        let edge = candidate(&words[..7].join(" "), "");
        let low = candidate(&words[..6].join(" "), "");
        assert_eq!(score_headline_item(&full, &edge), 0.28);
        assert_eq!(score_headline_item(&full, &low), 0.24);
        let matches = resolve_matches(&[full], &[low, edge]);
        assert_eq!(matches[0].as_ref().unwrap().item_index, 1);
        assert_eq!(
            resolve_matches(&[words.join(" ")], &[candidate(&words[..6].join(" "), "")]),
            [None],
        );
    }

    #[test]
    fn dogrulama_esikleri_ve_kj_durumu() {
        for (score, quality) in [
            (0.95, MatchQuality::Exact),
            (0.95_f64.next_down(), MatchQuality::Review),
            (0.3, MatchQuality::Review),
            (0.3_f64.next_down(), MatchQuality::Low),
            (0.28, MatchQuality::Low),
        ] {
            let row = RowMatch {
                matched: Some(Match {
                    item_index: 0,
                    score,
                    exact_match: false,
                }),
                duplicate_of: None,
            };
            assert_eq!(row.quality(true, false), quality);
            assert_eq!(row.quality(false, true), MatchQuality::Missing);
        }
        let row = RowMatch {
            matched: None,
            duplicate_of: None,
        };
        assert_eq!(row.quality(false, true), MatchQuality::Manual);
        assert_eq!(row.quality(false, false), MatchQuality::Missing);
    }

    #[test]
    fn turkce_nfd_ve_uzun_baslik_eslesir() {
        let text = "İ I Ş Ğ Ü Ö Ç ".repeat(8192);
        let decomposed = "i ı ş ğ ü ö ç ".repeat(8192);
        let candidates = [candidate("ilgisiz başlık", &decomposed)];
        assert_eq!(score_headline_item(&text, &candidates[0]), 1.0);
        assert!(
            resolve_matches(&[text], &candidates)[0]
                .as_ref()
                .unwrap()
                .exact_match
        );
    }

    #[test]
    fn bos_girdi_ve_bos_eslesme_anahtari() {
        assert!(extract_lines(&Document { paragraphs: vec![] }).is_empty());
        assert!(build_display_rows(&[]).is_empty());
        assert!(resolve_matches(&[], &[candidate("Gündem", "")]).is_empty());
        let lines = headers(&["Kayıp", "!", "?"]);
        assert_eq!(resolve_matches(&lines, &[]), [None, None, None]);
        let rows = resolve_matches_with_duplicates(&lines, &[candidate("?!", "")]);
        assert!(
            rows.iter()
                .all(|row| row.duplicate_of.is_none() && row.matched.is_none())
        );
        assert_eq!(score_headline_item("!", &candidate("?", "")), 0.0);
        assert_eq!(
            score_headline_item("başlık", &candidate(" ", "\u{feff}")),
            -1.0
        );
    }
}
