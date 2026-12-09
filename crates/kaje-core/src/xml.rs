//! Bülten XML çıktısını üretir ve boş ALT_KJ alanlarını atlar.
//!
//! `legacy/web/assets/kaje.js` `updatePanel4` / `saveKJModal` mantığının taşımasıdır
//! (bkz. `memory-bank/port-notes.md` §5). Bilinçli farklar: D1 (başlık tarih/saati
//! çağırandan gelir), D16 (tekrar satırı çıktıya girmez), D-UPPER (ÜST/ALT KJ Türkçe
//! büyük harf), etiket harf biçimi ayardan (Q1).

use thiserror::Error;

use crate::text::{escape_xml_text, js_trim, split_kj, split_pipe, tr_upper};

/// `<news>`/`<no>` etiketlerinin harf biçimi (Q1). Diğer etiketler değişmez.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagCase {
    #[default]
    Lower,
    Upper,
}

impl TagCase {
    fn news(self) -> &'static str {
        match self {
            Self::Lower => "news",
            Self::Upper => "NEWS",
        }
    }

    fn no(self) -> &'static str {
        match self {
            Self::Lower => "no",
            Self::Upper => "NO",
        }
    }
}

/// XML başlık alanları; değerleri çağıran hesaplar (D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlHeader {
    pub id: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub type_: String,
    /// `HH:MM:SS`
    pub bulletin_time: String,
    pub tag_case: TagCase,
}

/// Şablon kimliği: `rng_u32 % 100000`, 5 haneye sıfırla doldurulmuş (legacy 1679–1689).
pub fn new_template_id(rng_u32: u32) -> String {
    format!("{:05}", rng_u32 % 100_000)
}

/// XML'e yazılabilir tek KJ öğesi.
///
/// Yalnız [`XmlItem::new`] ile kurulur; bu yüzden boş/kısa ALT_KJ taşıyan öğe
/// oluşturulamaz (AGENTS.md kural 6) ve üst/alt metin her zaman Türkçe büyük harftir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlItem {
    no: String,
    upper: String,
    lower: String,
}

impl XmlItem {
    /// Büyük harfe (NFC) çevrilmiş iki taraf da yazma kuralına uyuyorsa (§5.1) öğe döndürür.
    ///
    /// Kural yazılacak metne uygulanır; NFD girdi NFC'de kısalabildiği için legacy'den
    /// (ham metin) farklıdır.
    pub fn new(no: &str, upper: &str, lower: &str) -> Option<Self> {
        let (upper, lower) = (tr_upper(upper), tr_upper(lower));
        (is_writable(&upper) && is_writable(&lower)).then(|| Self {
            no: no.to_owned(),
            upper,
            lower,
        })
    }

    /// Haber bloğundaki bir KJ satırından öğe üretir (`updatePanel4` 1296–1322).
    pub fn from_kj_line(no: &str, line: &str) -> Option<Self> {
        if !is_writable(line) {
            return None;
        }
        let (upper, lower) = if line.contains('|') {
            split_pipe(line)
        } else {
            split_kj(line)
        };
        let upper = if upper.is_empty() { line } else { &upper };
        Self::new(no, upper, &lower)
    }

    pub fn no(&self) -> &str {
        &self.no
    }

    pub fn upper(&self) -> &str {
        &self.upper
    }

    pub fn lower(&self) -> &str {
        &self.lower
    }
}

/// Bir sıralama satırının XML karşılığı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowOutput {
    /// En az bir öğe içerir.
    Items(Vec<XmlItem>),
    /// Eşleşme yok ya da eşleşen blokta yazılabilir KJ yok; çıktıya girmez.
    Missing { order: String, header: String },
    /// D16: aynı başlığın tekrarı; KJ yalnız `first_row` satırına yazılır, bu satır çıktıya girmez.
    Duplicate {
        order: String,
        header: String,
        /// İlk satırın sıfır tabanlı haber satırı indeksi.
        first_row: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulletinXml {
    pub header: XmlHeader,
    pub rows: Vec<RowOutput>,
}

impl BulletinXml {
    /// Sırasıyla XML'e yazılacak bütün öğeler.
    pub fn items(&self) -> impl Iterator<Item = &XmlItem> {
        self.rows.iter().flat_map(|row| match row {
            RowOutput::Items(items) => items.as_slice(),
            RowOutput::Missing { .. } | RowOutput::Duplicate { .. } => &[],
        })
    }
}

/// Kanonik XML metni: legacy başlık ve öğe biçimi, LF, BOM yok.
///
/// Eksik ve tekrar satırları yazılmaz (§5.2 kopyalama çıktısı). Her satırın öğelerinden
/// sonra bir boş satır bırakılır.
pub fn render(xml: &BulletinXml) -> String {
    let header = &xml.header;
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bulletin>\n<id>{}</id>\n<date>{}</date>\n<type>{}</type>\n<bulletin>{}</bulletin>\n<items>\n\n\n",
        escape_xml_text(&header.id),
        escape_xml_text(&header.date),
        escape_xml_text(&header.type_),
        escape_xml_text(&header.bulletin_time),
    );
    let (news, no) = (header.tag_case.news(), header.tag_case.no());
    for row in &xml.rows {
        let RowOutput::Items(items) = row else {
            continue;
        };
        for item in items {
            out.push_str(&format!(
                "<{news}>\n<{no}>{}</{no}>\n<ÜST_KJ>{}</ÜST_KJ>\n<ALT_KJ>{}</ALT_KJ>\n</{news}>\n",
                escape_xml_text(&item.no),
                escape_xml_text(&item.upper),
                escape_xml_text(&item.lower),
            ));
        }
        out.push('\n');
    }
    out.push_str("</items>\n</bulletin>\n");
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ManualKjError {
    /// Yalnız bir tarafı dolu satırlar (sıfır tabanlı çift indeksleri).
    #[error("Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı")]
    IncompletePairs { rows: Vec<usize> },
    #[error("Lütfen en az bir ÜST KJ ve ALT KJ çifti girin")]
    NoValidPair,
}

/// Manuel KJ penceresi çiftlerinden öğe üretir (`saveKJModal`, §5.3).
///
/// İki tarafı boş çift yok sayılır; tek tarafı boş çift varsa hiçbir şey üretilmez;
/// kısa veya harfsiz çift sessizce atlanır.
pub fn manual_items(
    order: &str,
    pairs: &[(String, String)],
) -> Result<Vec<XmlItem>, ManualKjError> {
    let mut incomplete = Vec::new();
    let mut items = Vec::new();
    for (index, (upper, lower)) in pairs.iter().enumerate() {
        let (upper, lower) = (js_trim(upper), js_trim(lower));
        match (upper.is_empty(), lower.is_empty()) {
            (true, true) => {}
            (false, false) => items.extend(XmlItem::new(order, upper, lower)),
            _ => incomplete.push(index),
        }
    }
    if !incomplete.is_empty() {
        return Err(ManualKjError::IncompletePairs { rows: incomplete });
    }
    if items.is_empty() {
        return Err(ManualKjError::NoValidPair);
    }
    Ok(items)
}

/// Legacy `/[a-zA-ZçÇğĞıİöÖşŞüÜ]/` (âîû dahil değil).
fn is_legacy_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || "çÇğĞıİöÖşŞüÜ".contains(c)
}

/// Yazma kuralı: kırpılmış hali 3 karakterden uzun ve en az bir harf içeriyor.
fn is_writable(s: &str) -> bool {
    js_trim(s).chars().count() > 3 && s.chars().any(is_legacy_letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yazma_kurali_karakter_sayar() {
        assert!(!is_writable("   "));
        assert!(!is_writable(" ŞĞÜ "));
        assert!(is_writable("ŞĞÜÇ"));
        assert!(!is_writable("1234"));
        assert!(!is_writable("ââââ"));
    }

    #[test]
    fn pipe_basinda_bos_ust_satirin_kendisine_doner() {
        let item = XmlItem::from_kj_line("1", "| alt metin burada").unwrap();
        assert_eq!(item.upper(), "| ALT METİN BURADA");
        assert_eq!(item.lower(), "ALT METİN BURADA");
    }
}
