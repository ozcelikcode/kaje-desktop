//! D20: ayraç (`***`) unutulduğu için tek blokta birleşen haberleri bulur.
//!
//! Her blok için aday bölme noktaları (yeni haberin başladığı paragraf) aranır; adayın
//! güven puanı yapısal, içerik ve sıralama sinyallerinin ağırlıklı toplamıdır. Puan
//! [`AUTO_THRESHOLD`] üstündeyse otomatik bölünür, [`SUGGEST_THRESHOLD`] üstündeyse
//! kullanıcıya öneri sunulur, altındaysa dokunulmaz. Yanlış otomatik bölme kaçırılan
//! karışmadan daha zararlı olduğu için otomatik eşik temkinlidir (productContext §1).
//!
//! Bölme noktası ancak yapısal bir ipucu varsa (önceki haberin KJ'lerinden ya da bağlantı
//! satırlarından sonra metin, ardından VTR, kalın başlık…) aday olur. KJ satırları içerik
//! benzerliğiyle bölümlere dağıtılır; blok başlığına benzeyen ya da başka bir KJ ile aynı
//! üst başlığı taşıyan KJ asla taşınmaz (aynı habere ait çoklu KJ'ler bölünmez).

use std::{collections::BTreeSet, fmt};

use unicode_normalization::UnicodeNormalization;

use crate::{
    docx::Document,
    extract::{
        BlockLayout, ExtractResult, NewsBlock, is_emphasized, is_ignored_metadata_line,
        is_likely_headline, kj_prefix_rest,
    },
    ranking::{MatchCandidate, score_headline_item},
    text::{
        has_empty_alt_kaje, jaccard_similarity, js_trim, normalize_headline_key, split_kj,
        split_pipe, tokenize_for_match,
    },
};

/// Bu puan ve üstü: otomatik bölünür (geri alınabilir).
pub const AUTO_THRESHOLD: f64 = 0.80;
/// Bu puan ve üstü (otomatik eşiğin altı): kullanıcıya öneri sunulur.
pub const SUGGEST_THRESHOLD: f64 = 0.50;

// Yapısal sinyaller (toplamı `STRUCTURE_CAP` ile sınırlı).
/// Önceki haberin KJ'lerinden sonra yeni metin başlıyor (legacy kurtarmanın kalın olmayan hâli).
const W_AFTER_KJ: f64 = 0.30;
/// Blok içinde bağlantı (URL) satırlarından sonra yeni metin başlıyor.
const W_AFTER_LINKS: f64 = 0.20;
/// Aday satırdan hemen sonra (en fazla bir paragraf arayla) VTR geliyor: haber yapısı tekrarı.
const W_NEWS_STRUCTURE: f64 = 0.20;
/// Aday satır kalın ve başlık benzeri.
const W_BOLD_TITLE: f64 = 0.20;
/// Gövdesi küçük harfli blokta büyük harfli kısa satır.
const W_TITLE_IN_PLAIN_BODY: f64 = 0.15;
/// Aday satır kısa ve başlık benzeri (başka bir yapısal ipucu varsa eklenir).
const W_SHORT_TITLE: f64 = 0.05;
const STRUCTURE_CAP: f64 = 0.45;

// İçerik sinyalleri.
/// Taşınan KJ'nin üst başlığı blok başlığıyla hiç ortak sözcük taşımıyor.
const W_FOREIGN_UPPER: f64 = 0.15;
/// Ortak sözcük az (Jaccard < `HEADLINE_OWNED`).
const W_WEAK_UPPER: f64 = 0.05;
/// Taşınan KJ'nin yeni bölümle örtüşmesi diğer bölümlerden en az `GAP_STRONG` fazla.
const W_AFFINITY_STRONG: f64 = 0.25;
const W_AFFINITY: f64 = 0.15;
const P_AFFINITY_NEGATIVE: f64 = 0.10;
/// Aday başlık, taşınan KJ'nin üst başlığıyla örtüşüyor.
const W_TITLE_ECHO: f64 = 0.10;
/// Karşı sinyal: aday başlık blok başlığıyla örtüşüyor (aynı konunun devamı).
const P_TOPIC_CONTINUES: f64 = 0.20;
/// Karşı sinyal: bloğun başlığa ait KJ'si yeni bölümle de örtüşüyor (aynı haberin devamı).
const P_OWNED_KJ_COVERS: f64 = 0.30;

// Sıralama sinyalleri.
const W_RANKING_SEPARATE: f64 = 0.15;
const P_RANKING_SAME: f64 = 0.20;

/// KJ'nin bir bölüme atanması için gereken en az örtüşme farkı.
const AFFINITY_MARGIN: f64 = 0.15;
const AFFINITY_MIN: f64 = 0.25;
const GAP_STRONG: f64 = 0.30;
/// Üst başlığı blok başlığına bu kadar benzeyen KJ blokta kalır.
const HEADLINE_OWNED: f64 = 0.25;
const TITLE_ECHO_MIN: f64 = 0.20;
const TOPIC_OVERLAP: f64 = 0.25;
const SHORT_TITLE_MAX: usize = 90;
const MAX_HEADLINE_CHARS: usize = 120;
/// `MatchQuality::Review` alt sınırı.
const RANKING_MIN_SCORE: f64 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixLevel {
    Auto,
    Suggest,
    None,
}

impl MixLevel {
    pub fn from_confidence(confidence: f64) -> Self {
        if confidence >= AUTO_THRESHOLD {
            Self::Auto
        } else if confidence >= SUGGEST_THRESHOLD {
            Self::Suggest
        } else {
            Self::None
        }
    }
}

/// Bulgunun kalıcı kimliği: kaynak dosya ve bölme paragrafı. Aynı haber dosyası yüklü
/// kaldıkça değişmez (blok indeksleri değişse de).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MixFindingId {
    pub source: String,
    pub split_at_paragraph: usize,
}

impl fmt::Display for MixFindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.source, self.split_at_paragraph)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixFinding {
    pub id: MixFindingId,
    /// Bölünmemiş çıkarımdaki blok indeksi.
    pub block_index: usize,
    /// Bloğun (birleşik) başlığı.
    pub headline: String,
    /// Yeni haberin başladığı paragrafın belgedeki indeksi.
    pub split_at_paragraph: usize,
    pub new_headline: String,
    /// Yeni habere taşınacak KJ satırları (blok sırasıyla).
    pub moved_kj_lines: Vec<String>,
    pub confidence: f64,
    pub level: MixLevel,
    /// Kullanıcıya gösterilebilir Türkçe gerekçeler.
    pub reasons: Vec<String>,
}

/// Bütün bloklar için bulguları üretir (`None` seviyeli adaylar dahil), blok ve paragraf
/// sırasıyla. `extract` bölünmemiş `extract_many(docs)` çıktısı olmalıdır.
/// `ranking_headers` boşsa sıralama sinyali kullanılmaz.
pub fn detect_mixing(
    docs: &[(String, Document)],
    extract: &ExtractResult,
    ranking_headers: &[String],
) -> Vec<MixFinding> {
    extract
        .blocks
        .iter()
        .zip(&extract.layouts)
        .enumerate()
        .flat_map(|(block_index, (block, layout))| {
            docs.get(layout.doc_index)
                .map(|(_, doc)| detect_block(doc, block_index, block, layout, ranking_headers))
                .unwrap_or_default()
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Kj,
    Link,
    Vtr,
    Meta,
    Text,
}

struct Item {
    paragraph: usize,
    kind: Kind,
    text: String,
    bold: bool,
    title_like: bool,
    tokens: BTreeSet<String>,
}

fn classify(doc: &Document, layout: &BlockLayout) -> Vec<Item> {
    let end = layout.end_paragraph.min(doc.paragraphs.len());
    let start = (layout.headline_paragraph + 1).min(end);
    (start..end)
        .filter_map(|paragraph| {
            let source = &doc.paragraphs[paragraph];
            let nfc: String = source.text.nfc().collect();
            let text = js_trim(&nfc);
            if text.is_empty() {
                return None;
            }
            let lower = text.to_lowercase();
            let kind = if kj_prefix_rest(text).is_some() {
                Kind::Kj
            } else if lower.starts_with("http://") || lower.starts_with("https://") {
                Kind::Link
            } else if is_ignored_metadata_line(text) {
                // Kalan metadata: VTR ya da EDİTÖR.
                if lower.starts_with("vtr") {
                    Kind::Vtr
                } else {
                    Kind::Meta
                }
            } else {
                Kind::Text
            };
            Some(Item {
                paragraph,
                kind,
                text: text.to_owned(),
                bold: is_emphasized(source),
                title_like: is_likely_headline(text),
                tokens: token_set(text),
            })
        })
        .collect()
}

fn token_set(text: &str) -> BTreeSet<String> {
    tokenize_for_match(text).into_iter().collect()
}

/// KJ satırının üst kısmı (`|` varsa ona göre).
fn kj_upper(line: &str) -> String {
    if line.contains('|') {
        split_pipe(line).0
    } else {
        split_kj(line).0
    }
}

struct Boundary {
    item: usize,
    structure: f64,
    reasons: Vec<String>,
}

/// `item` konumundaki metin satırı yeni haber başlangıcı olabilir mi.
fn boundary_cues(items: &[Item], item: usize, plain_body: bool) -> Option<Boundary> {
    let current = &items[item];
    let chars = current.text.chars().count();
    let previous_text = items[..item].iter().rposition(|i| i.kind == Kind::Text);
    let since_text = &items[previous_text.map_or(0, |p| p + 1)..item];
    let mut reasons = Vec::new();
    let mut structure = 0.0;

    if since_text.iter().any(|i| i.kind == Kind::Kj) {
        structure += W_AFTER_KJ;
        reasons.push("Önceki haberin KJ satırlarından sonra yeni bir metin başlıyor".to_owned());
    } else if item > 0 && items[item - 1].kind == Kind::Link {
        structure += W_AFTER_LINKS;
        reasons.push("Bağlantı satırlarından sonra yeni bir metin başlıyor".to_owned());
    }
    let next_vtr = items[item + 1..]
        .iter()
        .take(2)
        .position(|i| i.kind == Kind::Vtr)
        .is_some_and(|offset| offset == 0 || items[item + 1].kind == Kind::Text);
    if next_vtr {
        structure += W_NEWS_STRUCTURE;
        reasons.push("Ardından VTR geliyor: ikinci bir haber yapısı başlıyor".to_owned());
    }
    if current.bold && current.title_like && chars <= MAX_HEADLINE_CHARS {
        structure += W_BOLD_TITLE;
        reasons.push("Kalın, büyük harfli başlık satırı".to_owned());
    } else if plain_body && !current.bold && current.title_like && chars <= SHORT_TITLE_MAX {
        structure += W_TITLE_IN_PLAIN_BODY;
        reasons.push("Büyük harfli kısa satır gövde metninden ayrışıyor (kalın değil)".to_owned());
    }
    if structure == 0.0 {
        return None;
    }
    if current.title_like && chars <= SHORT_TITLE_MAX {
        structure += W_SHORT_TITLE;
    }
    Some(Boundary {
        item,
        structure: structure.min(STRUCTURE_CAP),
        reasons,
    })
}

fn find_boundaries(items: &[Item]) -> Vec<Boundary> {
    let texts: Vec<&Item> = items.iter().filter(|i| i.kind == Kind::Text).collect();
    // Gövde büyük çoğunlukla küçük harfliyse büyük harfli kısa satır ayırt edicidir.
    let plain_body =
        !texts.is_empty() && texts.iter().filter(|i| i.title_like).count() * 2 < texts.len();
    // İlk VTR'den önceki metin (spot) yeni haber sayılmaz.
    let first_vtr = items.iter().position(|i| i.kind == Kind::Vtr);
    let mut boundaries: Vec<Boundary> = Vec::new();
    let mut texts_seen = 0;
    let mut previous_text_was_boundary = false;
    for (index, item) in items.iter().enumerate() {
        if item.kind != Kind::Text {
            continue;
        }
        let before_vtr = first_vtr.is_some_and(|vtr| index < vtr);
        let candidate = (texts_seen > 0 && !before_vtr && !previous_text_was_boundary)
            .then(|| boundary_cues(items, index, plain_body))
            .flatten();
        previous_text_was_boundary = candidate.is_some();
        boundaries.extend(candidate);
        texts_seen += 1;
    }
    boundaries
}

struct Kj<'a> {
    line: &'a str,
    paragraph: usize,
    upper: String,
    upper_key: String,
    tokens: BTreeSet<String>,
    headline_similarity: f64,
}

fn containment(kj: &BTreeSet<String>, section: &BTreeSet<String>) -> f64 {
    if kj.is_empty() {
        return 0.0;
    }
    kj.intersection(section).count() as f64 / kj.len() as f64
}

/// `boundaries` ile tanımlı bölümlere KJ'leri dağıtır; her KJ için bölüm indeksi.
fn assign(
    kjs: &[Kj<'_>],
    items: &[Item],
    boundaries: &[Boundary],
    headline: &str,
) -> (Vec<usize>, Vec<Vec<f64>>) {
    let starts: Vec<usize> = boundaries.iter().map(|b| items[b.item].paragraph).collect();
    let section_of = |paragraph: usize| starts.iter().filter(|&&s| paragraph >= s).count();
    let mut sections = vec![token_set(headline); starts.len() + 1];
    // Spot (ilk VTR'den önceki metin) bütün bloğu özetler; karışmış haberlerde iki haberi
    // birlikte anabilir (04 Şubat FAS/Japonya). Bölüm içeriğine katılmaz.
    let body_start = items
        .iter()
        .position(|i| i.kind == Kind::Vtr)
        .map_or(0, |vtr| items[vtr].paragraph);
    for item in items
        .iter()
        .filter(|i| i.kind == Kind::Text && i.paragraph > body_start)
    {
        sections[section_of(item.paragraph)].extend(item.tokens.iter().cloned());
    }
    let last_text = items
        .iter()
        .filter(|i| i.kind == Kind::Text)
        .map(|i| i.paragraph)
        .max();
    let first = items.first().map(|i| i.paragraph);
    // KJ'ler bütün metinden sonra toplanmışsa konum bilgi vermez; blok sahibine varsayılır.
    let trailing = kjs
        .iter()
        .filter(|kj| first.is_some_and(|f| kj.paragraph >= f))
        .all(|kj| last_text.is_none_or(|last| kj.paragraph > last));

    let affinities: Vec<Vec<f64>> = kjs
        .iter()
        .map(|kj| {
            sections
                .iter()
                .map(|section| containment(&kj.tokens, section))
                .collect()
        })
        .collect();
    let mut owner: Vec<usize> = kjs
        .iter()
        .zip(&affinities)
        .map(|(kj, aff)| {
            if kj.headline_similarity >= HEADLINE_OWNED
                || normalize_headline_key(&kj.upper) == normalize_headline_key(headline)
            {
                return 0;
            }
            let in_block = first.is_some_and(|f| kj.paragraph >= f);
            let default = if trailing || !in_block {
                0
            } else {
                section_of(kj.paragraph)
            };
            let (best, best_aff) =
                aff.iter()
                    .copied()
                    .enumerate()
                    .fold((default, aff[default]), |acc, (i, a)| {
                        if a > acc.1 { (i, a) } else { acc }
                    });
            if best != default
                && best_aff >= AFFINITY_MIN
                && best_aff - aff[default] >= AFFINITY_MARGIN
            {
                best
            } else {
                default
            }
        })
        .collect();
    // Aynı üst başlığı taşıyan KJ'ler aynı haberdir: hepsi ilkinin bölümüne gider; biri
    // blok sahibindeyse hepsi orada kalır.
    for index in 0..kjs.len() {
        if kjs[index].upper_key.is_empty() {
            continue;
        }
        let group: Vec<usize> = (0..kjs.len())
            .filter(|&other| kjs[other].upper_key == kjs[index].upper_key)
            .collect();
        let target = if group.iter().any(|&g| owner[g] == 0) {
            0
        } else {
            owner[group[0]]
        };
        for g in group {
            owner[g] = target;
        }
    }
    (owner, affinities)
}

fn best_ranking_row(headers: &[String], candidate: &MatchCandidate) -> Option<(usize, f64)> {
    headers
        .iter()
        .enumerate()
        .map(|(row, header)| (row, score_headline_item(header, candidate)))
        .filter(|(_, score)| *score >= RANKING_MIN_SCORE)
        .fold(
            None,
            |best: Option<(usize, f64)>, (row, score)| match best {
                Some((_, best_score)) if best_score >= score => best,
                _ => Some((row, score)),
            },
        )
}

fn match_headline(first_line: Option<&String>, headline: &str) -> String {
    first_line
        .map(|line| split_kj(line).0)
        .filter(|upper| !upper.is_empty())
        .unwrap_or_else(|| headline.to_owned())
}

fn percent(value: f64) -> String {
    format!("%{}", (value * 100.0).round() as i64)
}

fn detect_block(
    doc: &Document,
    block_index: usize,
    block: &NewsBlock,
    layout: &BlockLayout,
    headers: &[String],
) -> Vec<MixFinding> {
    if block.kj_lines.len() < 2 {
        return Vec::new();
    }
    let items = classify(doc, layout);
    let mut boundaries = find_boundaries(&items);
    if boundaries.is_empty() {
        return Vec::new();
    }
    let kjs: Vec<Kj<'_>> = block
        .kj_lines
        .iter()
        .zip(&layout.kj_paragraphs)
        .map(|(line, &paragraph)| {
            let upper = kj_upper(line);
            Kj {
                line,
                paragraph,
                upper_key: normalize_headline_key(&upper),
                headline_similarity: jaccard_similarity(&upper, &block.headline),
                tokens: token_set(line),
                upper,
            }
        })
        .collect();

    // KJ almayan bölüm ayrı haber değildir: sınırı kaldır ve yeniden dağıt.
    let (owner, affinities) = loop {
        let (owner, affinities) = assign(&kjs, &items, &boundaries, &block.headline);
        let empty = (1..=boundaries.len()).rev().find(|s| !owner.contains(s));
        match empty {
            Some(section) => {
                boundaries.remove(section - 1);
                if boundaries.is_empty() {
                    return Vec::new();
                }
            }
            None => break (owner, affinities),
        }
    };
    if !owner.contains(&0) {
        return Vec::new();
    }

    let remaining: Vec<String> = kjs
        .iter()
        .zip(&owner)
        .filter(|(_, o)| **o == 0)
        .map(|(kj, _)| kj.line.to_owned())
        .collect();
    let remaining_row = best_ranking_row(
        headers,
        &MatchCandidate {
            headline: block.headline.clone(),
            match_headline: match_headline(remaining.first(), &block.headline),
            kj_uppers: Vec::new(),
        },
    );

    boundaries
        .iter()
        .enumerate()
        .map(|(index, boundary)| {
            let section = index + 1;
            let start = &items[boundary.item];
            let moved: Vec<usize> = (0..kjs.len()).filter(|&k| owner[k] == section).collect();
            let moved_lines: Vec<String> = moved.iter().map(|&k| kjs[k].line.to_owned()).collect();
            let new_headline = if start.text.chars().count() <= MAX_HEADLINE_CHARS {
                start.text.clone()
            } else {
                kjs[moved[0]].upper.clone()
            };
            let mut reasons = boundary.reasons.clone();
            let mut score = boundary.structure;

            // Üst başlık blok başlığına yabancı mı.
            let max_similarity = moved
                .iter()
                .map(|&k| kjs[k].headline_similarity)
                .fold(0.0, f64::max);
            if max_similarity == 0.0 {
                score += W_FOREIGN_UPPER;
                reasons
                    .push("Taşınan KJ'nin üst başlığı blok başlığıyla hiç örtüşmüyor".to_owned());
            } else {
                score += W_WEAK_UPPER;
            }

            // İçerik örtüşmesi: yeni bölüm ile diğer bölümlerin farkı.
            let gaps: Vec<(f64, f64)> = moved
                .iter()
                .map(|&k| {
                    let aff = &affinities[k];
                    let other = aff
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != section)
                        .map(|(_, a)| *a)
                        .fold(0.0, f64::max);
                    (aff[section], other)
                })
                .collect();
            let gap = gaps.iter().map(|(own, other)| own - other).sum::<f64>() / gaps.len() as f64;
            let (own, other) = gaps[0];
            if gap >= GAP_STRONG {
                score += W_AFFINITY_STRONG;
            } else if gap >= AFFINITY_MARGIN {
                score += W_AFFINITY;
            } else if gap < 0.0 {
                score -= P_AFFINITY_NEGATIVE;
            }
            if gap >= AFFINITY_MARGIN {
                reasons.push(format!(
                    "KJ içeriği yeni bölümle örtüşüyor ({} / önceki haber {})",
                    percent(own),
                    percent(other)
                ));
            } else {
                reasons.push(format!(
                    "KJ içeriği bölümleri net ayırmıyor ({} / önceki haber {})",
                    percent(own),
                    percent(other)
                ));
            }

            let echo = moved
                .iter()
                .map(|&k| jaccard_similarity(&new_headline, &kjs[k].upper))
                .fold(0.0, f64::max);
            if echo >= TITLE_ECHO_MIN {
                score += W_TITLE_ECHO;
                reasons.push("Aday başlık KJ üst başlığıyla örtüşüyor".to_owned());
            }
            if jaccard_similarity(&new_headline, &block.headline) >= TOPIC_OVERLAP {
                score -= P_TOPIC_CONTINUES;
                reasons.push(
                    "Blok başlığıyla ortak sözcükler var: aynı konunun devamı olabilir".to_owned(),
                );
            }
            // Bloğun kendi haberine ait (başlığa benzeyen) bir KJ bu bölümü de anlatıyorsa
            // bölüm aynı haberin devamıdır.
            let owned_covers = (0..kjs.len()).any(|k| {
                owner[k] == 0
                    && kjs[k].headline_similarity >= HEADLINE_OWNED
                    && affinities[k][section] >= AFFINITY_MIN
                    && affinities[k][section] >= affinities[k][0]
            });
            if owned_covers {
                score -= P_OWNED_KJ_COVERS;
                reasons.push(
                    "Bloğun kendi KJ'si de bu bölümü anlatıyor: aynı haberin devamı olabilir"
                        .to_owned(),
                );
            }

            if !headers.is_empty() {
                let new_row = best_ranking_row(
                    headers,
                    &MatchCandidate {
                        headline: new_headline.clone(),
                        match_headline: match_headline(moved_lines.first(), &new_headline),
                        kj_uppers: Vec::new(),
                    },
                );
                match (new_row, remaining_row) {
                    (Some((row, _)), Some((same, _))) if row == same => {
                        score -= P_RANKING_SAME;
                        reasons.push(format!(
                            "İki bölüm de sıralamada aynı satıra benziyor: «{}»",
                            headers[row]
                        ));
                    }
                    (Some((row, _)), _) => {
                        score += W_RANKING_SEPARATE;
                        reasons.push(format!(
                            "Sıralamada ayrı bir satırla eşleşiyor: «{}»",
                            headers[row]
                        ));
                    }
                    (None, _) => reasons
                        .push("Yeni haber sıralamada yok; bölünürse XML'e yazılmaz".to_owned()),
                }
            }

            let confidence = score.clamp(0.0, 1.0);
            MixFinding {
                id: MixFindingId {
                    source: block.source.clone(),
                    split_at_paragraph: start.paragraph,
                },
                block_index,
                headline: block.headline.clone(),
                split_at_paragraph: start.paragraph,
                new_headline,
                moved_kj_lines: moved_lines,
                confidence,
                level: MixLevel::from_confidence(confidence),
                reasons,
            }
        })
        .collect()
}

/// Bölmeleri uygular. Bölünen bloğun yerinde önce kalan haber, ardından yeni haberler
/// (paragraf sırasıyla) durur. İkinci değer her bulgu için `(kalan blok, yeni blok)`
/// indeksidir (`findings` sırasıyla). Başka bloğa ait ya da artık geçerli olmayan
/// (KJ'si bulunmayan) bulgu yok sayılır ve `None` döner.
pub fn apply_splits(
    extract: ExtractResult,
    findings: &[&MixFinding],
) -> (ExtractResult, Vec<Option<(usize, usize)>>) {
    let ExtractResult {
        blocks,
        empty_kj_warnings,
        empty_alt_indices: _,
        empty_alt_kj,
        orphan_kj_lines,
        headless_kj_groups,
        layouts,
    } = extract;
    let mut placements = vec![None; findings.len()];
    let mut new_blocks = Vec::with_capacity(blocks.len());
    let mut new_layouts = Vec::with_capacity(blocks.len());
    // Eski blok → (yeni indeks, satırlar) parçaları.
    let mut parts_of: Vec<Vec<usize>> = Vec::with_capacity(blocks.len());

    for (block_index, (block, layout)) in blocks.into_iter().zip(layouts).enumerate() {
        let mut own: Vec<(usize, &MixFinding)> = findings
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                f.block_index == block_index
                    && f.id.source == block.source
                    && !f.moved_kj_lines.is_empty()
                    && f.moved_kj_lines.iter().all(|l| block.kj_lines.contains(l))
            })
            .map(|(i, f)| (i, *f))
            .collect();
        own.sort_by_key(|(_, f)| f.split_at_paragraph);
        let moved: BTreeSet<&String> = own.iter().flat_map(|(_, f)| &f.moved_kj_lines).collect();
        let keep: Vec<usize> = (0..block.kj_lines.len())
            .filter(|&k| !moved.contains(&block.kj_lines[k]))
            .collect();
        if own.is_empty() || keep.is_empty() {
            parts_of.push(vec![new_blocks.len()]);
            new_blocks.push(block);
            new_layouts.push(layout);
            continue;
        }

        let pick = |indices: &[usize]| -> (Vec<String>, Vec<usize>) {
            indices
                .iter()
                .map(|&k| (block.kj_lines[k].clone(), layout.kj_paragraphs[k]))
                .unzip()
        };
        let base = new_blocks.len();
        let mut parts = vec![base];
        let (lines, paragraphs) = pick(&keep);
        new_blocks.push(NewsBlock {
            headline: block.headline.clone(),
            match_headline: match_headline(lines.first(), &block.headline),
            kj_lines: lines,
            source: block.source.clone(),
        });
        new_layouts.push(BlockLayout {
            doc_index: layout.doc_index,
            headline_paragraph: layout.headline_paragraph,
            end_paragraph: own[0].1.split_at_paragraph,
            kj_paragraphs: paragraphs,
        });
        for (position, (finding_index, finding)) in own.iter().enumerate() {
            let indices: Vec<usize> = (0..block.kj_lines.len())
                .filter(|&k| finding.moved_kj_lines.contains(&block.kj_lines[k]))
                .collect();
            let (lines, paragraphs) = pick(&indices);
            placements[*finding_index] = Some((base, new_blocks.len()));
            parts.push(new_blocks.len());
            new_blocks.push(NewsBlock {
                headline: finding.new_headline.clone(),
                match_headline: match_headline(lines.first(), &finding.new_headline),
                kj_lines: lines,
                source: block.source.clone(),
            });
            new_layouts.push(BlockLayout {
                doc_index: layout.doc_index,
                headline_paragraph: finding.split_at_paragraph,
                end_paragraph: own
                    .get(position + 1)
                    .map_or(layout.end_paragraph, |(_, next)| next.split_at_paragraph),
                kj_paragraphs: paragraphs,
            });
        }
        parts_of.push(parts);
    }

    // Eski blok + KJ satırı → yeni blok.
    let locate = |old: usize, line: Option<&String>| -> usize {
        let parts = &parts_of[old];
        line.and_then(|line| {
            parts
                .iter()
                .copied()
                .find(|&p| new_blocks[p].kj_lines.contains(line))
        })
        .unwrap_or(parts[0])
    };
    let empty_alt_kj = empty_alt_kj
        .into_iter()
        .map(|mut entry| {
            if let Some(old) = entry.block_index {
                let new = locate(old, Some(&entry.kj_line));
                entry.block_index = Some(new);
                entry.headline = Some(new_blocks[new].headline.clone());
            }
            entry
        })
        .collect();
    let headless_kj_groups = headless_kj_groups
        .into_iter()
        .map(|mut group| {
            group.merged_into = group
                .merged_into
                .map(|old| locate(old, group.kj_lines.first()));
            group
        })
        .collect();
    let empty_alt_indices = new_blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.kj_lines.iter().any(|l| has_empty_alt_kaje(l)))
        .map(|(i, _)| i)
        .collect();

    (
        ExtractResult {
            blocks: new_blocks,
            empty_kj_warnings,
            empty_alt_indices,
            empty_alt_kj,
            orphan_kj_lines,
            headless_kj_groups,
            layouts: new_layouts,
        },
        placements,
    )
}
