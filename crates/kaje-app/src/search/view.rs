//! Arama sonuçlarını ve indeks durumunu arayüz metnine çevirir (G/Ç yok).

use std::{
    ops::Range,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime};
use kaje_core::{
    repo::{RepoRoot, RepoRootKind},
    search::{ScanReport, SearchHit as CoreHit},
};

use crate::{SearchHit, TextSpan, ranking_view::model};

/// Sorgu varken gösterilen en çok sonuç; boş sorgu tüm KJ listesini gösterir.
pub(super) const RESULT_LIMIT: usize = 200;

const MONTHS: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];

/// Sonuç satırı; iş parçacıkları arasında taşınır, kopyalama ve "dosyaya git" için saklanır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HitRow {
    pub upper: String,
    pub lower: String,
    pub upper_ranges: Vec<Range<usize>>,
    pub lower_ranges: Vec<Range<usize>>,
    pub heading: String,
    pub source: PathBuf,
    pub source_name: String,
    pub source_folder: String,
    pub date_label: String,
}

impl HitRow {
    pub fn new(hit: CoreHit, roots: &[RepoRoot]) -> Self {
        let modified: DateTime<Local> = hit.modified.into();
        Self {
            source_name: hit
                .source
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            source_folder: source_folder(&hit.source, &hit.root_label, roots),
            date_label: date_label(modified.date_naive()),
            heading: hit.entry.heading.unwrap_or_default(),
            upper: hit.entry.upper,
            lower: hit.entry.lower,
            upper_ranges: hit.upper_ranges,
            lower_ranges: hit.lower_ranges,
            source: hit.source,
        }
    }

    pub fn item(&self) -> SearchHit {
        SearchHit {
            upper_spans: model(spans(&self.upper, &self.upper_ranges)),
            lower_spans: model(spans(&self.lower, &self.lower_ranges)),
            has_lower: !self.lower.is_empty(),
            heading: self.heading.as_str().into(),
            source_name: self.source_name.as_str().into(),
            source_folder: self.source_folder.as_str().into(),
            date_label: self.date_label.as_str().into(),
        }
    }
}

/// Sonuç listesinin salt okunur, tembel modeli. 10.000+ satırda bütün `SearchHit`
/// nesnelerini baştan oluşturmak yerine ListView'un istediği satırı o an üretir.
pub(super) struct HitModel {
    rows: Arc<Vec<HitRow>>,
}

impl HitModel {
    pub fn new(rows: Arc<Vec<HitRow>>) -> Self {
        Self { rows }
    }
}

impl slint::Model for HitModel {
    type Data = SearchHit;

    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row_data(&self, row: usize) -> Option<SearchHit> {
        self.rows.get(row).map(HitRow::item)
    }

    fn model_tracker(&self) -> &dyn slint::ModelTracker {
        &()
    }
}

/// Metni vurgulu / vurgusuz parçalara böler. Aralıklar karakter indeksidir;
/// örtüşen ve bitişik aralıklar birleşir, boş ve taşan aralıklar yok sayılır.
pub(super) fn spans(text: &str, ranges: &[Range<usize>]) -> Vec<TextSpan> {
    let chars: Vec<char> = text.chars().collect();
    let mut marks = vec![false; chars.len()];
    for range in ranges {
        let end = range.end.min(chars.len());
        for mark in marks.iter_mut().take(end).skip(range.start) {
            *mark = true;
        }
    }
    let mut parts: Vec<(String, bool)> = Vec::new();
    for (ch, hit) in chars.into_iter().zip(marks) {
        match parts.last_mut() {
            Some((text, last)) if *last == hit => text.push(ch),
            _ => parts.push((ch.to_string(), hit)),
        }
    }
    parts
        .into_iter()
        .map(|(text, hit)| TextSpan {
            text: text.into(),
            hit,
        })
        .collect()
}

/// Türkçe binlik ayırıcı: 12480 → "12.480".
pub(super) fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    out
}

/// "04 Şubat 2026".
pub(super) fn date_label(date: NaiveDate) -> String {
    format!(
        "{:02} {} {}",
        date.day(),
        MONTHS[date.month0() as usize],
        date.year()
    )
}

/// Boş sorguda "Tüm KJ'ler (12.480)"; sorguda "38 sonuç" ya da sınır aşıldıysa
/// "1.234 sonuç, ilk 200 gösteriliyor". Sonuç yoksa boş.
pub(super) fn result_label(all: bool, shown: usize, total: usize) -> String {
    if total == 0 {
        String::new()
    } else if all {
        format!("Tüm KJ'ler ({})", thousands(total))
    } else if total > shown {
        format!(
            "{} sonuç, ilk {} gösteriliyor",
            thousands(total),
            thousands(shown)
        )
    } else {
        format!("{} sonuç", thousands(total))
    }
}

/// Köşedeki kaynak satırı: "Kaynak: Yerel Depo (C:\Kaje), Ağ deposu (\\sunucu\paylasim) (erişilemedi)".
pub(super) fn source_summary(roots: &[RepoRoot], unreachable: &[&RepoRoot]) -> String {
    if roots.is_empty() {
        return "Kaynak: depo kökü tanımlı değil".to_owned();
    }
    let parts: Vec<String> = roots
        .iter()
        .map(|root| {
            let mut part = format!("{} ({})", root.label, root.path.display());
            if unreachable.iter().any(|item| item.path == root.path) {
                part.push_str(" (erişilemedi)");
            }
            part
        })
        .collect();
    format!("Kaynak: {}", parts.join(", "))
}

/// Boş indeksin nedeni (029 tarama raporundan). İndeks doluysa boş.
pub(super) fn scan_detail(roots: &[RepoRoot], report: &ScanReport, index_empty: bool) -> String {
    if !index_empty {
        return String::new();
    }
    if !roots.is_empty() && unreachable_roots(roots, report).len() == roots.len() {
        return "Depo köklerine erişilemedi; dosya taranamadı.".to_owned();
    }
    if report.found_files == 0 {
        return "Depo köklerinde .docx, .txt veya .doc dosyası bulunamadı.".to_owned();
    }
    format!(
        "{} dosya tarandı, hiçbirinde KJ bulunamadı.",
        thousands(report.found_files)
    )
}

/// Taramada erişilemeyen kökler (rapordaki "<etiket> (<yol>):" önekiyle).
pub(super) fn unreachable_roots<'a>(
    roots: &'a [RepoRoot],
    report: &ScanReport,
) -> Vec<&'a RepoRoot> {
    roots
        .iter()
        .filter(|root| {
            let prefix = format!("{} ({}):", root.label, root.path.display());
            report
                .unreachable
                .iter()
                .any(|item| item.starts_with(&prefix))
        })
        .collect()
}

pub(super) fn progress_label(done: usize, total: usize) -> String {
    format!(
        "Taranıyor: {} / {} dosya",
        thousands(done),
        thousands(total)
    )
}

/// "12.480 KJ, 1.312 dosya. Son güncelleme 14:32" (bugün değilse tarih de yazılır).
pub(super) fn summary(entries: usize, files: usize, at: NaiveDateTime, today: NaiveDate) -> String {
    let when = if at.date() == today {
        at.format("%H:%M").to_string()
    } else {
        format!("{} {}", date_label(at.date()), at.format("%H:%M"))
    };
    format!(
        "{} KJ, {} dosya. Son güncelleme {when}",
        thousands(entries),
        thousands(files)
    )
}

pub(super) fn local_time(time: SystemTime) -> NaiveDateTime {
    DateTime::<Local>::from(time).naive_local()
}

/// "<kök etiketi> › <köke göre klasör, / ile>".
pub(super) fn source_folder(path: &Path, root_label: &str, roots: &[RepoRoot]) -> String {
    let parent = path.parent().unwrap_or(Path::new(""));
    let root = roots
        .iter()
        .filter(|root| parent.starts_with(&root.path))
        .max_by_key(|root| (root.label == root_label, root.path.components().count()));
    let Some(relative) = root.and_then(|root| parent.strip_prefix(&root.path).ok()) else {
        return format!("{root_label} › {}", parent.display());
    };
    let parts: Vec<_> = relative
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        root_label.to_owned()
    } else {
        format!("{root_label} › {}", parts.join("/"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CopyKind {
    Upper,
    Lower,
    Both,
}

/// Panoya gidecek metin ve bildirim. Metin dosyadaki gibi kalır; alt boşsa
/// "ikisi" yalnız ÜST'ü kopyalar. Kopyalanacak bir şey yoksa `Err(bildirim)`.
pub(super) fn copy_text(
    kind: CopyKind,
    upper: &str,
    lower: &str,
) -> Result<(String, &'static str), &'static str> {
    match kind {
        CopyKind::Upper if upper.is_empty() => Err("Bu KJ'nin ÜST satırı yok."),
        CopyKind::Upper => Ok((upper.to_owned(), "ÜST KJ kopyalandı")),
        CopyKind::Lower if lower.is_empty() => Err("Bu KJ'nin ALT satırı yok."),
        CopyKind::Lower => Ok((lower.to_owned(), "ALT KJ kopyalandı")),
        CopyKind::Both => match (upper.is_empty(), lower.is_empty()) {
            (true, true) => Err("Kopyalanacak KJ metni yok."),
            (false, true) => Ok((upper.to_owned(), "KJ kopyalandı")),
            (true, false) => Ok((lower.to_owned(), "KJ kopyalandı")),
            (false, false) => Ok((format!("{upper}\n{lower}"), "KJ kopyalandı")),
        },
    }
}

/// Tarama sonrası uyarı metni ve okunamayan dosya listesi.
pub(super) fn scan_warning(
    roots: &[RepoRoot],
    report: &ScanReport,
    extra: &[String],
) -> (String, Vec<String>) {
    let unreachable = unreachable_roots(roots, report);
    let mut parts: Vec<String> = Vec::new();
    if !unreachable.is_empty() {
        let names: Vec<String> = unreachable
            .iter()
            .map(|root| root.path.display().to_string())
            .collect();
        let reachable: Vec<&RepoRoot> = roots
            .iter()
            .filter(|root| !unreachable.iter().any(|other| other.path == root.path))
            .collect();
        let tail = if reachable.is_empty() {
            "önceki taramanın sonuçları gösteriliyor."
        } else if reachable
            .iter()
            .all(|root| root.kind == RepoRootKind::Local)
        {
            "yalnız yerel depo arandı."
        } else {
            "yalnız erişilebilen depolar arandı."
        };
        parts.push(format!("{} erişilemedi; {tail}", names.join(", ")));
    }
    if !report.skipped.is_empty() {
        parts.push(format!(
            "{} dosya okunamadı.",
            thousands(report.skipped.len())
        ));
    }
    parts.extend(extra.iter().cloned());
    let skipped = report
        .skipped
        .iter()
        .map(|(path, reason)| format!("{} — {reason}", path.display()))
        .collect();
    (parts.join(" "), skipped)
}
