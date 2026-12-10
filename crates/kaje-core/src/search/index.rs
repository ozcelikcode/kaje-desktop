//! Bellek içi KJ indeksi ve toleranslı arama.

use std::{cmp::Reverse, ops::Range, path::PathBuf, time::SystemTime};

use unicode_normalization::UnicodeNormalization;

use super::{parse::KjEntry, scan::IndexCache};

/// Sorgu ve indeks metinlerini karşılaştırma biçimine getirir: NFC → Türkçe küçük
/// harf → Türkçe harfler ASCII (ç→c, ğ→g, ı→i, ö→o, ş→s, ü→u, â/î/û→a/i/u) →
/// harf/rakam dışı her şey boşluk → boşluklar sadeleşir.
///
/// Sıralamadaki katı `tr_lower` kuralından farklıdır: "ISTANBUL" ile "İstanbul" eşleşir.
pub fn fold(s: &str) -> String {
    let nfc: String = s.nfc().collect();
    fold_mapped(&nfc).0
}

/// [`fold`] (NFC adımı hariç) ve her çıktı baytının kaynak metindeki karakter sırası.
fn fold_mapped(s: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(s.len());
    let mut map = Vec::with_capacity(s.len());
    let mut pending_space = false;
    let mut push = |c: char, index: usize, out: &mut String, pending: &mut bool| {
        if !c.is_alphanumeric() {
            *pending = true;
            return;
        }
        if *pending && !out.is_empty() {
            out.push(' ');
            map.push(index);
        }
        *pending = false;
        let start = out.len();
        out.push(c);
        map.extend(std::iter::repeat_n(index, out.len() - start));
    };
    for (index, c) in s.chars().enumerate() {
        match c {
            'I' | 'İ' | 'ı' => push('i', index, &mut out, &mut pending_space),
            '\u{0300}'..='\u{036F}' => {}
            other => {
                for lower in other.to_lowercase() {
                    push(ascii_fold(lower), index, &mut out, &mut pending_space);
                }
            }
        }
    }
    (out, map)
}

fn ascii_fold(c: char) -> char {
    match c {
        'ç' => 'c',
        'ğ' => 'g',
        'ı' => 'i',
        'ö' => 'o',
        'ş' => 's',
        'ü' => 'u',
        'â' => 'a',
        'î' => 'i',
        'û' => 'u',
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: PathBuf,
    pub modified: SystemTime,
    pub size: u64,
    pub root_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub entry: KjEntry,
    pub source: PathBuf,
    pub root_label: String,
    pub modified: SystemTime,
    /// `entry.upper` içinde vurgulanacak karakter (bayt değil) aralıkları.
    pub upper_ranges: Vec<Range<usize>>,
    /// `entry.lower` içinde vurgulanacak karakter aralıkları.
    pub lower_ranges: Vec<Range<usize>>,
}

struct Indexed {
    entry: KjEntry,
    source: usize,
    upper: String,
    lower: String,
}

#[derive(Default)]
pub struct KjIndex {
    sources: Vec<SourceFile>,
    entries: Vec<Indexed>,
}

/// Bir token yalnız bu uzunluktan itibaren kelime ortasında da eşleşir.
const MIN_SUBSTRING_CHARS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Substring,
    AllPrefix,
    Phrase,
}

impl KjIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_cache(cache: &IndexCache) -> Self {
        let mut index = Self::new();
        for file in cache.files() {
            index.add_file(
                SourceFile {
                    path: file.path.clone(),
                    modified: file.modified,
                    size: file.size,
                    root_label: file.root_label.clone(),
                },
                file.entries.iter().cloned(),
            );
        }
        index
    }

    pub fn add_file(&mut self, source: SourceFile, entries: impl IntoIterator<Item = KjEntry>) {
        let source_index = self.sources.len();
        self.sources.push(source);
        for entry in entries {
            self.entries.push(Indexed {
                upper: fold_mapped(&entry.upper).0,
                lower: fold_mapped(&entry.lower).0,
                entry,
                source: source_index,
            });
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn sources(&self) -> &[SourceFile] {
        &self.sources
    }

    /// Sorgunun her token'ı ÜST+ALT metninde kelime öneki olarak ya da (en az 3
    /// karakterse) alt dize olarak geçmelidir. Sıra: çok kelimeli tam ifade > tüm
    /// token'lar kelime öneki > alt dize; eşitlikte ÜST'te eşleşen, daha yeni dosya,
    /// yol ve paragraf. Boş sorgu en yeni dosyaların kayıtlarını döndürür.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        self.search_counted(query, limit).0
    }

    /// [`Self::search`] ve sınırdan önceki toplam eşleşme sayısı.
    pub fn search_counted(&self, query: &str, limit: usize) -> (Vec<SearchHit>, usize) {
        if limit == 0 {
            return (Vec::new(), 0);
        }
        let phrase = fold(query);
        let tokens: Vec<&str> = phrase.split(' ').filter(|t| !t.is_empty()).collect();
        let mut matches: Vec<(Tier, bool, usize)> = Vec::new();
        for (index, item) in self.entries.iter().enumerate() {
            if tokens.is_empty() {
                matches.push((Tier::Substring, false, index));
                continue;
            }
            let mut all_prefix = true;
            let mut all_in_upper = true;
            let mut matched = true;
            for token in &tokens {
                let in_upper = token_match(&item.upper, token);
                let in_lower = token_match(&item.lower, token);
                let Some(prefix) = in_upper.max(in_lower) else {
                    matched = false;
                    break;
                };
                all_prefix &= prefix;
                all_in_upper &= in_upper.is_some();
            }
            if !matched {
                continue;
            }
            let tier = if tokens.len() > 1
                && (item.upper.contains(phrase.as_str()) || item.lower.contains(phrase.as_str()))
            {
                Tier::Phrase
            } else if all_prefix {
                Tier::AllPrefix
            } else {
                Tier::Substring
            };
            matches.push((tier, all_in_upper, index));
        }
        matches.sort_by(|a, b| {
            let (ea, eb) = (&self.entries[a.2], &self.entries[b.2]);
            let (sa, sb) = (&self.sources[ea.source], &self.sources[eb.source]);
            (Reverse(a.0), Reverse(a.1), Reverse(sa.modified), &sa.path)
                .cmp(&(Reverse(b.0), Reverse(b.1), Reverse(sb.modified), &sb.path))
                .then(ea.entry.paragraph.cmp(&eb.entry.paragraph))
                .then(a.2.cmp(&b.2))
        });
        let total = matches.len();
        let hits = matches
            .into_iter()
            .take(limit)
            .map(|(_, _, index)| self.hit(index, &tokens))
            .collect();
        (hits, total)
    }

    fn hit(&self, index: usize, tokens: &[&str]) -> SearchHit {
        let item = &self.entries[index];
        let source = &self.sources[item.source];
        SearchHit {
            upper_ranges: highlight(&item.entry.upper, tokens),
            lower_ranges: highlight(&item.entry.lower, tokens),
            entry: item.entry.clone(),
            source: source.path.clone(),
            root_label: source.root_label.clone(),
            modified: source.modified,
        }
    }
}

fn is_word_start(text: &str, at: usize) -> bool {
    at == 0 || text.as_bytes()[at - 1] == b' '
}

fn allows_substring(token: &str) -> bool {
    token.chars().count() >= MIN_SUBSTRING_CHARS
}

/// `Some(true)`: kelime öneki; `Some(false)`: yalnız alt dize; `None`: eşleşme yok.
fn token_match(text: &str, token: &str) -> Option<bool> {
    let mut found = None;
    for (at, _) in text.match_indices(token) {
        if is_word_start(text, at) {
            return Some(true);
        }
        if allows_substring(token) {
            found = Some(false);
        }
    }
    found
}

fn highlight(original: &str, tokens: &[&str]) -> Vec<Range<usize>> {
    if tokens.is_empty() || original.is_empty() {
        return Vec::new();
    }
    let (folded, map) = fold_mapped(original);
    let chars: Vec<char> = original.chars().collect();
    let end_after_marks = |mut end: usize| {
        while chars
            .get(end)
            .is_some_and(|c| ('\u{0300}'..='\u{036F}').contains(c))
        {
            end += 1;
        }
        end
    };
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for token in tokens {
        for (at, matched) in folded.match_indices(token) {
            if is_word_start(&folded, at) || allows_substring(token) {
                ranges.push(map[at]..end_after_marks(map[at + matched.len() - 1] + 1));
            }
        }
    }
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_points_to_original_chars() {
        let (folded, map) = fold_mapped("ŞEHİT, İstanbul");
        assert_eq!(folded, "sehit istanbul");
        assert_eq!(map.len(), folded.len());
        assert_eq!(map[0], 0);
        assert_eq!(map[6], 7);
    }
}
