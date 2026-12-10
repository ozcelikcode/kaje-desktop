//! Haber ve sıralama belgelerinden bülten XML'ini üreten uçtan uca akış.
//!
//! Sıra: `extract_many` → sıralama satırları → eşleştirme (D16 dahil) → XML öğeleri.
//! Saat/dosya adı kontrolü burada yapılmaz (Faz 2).

use crate::{
    docx::Document,
    extract::{EmptyAltKj, ExtractResult, extract_many},
    ranking::{
        Match, MatchCandidate, MatchQuality, RowMatch, build_display_rows, extract_lines,
        resolve_matches_with_duplicates,
    },
    text::split_kj,
    xml::{BulletinXml, RowOutput, XmlHeader, XmlItem},
};

/// Bir haber satırının eşleşme raporu.
#[derive(Debug, PartialEq)]
pub struct RowReport {
    /// `<no>` değeri (sıralamadaki görüntü sırası).
    pub order: String,
    pub header: String,
    pub matched: Option<Match>,
    /// D16: tekrar edilen başlığın ilk haber satırı indeksi.
    pub duplicate_of: Option<usize>,
    /// Otomatik doğrulama sınıfı (§6); eşleşen blokta yazılabilir öğe yoksa `Missing`.
    pub quality: MatchQuality,
    /// Eşleşen blokta olup XML'e yazılmayan (boş, kısa ya da harfsiz) KJ satırları.
    pub skipped_kj_lines: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct BulletinOutput {
    pub xml: BulletinXml,
    /// Haber satırı başına bir kayıt; `xml.rows` ile aynı sırada.
    pub rows: Vec<RowReport>,
    /// XML'e öğe yazılamayan satırlar (legacy `missingIndices`); tekrarlar dahil değil.
    pub missing_rows: Vec<usize>,
    /// D16 tekrar satırları; eksik sayılmaz.
    pub duplicate_rows: Vec<usize>,
    pub extract: ExtractResult,
}

impl BulletinOutput {
    /// D8 birleşik boş ALT_KJ raporu; bunların hiçbiri XML'e girmez.
    pub fn empty_alt_kj(&self) -> &[EmptyAltKj] {
        &self.extract.empty_alt_kj
    }
}

pub fn build_bulletin(
    news: &[(String, Document)],
    ranking: &Document,
    header: XmlHeader,
) -> BulletinOutput {
    let extract = extract_many(news);
    let candidates = match_candidates(&extract);
    let (orders, headers) = ranking_rows(ranking);
    let matches = resolve_matches_with_duplicates(&headers, &candidates);
    let manual = vec![None; headers.len()];
    assemble_bulletin(extract, orders, headers, matches, manual, header)
}

/// Haber bloklarının eşleştirme adayları; indeksler `extract.blocks` ile aynıdır.
pub(crate) fn match_candidates(extract: &ExtractResult) -> Vec<MatchCandidate> {
    extract
        .blocks
        .iter()
        .map(|block| MatchCandidate {
            headline: block.headline.clone(),
            match_headline: block.match_headline.clone(),
            kj_uppers: block
                .kj_lines
                .iter()
                .map(|line| split_kj(line).0)
                .filter(|upper| !upper.is_empty())
                .collect(),
        })
        .collect()
}

/// Sıralama dosyasındaki haber satırlarının `<no>` değerleri ve başlıkları (geçişler hariç).
pub(crate) fn ranking_rows(ranking: &Document) -> (Vec<String>, Vec<String>) {
    build_display_rows(&extract_lines(ranking))
        .into_iter()
        .filter_map(|row| row.text.map(|text| (row.order, text)))
        .unzip()
}

/// Satır kararlarından çıktıyı kurar. `manual[i]` doluysa satır blok yerine o öğeleri yazar;
/// böyle bir satırın `matches[i].matched` değeri `None` olmalıdır.
pub(crate) fn assemble_bulletin(
    extract: ExtractResult,
    orders: Vec<String>,
    headers: Vec<String>,
    matches: Vec<RowMatch>,
    manual: Vec<Option<Vec<XmlItem>>>,
    header: XmlHeader,
) -> BulletinOutput {
    let mut rows = Vec::with_capacity(headers.len());
    let mut reports = Vec::with_capacity(headers.len());
    let mut missing_rows = Vec::new();
    let mut duplicate_rows = Vec::new();
    for (index, (((order, title), row_match), manual)) in orders
        .into_iter()
        .zip(headers)
        .zip(matches)
        .zip(manual)
        .enumerate()
    {
        let kj_lines = row_match.matched.as_ref().map_or(&[][..], |m| {
            extract.blocks[m.item_index].kj_lines.as_slice()
        });

        let mut items = Vec::new();
        let mut skipped_kj_lines = Vec::new();
        for line in kj_lines {
            match XmlItem::from_kj_line(&order, line) {
                Some(item) => items.push(item),
                None => skipped_kj_lines.push(line.clone()),
            }
        }
        let has_manual = manual.is_some();
        items.extend(manual.into_iter().flatten());

        // Müdür kararı (008 ek): legacy "boş olmayan satır var mı" yerine "XML'e yazılabilir
        // öğe var mı"; böylece XML'de eksik kalan satır kalitede de Missing olur.
        let quality = row_match.quality(!items.is_empty(), has_manual);

        let output = if let Some(first_row) = row_match.duplicate_of {
            duplicate_rows.push(index);
            RowOutput::Duplicate {
                order: order.clone(),
                header: title.clone(),
                first_row,
            }
        } else if items.is_empty() {
            missing_rows.push(index);
            RowOutput::Missing {
                order: order.clone(),
                header: title.clone(),
            }
        } else {
            RowOutput::Items(items)
        };
        rows.push(output);
        reports.push(RowReport {
            order,
            header: title,
            matched: row_match.matched,
            duplicate_of: row_match.duplicate_of,
            quality,
            skipped_kj_lines,
        });
    }

    BulletinOutput {
        xml: BulletinXml { header, rows },
        rows: reports,
        missing_rows,
        duplicate_rows,
        extract,
    }
}
