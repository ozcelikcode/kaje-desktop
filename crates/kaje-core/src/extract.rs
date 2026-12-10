//! Haber DOCX'inden haber bloklarını ve KJ satırlarını çıkarır.
//!
//! `legacy/web/assets/kaje.js` `loadPanel1` / `pushCurrentGroup` mantığının birebir
//! taşımasıdır (bkz. `memory-bank/port-notes.md` §3). Bilinçli farklar: D5 (çoklu
//! dosyada seçim sırası), D8 (boş ALT_KJ birleşik raporu), paragraf metni NFC'ye çevrilir.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

use crate::docx::{Document, Paragraph, ParagraphKind};
use crate::text::{has_empty_alt_kaje, is_js_whitespace, js_trim, split_kj, split_pipe};

/// Bir haber bloğu: başlık ve bloktaki KJ satırları (`panel1Headlines` öğesi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsBlock {
    pub headline: String,
    /// İlk KJ satırının üst kısmı; boşsa başlık (`parts.upper || line`, port-notes §12).
    pub match_headline: String,
    /// `KJ:` öneki atılmış, blok içinde tekrarsız KJ satırları.
    pub kj_lines: Vec<String>,
    /// Kaynak dosya adı.
    pub source: String,
}

impl NewsBlock {
    /// Kaynak adında "DSF" geçiyor mu (port-notes §3.4; eşleştirmeyi etkilemez).
    pub fn is_dsf(&self) -> bool {
        is_dsf_name(&self.source)
    }

    /// Kartta gösterilecek kaynak etiketi: DSF dosyası için "DSF", diğerlerinde
    /// uzantısız ad (18 karakterden uzunsa ilk 15 + "...").
    pub fn source_label(&self) -> String {
        if self.is_dsf() {
            return "DSF".to_owned();
        }
        let name = strip_document_extension(&self.source);
        if name.chars().count() > 18 {
            let mut short: String = name.chars().take(15).collect();
            short.push_str("...");
            short
        } else {
            name.to_owned()
        }
    }
}

/// Dosya adı DSF (VTR'siz haber) dosyası mı: adda büyük/küçük harf gözetmeksizin "DSF"
/// geçer (legacy `toUpperCase().includes('DSF')`, port-notes §3.4). DSF dosyası haber
/// dosyasıdır; bu bilgi yalnız gösterim içindir.
pub fn is_dsf_name(name: &str) -> bool {
    name.to_uppercase().contains("DSF")
}

/// Tireyle biten ve bloğa eklenmeyen KJ satırı (legacy "Boş KJ tespit edildi" uyarısı).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyKjWarning {
    /// Uyarı anındaki blok başlığı; başlık henüz bulunmadıysa `None`.
    pub headline: Option<String>,
    pub kj_text: String,
    pub source: String,
}

/// Açık blok yokken bulunan, atılan KJ satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrphanKjLine {
    pub text: String,
    pub source: String,
}

/// Başlığı bulunamayan bloğun KJ satırları.
///
/// Legacy `***` ayracında başlıksız bloğu kaydetmez ve KJ'lerini de sıfırlamaz: satırlar
/// sonraki başlıklı bloğa eklenir (`merged_into`). Dosya sonuna kadar başlık gelmezse
/// satırlar kaybolur (`merged_into == None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessKjGroup {
    pub kj_lines: Vec<String>,
    pub source: String,
    pub merged_into: Option<usize>,
}

/// D8: bir KJ satırının ALT_KJ'si neden boş.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyAltReason {
    /// Tire / uzun tire ile bitiyordu; çıkarımda bloktan atıldı.
    TrailingDash,
    /// `|` içeriyor ama ikinci parça boş.
    EmptyAfterPipe,
    /// `|` yok ve tire ayracı bulunamadı.
    NoSeparator,
}

/// D8 birleşik boş ALT_KJ kaydı; bunların hiçbiri XML'e yazılmaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyAltKj {
    pub kj_line: String,
    pub headline: Option<String>,
    pub source: String,
    /// Satır bir bloğa kaydedildiyse o bloğun indeksi.
    pub block_index: Option<usize>,
    pub reason: EmptyAltReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtractResult {
    pub blocks: Vec<NewsBlock>,
    /// Legacy: tireyle biten, atılan KJ satırları (golden `empty_kj_warnings`).
    pub empty_kj_warnings: Vec<EmptyKjWarning>,
    /// Legacy: `has_empty_alt_kaje` satırı içeren blok indeksleri (golden `empty_alt_indices`).
    pub empty_alt_indices: Vec<usize>,
    /// D8 birleşik liste.
    pub empty_alt_kj: Vec<EmptyAltKj>,
    pub orphan_kj_lines: Vec<OrphanKjLine>,
    pub headless_kj_groups: Vec<HeadlessKjGroup>,
    /// D20: her bloğun belgedeki yeri; `blocks` ile aynı indekslidir. Karışma tespiti
    /// (`crate::mixing`) kullanır; eşleştirmeyi ve legacy çıktısını etkilemez.
    pub layouts: Vec<BlockLayout>,
}

/// Bir bloğun kaynak belgedeki paragraf aralığı (D20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockLayout {
    /// `extract_many` girdisindeki belge sırası; `extract_blocks` için 0.
    pub doc_index: usize,
    /// Blok başlığının paragraf indeksi.
    pub headline_paragraph: usize,
    /// Bloğu kapatan paragrafın (ayraç, kurtarma başlığı ya da belge sonu) indeksi; hariç.
    pub end_paragraph: usize,
    /// `kj_lines` ile aynı sırada, her KJ satırının paragraf indeksi.
    pub kj_paragraphs: Vec<usize>,
}

impl ExtractResult {
    fn append(&mut self, other: ExtractResult) {
        let offset = self.blocks.len();
        self.blocks.extend(other.blocks);
        self.empty_kj_warnings.extend(other.empty_kj_warnings);
        self.empty_alt_indices
            .extend(other.empty_alt_indices.into_iter().map(|i| i + offset));
        self.empty_alt_kj
            .extend(other.empty_alt_kj.into_iter().map(|mut entry| {
                entry.block_index = entry.block_index.map(|i| i + offset);
                entry
            }));
        self.orphan_kj_lines.extend(other.orphan_kj_lines);
        self.layouts.extend(other.layouts);
        self.headless_kj_groups
            .extend(other.headless_kj_groups.into_iter().map(|mut group| {
                group.merged_into = group.merged_into.map(|i| i + offset);
                group
            }));
    }
}

/// Tek belgeden blokları çıkarır; bloklar belge sırasındadır.
pub fn extract_blocks(doc: &Document, source: &str) -> ExtractResult {
    let mut scanner = Scanner::new(source);
    for (index, paragraph) in doc.paragraphs.iter().enumerate() {
        let text: String = paragraph.text.nfc().collect();
        scanner.paragraph = index;
        scanner.line(&text, is_emphasized(paragraph));
    }
    scanner.paragraph = doc.paragraphs.len();
    scanner.finish()
}

/// Paragraf vurgulu mu: başlık stili ya da kalın run (`isEmphasized`).
pub(crate) fn is_emphasized(paragraph: &Paragraph) -> bool {
    matches!(paragraph.kind, ParagraphKind::Heading(_)) || paragraph.has_bold_run
}

/// Birden çok belgeden blokları çıkarır (D5): dosya verilen sırayla, dosya içinde belge sırasıyla.
pub fn extract_many(docs: &[(String, Document)]) -> ExtractResult {
    let mut result = ExtractResult::default();
    for (doc_index, (source, doc)) in docs.iter().enumerate() {
        let mut one = extract_blocks(doc, source);
        for layout in &mut one.layouts {
            layout.doc_index = doc_index;
        }
        result.append(one);
    }
    result
}

struct Scanner<'a> {
    source: &'a str,
    in_block: bool,
    headline: String,
    headline_found: bool,
    group: Vec<String>,
    added: BTreeSet<String>,
    /// Önceki başlıksız bloklardan devralınan satır sayısı (`group` başında).
    carried: usize,
    /// İşlenen paragrafın indeksi (D20 yerleşimi için).
    paragraph: usize,
    headline_paragraph: usize,
    /// `group` ile aynı sırada KJ paragraf indeksleri.
    kj_paragraphs: Vec<usize>,
    result: ExtractResult,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            in_block: false,
            headline: String::new(),
            headline_found: false,
            group: Vec::new(),
            added: BTreeSet::new(),
            carried: 0,
            paragraph: 0,
            headline_paragraph: 0,
            kj_paragraphs: Vec::new(),
            result: ExtractResult::default(),
        }
    }

    fn line(&mut self, text: &str, emphasized: bool) {
        let trimmed = js_trim(text);
        if trimmed.is_empty() {
            return;
        }

        if text.contains("***") {
            if self.in_block && !self.headline.is_empty() {
                self.push_group();
            } else if self.in_block {
                self.carried = self.group.len();
            }
            self.in_block = true;
            self.headline_found = false;
            return;
        }

        let likely_headline = is_likely_headline(trimmed);
        let kj = kj_prefix_rest(trimmed);
        let ignored = is_ignored_metadata_line(trimmed);

        if kj.is_none()
            && self.in_block
            && self.headline_found
            && !self.group.is_empty()
            && !ignored
            && emphasized
            && likely_headline
        {
            self.push_group();
            self.in_block = true;
            self.set_headline(trimmed);
            return;
        }

        if let Some(rest) = kj {
            self.kj_line(trimmed, js_trim(rest));
            return;
        }

        if ignored {
            return;
        }

        if likely_headline && (!self.in_block || !self.headline_found) {
            self.in_block = true;
            self.set_headline(trimmed);
        }
    }

    fn set_headline(&mut self, headline: &str) {
        headline.clone_into(&mut self.headline);
        self.headline_found = true;
        self.headline_paragraph = self.paragraph;
    }

    fn kj_line(&mut self, trimmed: &str, line: &str) {
        if !self.in_block {
            self.result.orphan_kj_lines.push(OrphanKjLine {
                text: trimmed.to_owned(),
                source: self.source.to_owned(),
            });
            return;
        }

        if line.ends_with(['-', '–', '—']) {
            let headline = (!self.headline.is_empty()).then(|| self.headline.clone());
            self.result.empty_kj_warnings.push(EmptyKjWarning {
                headline: headline.clone(),
                kj_text: line.to_owned(),
                source: self.source.to_owned(),
            });
            self.result.empty_alt_kj.push(EmptyAltKj {
                kj_line: line.to_owned(),
                headline,
                source: self.source.to_owned(),
                block_index: None,
                reason: EmptyAltReason::TrailingDash,
            });
            return;
        }

        if line.chars().count() > 5 && self.added.insert(duplicate_key(line)) {
            self.group.push(line.to_owned());
            self.kj_paragraphs.push(self.paragraph);
        }
    }

    fn push_group(&mut self) {
        if !self.group.is_empty() && !self.headline.is_empty() {
            let index = self.result.blocks.len();
            let lines = std::mem::take(&mut self.group);
            let (upper, _) = split_kj(&lines[0]);
            let match_headline = if upper.is_empty() {
                self.headline.clone()
            } else {
                upper
            };

            if self.carried > 0 {
                self.result.headless_kj_groups.push(HeadlessKjGroup {
                    kj_lines: lines[..self.carried].to_vec(),
                    source: self.source.to_owned(),
                    merged_into: Some(index),
                });
            }
            if lines.iter().any(|line| has_empty_alt_kaje(line)) {
                self.result.empty_alt_indices.push(index);
            }
            for line in &lines {
                if let Some(reason) = empty_alt_reason(line) {
                    self.result.empty_alt_kj.push(EmptyAltKj {
                        kj_line: line.clone(),
                        headline: Some(self.headline.clone()),
                        source: self.source.to_owned(),
                        block_index: Some(index),
                        reason,
                    });
                }
            }

            self.result.layouts.push(BlockLayout {
                doc_index: 0,
                headline_paragraph: self.headline_paragraph,
                end_paragraph: self.paragraph,
                kj_paragraphs: std::mem::take(&mut self.kj_paragraphs),
            });
            self.result.blocks.push(NewsBlock {
                headline: std::mem::take(&mut self.headline),
                match_headline,
                kj_lines: lines,
                source: self.source.to_owned(),
            });
        }
        self.group.clear();
        self.kj_paragraphs.clear();
        self.headline.clear();
        self.headline_found = false;
        self.added.clear();
        self.carried = 0;
    }

    fn finish(mut self) -> ExtractResult {
        if self.in_block && !self.headline.is_empty() {
            self.push_group();
        } else if !self.group.is_empty() {
            self.result.headless_kj_groups.push(HeadlessKjGroup {
                kj_lines: std::mem::take(&mut self.group),
                source: self.source.to_owned(),
                merged_into: None,
            });
        }
        self.result
    }
}

/// `trimmed.length > 15 && upperRatio > 0.70` (port-notes §3.1 adım 3).
pub(crate) fn is_likely_headline(trimmed: &str) -> bool {
    let len = trimmed.chars().count();
    if len <= 15 {
        return false;
    }
    let upper = trimmed
        .chars()
        .filter(|c| {
            matches!(
                c,
                'A'..='Z' | '0'..='9' | 'Ç' | 'Ğ' | 'İ' | 'Ö' | 'Ş' | 'Ü' | ' ' | '\''
            )
        })
        .count();
    upper as f64 / len as f64 > 0.70
}

/// `/^k\s*j(?:(?:\s*:\s*)|\s+)(.+)$/i` — eşleşirse yakalanan grup.
pub(crate) fn kj_prefix_rest(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix(['k', 'K'])?;
    let rest = rest.trim_start_matches(is_js_whitespace);
    let after_j = rest.strip_prefix(['j', 'J'])?;

    let valid =
        |group: &str| !group.is_empty() && !group.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
    if let Some(after_colon) = after_j
        .trim_start_matches(is_js_whitespace)
        .strip_prefix(':')
    {
        let group = after_colon.trim_start_matches(is_js_whitespace);
        if valid(group) {
            return Some(group);
        }
    }
    if after_j.starts_with(is_js_whitespace) {
        let group = after_j.trim_start_matches(is_js_whitespace);
        if valid(group) {
            return Some(group);
        }
    }
    None
}

/// `/^(?:https?:\/\/|VTR\b|EDİTÖR\s*:)/i` (u bayraksız: `İ` yalnız kendisiyle eşleşir).
pub(crate) fn is_ignored_metadata_line(trimmed: &str) -> bool {
    let starts_ci = |prefix: &str| {
        trimmed
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    };
    if starts_ci("http://") || starts_ci("https://") {
        return true;
    }
    if starts_ci("vtr") {
        let next = trimmed[3..].chars().next();
        if !next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            return true;
        }
    }
    let mut chars = trimmed.chars();
    let editor = [
        &['E', 'e'][..],
        &['D', 'd'],
        &['İ'],
        &['T', 't'],
        &['Ö', 'ö'],
        &['R', 'r'],
    ];
    if editor
        .iter()
        .all(|allowed| chars.next().is_some_and(|c| allowed.contains(&c)))
    {
        return chars
            .as_str()
            .trim_start_matches(is_js_whitespace)
            .starts_with(':');
    }
    false
}

/// Blok içi tekrar anahtarı: `line.toLowerCase().replace(/\s+/g, ' ').trim()` (locale'siz).
fn duplicate_key(line: &str) -> String {
    line.to_lowercase()
        .split(is_js_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn empty_alt_reason(line: &str) -> Option<EmptyAltReason> {
    if line.contains('|') {
        split_pipe(line)
            .1
            .is_empty()
            .then_some(EmptyAltReason::EmptyAfterPipe)
    } else {
        split_kj(line)
            .1
            .is_empty()
            .then_some(EmptyAltReason::NoSeparator)
    }
}

/// `name.replace(/\.(pdf|docx)$/i, '')`.
fn strip_document_extension(name: &str) -> &str {
    for ext in [".docx", ".pdf"] {
        if let Some(cut) = name.len().checked_sub(ext.len())
            && let Some(tail) = name.get(cut..)
            && tail.eq_ignore_ascii_case(ext)
        {
            return &name[..cut];
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    const H1: &str = "EGE'DE GÖÇMEN FACİASI YAŞANDI";
    const H2: &str = "İSTANBUL'DA ŞİDDETLİ YAĞIŞ ÇÖKTÜ";

    fn p(text: &str) -> Paragraph {
        Paragraph {
            text: text.to_owned(),
            kind: ParagraphKind::Normal,
            has_bold_run: false,
            runs: Vec::new(),
        }
    }

    fn bold(text: &str) -> Paragraph {
        Paragraph {
            has_bold_run: true,
            ..p(text)
        }
    }

    fn doc(paragraphs: Vec<Paragraph>) -> Document {
        Document { paragraphs }
    }

    fn run(paragraphs: Vec<Paragraph>) -> ExtractResult {
        extract_blocks(&doc(paragraphs), "test.docx")
    }

    fn lines(result: &ExtractResult) -> Vec<Vec<&str>> {
        result
            .blocks
            .iter()
            .map(|b| b.kj_lines.iter().map(String::as_str).collect())
            .collect()
    }

    #[test]
    fn bos_ve_bosluklu_belge_panik_yok() {
        assert_eq!(run(vec![]), ExtractResult::default());
        assert_eq!(
            run(vec![p(""), p(" \u{FEFF}\t"), p("***"), p("KJ:")]),
            ExtractResult::default()
        );
        assert_eq!(extract_many(&[]), ExtractResult::default());
    }

    #[test]
    fn temel_blok_ve_match_headline() {
        let result = run(vec![
            p("***"),
            p(H1),
            p("KJ: GÖÇMEN FACİASI - 14 KİŞİ ÖLDÜ"),
            p("***"),
            p(H2),
            p("KJ: TEK PARÇA KJ METNİ"),
        ]);
        assert_eq!(result.blocks.len(), 2);
        assert_eq!(result.blocks[0].headline, H1);
        assert_eq!(result.blocks[0].match_headline, "GÖÇMEN FACİASI");
        assert_eq!(result.blocks[0].source, "test.docx");
        // Ayraç yoksa üst = satırın tamamı.
        assert_eq!(result.blocks[1].match_headline, "TEK PARÇA KJ METNİ");
    }

    #[test]
    fn match_headline_pipe_kontrolu_yapmaz_ve_bos_ust_icin_basliga_doner() {
        let result = run(vec![p(H1), p("KJ: ÜST BAŞLIK | ALT-METİN")]);
        assert_eq!(result.blocks[0].match_headline, "ÜST BAŞLIK | ALT");
        let result = run(vec![p(H1), p("KJ: - BAŞTA TİRE VAR")]);
        // `indexOf(' - ') > 0` tutmaz, `'-'` 0'da; ayraç yok → üst = satır.
        assert_eq!(result.blocks[0].match_headline, "- BAŞTA TİRE VAR");
    }

    #[test]
    fn kj_onek_varyantlari() {
        for (input, expected) in [
            ("KJ: METİN BİR", Some("METİN BİR")),
            ("Kj : METİN BİR", Some("METİN BİR")),
            ("kj METİN BİR", Some("METİN BİR")),
            ("k j: METİN BİR", Some("METİN BİR")),
            ("KJ:METİN", Some("METİN")),
            ("KJ\u{00A0}METİN", Some("METİN")),
            ("KJMETİN", None),
            ("KJ:", None),
            ("KJ :", Some(":")),
            ("KJ: A\nB", None),
            ("XKJ: A", None),
            ("ҚJ: A", None),
        ] {
            assert_eq!(kj_prefix_rest(input), expected, "{input:?}");
        }
        let result = run(vec![
            p(H1),
            p("KJ: BİRİNCİ KJ SATIRI"),
            p("Kj : İKİNCİ KJ SATIRI"),
            p("kj ÜÇÜNCÜ KJ SATIRI"),
            p("KJmetin yok sayılır"),
        ]);
        assert_eq!(
            lines(&result),
            [["BİRİNCİ KJ SATIRI", "İKİNCİ KJ SATIRI", "ÜÇÜNCÜ KJ SATIRI"]]
        );
    }

    #[test]
    fn tireyle_biten_kj_atilir_ve_uyarilir() {
        let result = run(vec![
            p("***"),
            p("KJ: BAŞLIKSIZ UYARI -"),
            p(H1),
            p("KJ: UZUN TİRE —  "),
            p("KJ: EN TİRE –"),
            p("KJ: GEÇERLİ KJ - ALT"),
        ]);
        assert_eq!(lines(&result), [["GEÇERLİ KJ - ALT"]]);
        let warnings: Vec<_> = result
            .empty_kj_warnings
            .iter()
            .map(|w| (w.headline.as_deref(), w.kj_text.as_str()))
            .collect();
        assert_eq!(
            warnings,
            [
                (None, "BAŞLIKSIZ UYARI -"),
                (Some(H1), "UZUN TİRE —"),
                (Some(H1), "EN TİRE –"),
            ]
        );
        assert!(
            result
                .empty_alt_kj
                .iter()
                .all(|e| e.reason == EmptyAltReason::TrailingDash && e.block_index.is_none())
        );
    }

    #[test]
    fn pipe_ile_biten_ve_ayracsiz_kj_d8() {
        let result = run(vec![
            p(H1),
            p("KJ: ÜST KISIM |"),
            p("KJ: AYRAÇSIZ KJ SATIRI"),
            p("KJ: ÜST - ALT KISIM"),
            p("***"),
            p(H2),
            p("KJ: TAM | DOLU"),
        ]);
        assert_eq!(lines(&result)[0].len(), 3);
        assert_eq!(result.empty_alt_indices, [0]);
        assert!(result.empty_kj_warnings.is_empty());
        let unified: Vec<_> = result
            .empty_alt_kj
            .iter()
            .map(|e| (e.kj_line.as_str(), e.block_index, e.reason))
            .collect();
        assert_eq!(
            unified,
            [
                ("ÜST KISIM |", Some(0), EmptyAltReason::EmptyAfterPipe),
                ("AYRAÇSIZ KJ SATIRI", Some(0), EmptyAltReason::NoSeparator),
            ]
        );
    }

    #[test]
    fn bes_karakter_ve_alti_kj_sessizce_atilir() {
        let result = run(vec![p(H1), p("KJ: ABCDE"), p("KJ: ŞĞÜÖÇ"), p("KJ: ŞĞÜÖÇİ")]);
        // Bayt değil karakter sayılır: "ŞĞÜÖÇ" 10 bayt ama 5 karakter.
        assert_eq!(lines(&result), [["ŞĞÜÖÇİ"]]);
    }

    #[test]
    fn blok_ici_tekrar_kj_bir_kez_eklenir() {
        let result = run(vec![
            p(H1),
            p("KJ: AYNI  KJ - Satır"),
            p("KJ: ayni kj - satır"),
            p("KJ: aynı kj - satır"),
            p("***"),
            p(H2),
            p("KJ: AYNI  KJ - Satır"),
        ]);
        // Anahtar locale'siz küçültme + boşluk sadeleştirme: "AYNI"→"ayni" (tekrar), "aynı" ayrı.
        // Tekrar kontrolü blok içidir; sonraki blokta aynı satır yine eklenir.
        assert_eq!(
            lines(&result),
            vec![
                vec!["AYNI  KJ - Satır", "aynı kj - satır"],
                vec!["AYNI  KJ - Satır"]
            ]
        );
    }

    #[test]
    fn eksik_ayrac_kalin_buyuk_harf_baslikla_kurtarilir() {
        let result = run(vec![
            p("***"),
            p(H1),
            bold("SPOT DA KALIN VE BÜYÜK HARFTİR AMA KJ ÖNCESİ"),
            p("KJ: BİRİNCİ HABER - ALT"),
            bold(H2),
            p("KJ: İKİNCİ HABER - ALT"),
        ]);
        assert_eq!(result.blocks.len(), 2);
        assert_eq!(result.blocks[1].headline, H2);
        assert_eq!(lines(&result)[1], ["İKİNCİ HABER - ALT"]);

        // Kalın değilse veya metadata ise kurtarma yok.
        for line in [p(H2), bold("VTR: GÖRÜNTÜLER ÇOK UZUN BAŞLIK")] {
            let result = run(vec![p(H1), p("KJ: BİRİNCİ HABER - ALT"), line]);
            assert_eq!(result.blocks.len(), 1);
        }
        // Başlık stili de vurgulu sayılır.
        let heading = Paragraph {
            kind: ParagraphKind::Heading(2),
            ..p(H2)
        };
        let result = run(vec![
            p(H1),
            p("KJ: BİRİNCİ HABER - ALT"),
            heading,
            p("KJ: İKİ - A"),
        ]);
        assert_eq!(result.blocks.len(), 2);
    }

    #[test]
    fn baslik_bulunduktan_sonra_gelen_baslik_benzeri_satir_yok_sayilir() {
        let result = run(vec![p(H1), p(H2), p("KJ: TEK KJ - ALT")]);
        assert_eq!(result.blocks[0].headline, H1);
    }

    #[test]
    fn ayrac_satir_icinde_de_gecerli_ve_geri_kalan_atilir() {
        let result = run(vec![
            p(H1),
            p("KJ: BİR - İKİ"),
            p(&format!("*** {H2}")),
            p("KJ: ÜÇ - DÖRT"),
        ]);
        assert_eq!(result.blocks.len(), 1);
        assert_eq!(result.headless_kj_groups.len(), 1);
        assert_eq!(result.headless_kj_groups[0].merged_into, None);
        assert_eq!(result.headless_kj_groups[0].kj_lines, ["ÜÇ - DÖRT"]);
    }

    #[test]
    fn basliksiz_blok_kjleri_sonraki_bloga_tasinir() {
        let result = run(vec![
            p("***"),
            p("Kısa başlık"),
            p("KJ: SAHİPSİZ KJ - ALT"),
            p("***"),
            p(H1),
            p("KJ: KENDİ KJ - ALT"),
        ]);
        assert_eq!(lines(&result), [["SAHİPSİZ KJ - ALT", "KENDİ KJ - ALT"]]);
        assert_eq!(result.blocks[0].match_headline, "SAHİPSİZ KJ");
        assert_eq!(
            result.headless_kj_groups,
            [HeadlessKjGroup {
                kj_lines: vec!["SAHİPSİZ KJ - ALT".into()],
                source: "test.docx".into(),
                merged_into: Some(0),
            }]
        );
    }

    #[test]
    fn blok_disi_kj_yetim_raporlanir() {
        let result = run(vec![
            p("KJ: BLOKSUZ KJ - ALT"),
            p(H1),
            p("KJ: GEÇERLİ - ALT"),
        ]);
        assert_eq!(result.orphan_kj_lines.len(), 1);
        assert_eq!(result.orphan_kj_lines[0].text, "KJ: BLOKSUZ KJ - ALT");
        assert_eq!(result.blocks.len(), 1);
    }

    #[test]
    fn kjsiz_blok_kaydedilmez() {
        let result = run(vec![p(H1), p("***"), p(H2), p("KJ: TEK - ALT")]);
        assert_eq!(result.blocks.len(), 1);
        assert_eq!(result.blocks[0].headline, H2);
    }

    #[test]
    fn baslik_esikleri() {
        assert!(!is_likely_headline("TAM ON BEŞ HARF")); // 15 karakter
        assert!(is_likely_headline("TAM ON ALTI HARF"));
        // Kesme işareti ’ ve noktalama sayılmaz.
        assert!(!is_likely_headline("ABD’NİN… “BÜYÜK”, “YENİ”?!."));
        assert!(!is_likely_headline("küçük harfli uzun bir satır"));
        assert!(!is_likely_headline("İSTANBUL ŞEHİR"));
    }

    #[test]
    fn nfd_girdi_nfc_olarak_islenir() {
        let nfd_headline: String = H2.nfd().collect();
        let nfd_kj: String = "KJ: ŞİDDETLİ YAĞIŞ - ÇÖKTÜ".nfd().collect();
        let result = run(vec![p(&nfd_headline), p(&nfd_kj)]);
        assert_eq!(result.blocks[0].headline, H2);
        assert_eq!(result.blocks[0].kj_lines, ["ŞİDDETLİ YAĞIŞ - ÇÖKTÜ"]);
    }

    #[test]
    fn metadata_satirlari() {
        for line in [
            "http://ornek.com",
            "HTTPS://ORNEK.COM",
            "VTR",
            "vtr: görüntü",
            "EDİTÖR: AD",
            "edİtör  :",
        ] {
            assert!(is_ignored_metadata_line(line), "{line}");
        }
        for line in ["VTRX", "VTR_1", "Editör: ad", "EDITÖR: AD", "ftp://x", "V"] {
            assert!(!is_ignored_metadata_line(line), "{line}");
        }
    }

    #[test]
    fn cok_uzun_metin() {
        let long_kj = format!("KJ: {} - ALT", "Ş".repeat(100_000));
        let result = run(vec![p(H1), p(&long_kj)]);
        assert_eq!(result.blocks[0].kj_lines[0].chars().count(), 100_006);
    }

    #[test]
    fn extract_many_indeksleri_kaydirir() {
        let first = doc(vec![p(H1), p("KJ: BİRİNCİ |")]);
        let second = doc(vec![
            p("***"),
            p("KJ: SAHİPSİZ - ALT"),
            p("***"),
            p(H2),
            p("KJ: İKİNCİ |"),
        ]);
        let result = extract_many(&[("a.docx".into(), first), ("b-DSF.docx".into(), second)]);
        assert_eq!(result.blocks.len(), 2);
        assert_eq!(result.blocks[1].source, "b-DSF.docx");
        assert_eq!(result.empty_alt_indices, [0, 1]);
        assert_eq!(result.empty_alt_kj[1].block_index, Some(1));
        assert_eq!(result.headless_kj_groups[0].merged_into, Some(1));
    }

    #[test]
    fn kaynak_etiketi() {
        let block = |source: &str| NewsBlock {
            headline: String::new(),
            match_headline: String::new(),
            kj_lines: Vec::new(),
            source: source.into(),
        };
        assert_eq!(block("haber-dsf.docx").source_label(), "DSF");
        assert!(block("haber-dsf.docx").is_dsf());
        assert_eq!(block("04 ŞUBAT 2026.DOCX").source_label(), "04 ŞUBAT 2026");
        assert_eq!(
            block("ÇOK UZUN BİR DOSYA ADI ÖRNEĞİ.docx").source_label(),
            "ÇOK UZUN BİR DO..."
        );
        assert_eq!(block("rapor.pdf").source_label(), "rapor");
        assert_eq!(block("x").source_label(), "x");
    }
}
