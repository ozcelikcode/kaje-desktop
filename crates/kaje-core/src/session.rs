//! Sıralama ekranının durumu ve kuralları (plan.md 4.1).
//!
//! Arayüz yalnız bu modeli çağırır ve gösterir. Her değişiklikte çıktı yeniden hesaplanır.
//! Saat/bülten kontrolü yalnız uyarı üretir; hiçbir yükleme reddedilmez (AGENTS.md kural 7).
//! Kullanıcı seçimleri (`pick_block`) kural 6'ya uyar: bir blok tek satırda kullanılır.
//! Manuel KJ'ler satırın normalize başlık anahtarına bağlıdır ve aynı sıralama dosyası
//! yüklü kaldıkça korunur (D9).
//! D20: karışan haber bulguları (`crate::mixing`) her hesapta üretilir; `Auto` bulgular
//! bölünmüş olarak uygulanır, `Suggest` bulgular kullanıcı kararını bekler. Kararlar
//! [`MixKey`]'e (haber dosyasının oturum kimliği [`NewsId`] + bulgu kimliği) bağlıdır ve o
//! haber dosyası yüklü kaldıkça korunur; farklı klasörlerden gelen aynı adlı iki dosya
//! birbirinin kararını taşımaz (görev 018).

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use chrono::{NaiveDate, NaiveDateTime};
use thiserror::Error;

use crate::{
    docx::Document,
    extract::{extract_many, is_dsf_name},
    mixing::{MixFinding, MixFindingId, MixLevel, apply_splits, detect_mixing},
    pipeline::{BulletinOutput, assemble_bulletin, match_candidates, ranking_rows},
    ranking::{Match, MatchQuality, resolve_matches_with_duplicates, score_headline_item},
    schedule::{
        BulletinSlot, Clock, FileKind, RankingCheck, ScheduleConfig, ScheduleWarning,
        check_news_file, check_ranking_file, day_bulletins, recognize_bulletin, recognize_date,
    },
    text::{is_js_whitespace, normalize_headline_key, normalize_search_text, tokenize_for_match},
    xml::{ManualKjError, RowOutput, TagCase, XmlHeader, manual_items, render},
};

/// Oturumun dışarıdan verilen ayarları.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSettings {
    pub schedule: ScheduleConfig,
    pub tag_case: TagCase,
    /// XML `<type>` değeri.
    pub type_: String,
    /// XML `<id>` değeri (ör. [`crate::xml::new_template_id`]).
    pub template_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionError {
    #[error("Yeniden okunan belgeler yüklü dosyalarla uyuşmuyor")]
    ReloadSources,
    #[error("Önce sıralama dosyası yüklenmeli")]
    NoRanking,
    #[error("{index}. haber dosyası yok (toplam {count})")]
    NewsOutOfRange { index: usize, count: usize },
    #[error("{row}. satır yok (toplam {count} satır)")]
    RowOutOfRange { row: usize, count: usize },
    #[error("{block}. KJ bloğu yok (toplam {count} blok)")]
    BlockOutOfRange { block: usize, count: usize },
    /// D16: tekrar eden başlık satırına KJ verilmez; KJ ilk satıra yazılır.
    #[error("Bu satır {}. satırdaki başlığın tekrarı; KJ yalnız ilk satıra yazılır", .first_row + 1)]
    DuplicateRow { row: usize, first_row: usize },
    #[error(transparent)]
    Manual(#[from] ManualKjError),
    #[error("Karışma bulgusu bulunamadı: {0}")]
    MixFindingNotFound(MixFindingId),
    #[error("Bu bölme otomatik yapılmadı ya da zaten geri alındı: {0}")]
    NotAutoSplit(MixFindingId),
    /// Aynı adlı birden çok haber dosyasında aynı bulgu var; [`MixKey`] ile seçilmeli.
    #[error("Aynı adlı birden çok haber dosyasında bu bulgu var; dosya belirtilmeli: {0}")]
    MixFindingAmbiguous(MixFindingId),
}

/// Haber dosyasının oturumdaki benzersiz kimliği; ekleme sırasıyla verilir, yeniden
/// kullanılmaz. Aynı adlı iki dosya farklı kimlik taşır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NewsId(u64);

impl fmt::Display for NewsId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "haber-{}", self.0)
    }
}

/// Oturumdaki bir haber dosyası. DSF dosyası da haber dosyasıdır; [`NewsFile::is_dsf`]
/// yalnız gösterim (vurgulama) içindir, eşleştirmeyi etkilemez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsFile {
    pub id: NewsId,
    pub name: String,
}

impl NewsFile {
    pub fn is_dsf(&self) -> bool {
        is_dsf_name(&self.name)
    }
}

/// Karışma bulgusunun oturumdaki benzersiz anahtarı: haber dosyası + bulgu kimliği.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MixKey {
    pub news: NewsId,
    pub id: MixFindingId,
}

impl fmt::Display for MixKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.id, self.news)
    }
}

/// Oturum uyarıları; hiçbiri yüklemeyi engellemez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionWarning {
    Ranking(ScheduleWarning),
    News {
        file: String,
        warning: ScheduleWarning,
    },
    /// Ne dosyadaki ne beklenen bülten bulunabildi; XML saati `00:00:00` yazıldı.
    NoBulletinSlot,
    /// D20: karışan haber otomatik bölündü (bilgi; `undo_auto_split` ile geri alınır).
    AutoSplit {
        id: MixFindingId,
        headline: String,
        new_headline: String,
        moved: usize,
    },
}

impl fmt::Display for SessionWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ranking(warning) => write!(f, "Sıralama dosyası: {warning}"),
            Self::News { file, warning } => write!(f, "{file}: {warning}"),
            Self::NoBulletinSlot => f.write_str(
                "Bülten saati belirlenemedi; XML'e 00:00:00 yazıldı, bülten planını kontrol edin",
            ),
            Self::AutoSplit {
                id,
                headline,
                new_headline,
                moved,
            } => write!(
                f,
                "{}: «{headline}» bloğunda iki haber karışmıştı; «{new_headline}» ayrı habere \
                 ayrıldı ({moved} KJ taşındı). Geri alınabilir.",
                id.source
            ),
        }
    }
}

/// `pick_block` sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickOutcome {
    /// Blok bu satırdan alındı; o satır artık eşleşmesiz (eksik) durumda.
    pub taken_from: Option<usize>,
}

/// Bir haber satırının görünüm modeli.
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    /// `<no>` değeri.
    pub order: String,
    pub header: String,
    /// Kullanıcının blok seçtiği ya da manuel KJ girdiği satırlar `Manual`dır.
    pub quality: MatchQuality,
    pub matched_block: Option<usize>,
    /// Başlık kelimeleri; `true` ise eşleşen blok başlığında ortak token var (D11).
    pub header_tokens: Vec<(String, bool)>,
    /// XML'e yazılacak `(ÜST_KJ, ALT_KJ)` çiftleri.
    pub kj_preview: Vec<(String, String)>,
    /// D16: tekrar edilen başlığın ilk satırı.
    pub duplicate_of: Option<usize>,
}

/// En yakın KJ önerisi (D10).
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub block_index: usize,
    /// `score_headline_item`; eşik altı ve -1 dahil.
    pub score: f64,
    pub headline: String,
    pub used_by: Option<usize>,
}

/// Bütün KJ blokları listesindeki bir blok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockView {
    pub block_index: usize,
    pub headline: String,
    pub source: String,
    pub kj_lines: Vec<String>,
    pub used_by: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub news_count: usize,
    pub block_count: usize,
    /// XML'e yazılacak KJ öğesi sayısı.
    pub kj_count: usize,
    /// Haber satırı sayısı (geçişler hariç).
    pub rows: usize,
    /// XML'e en az bir öğe yazan satırlar.
    pub transferred: usize,
    pub missing: usize,
    /// Gözden geçirilmesi gereken (`Review` ya da `Low`) satırlar.
    pub review: usize,
    pub duplicate: usize,
    /// D8 boş ALT_KJ kayıtları.
    pub empty_alt: usize,
}

/// Karışma bulgusunun oturumdaki durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixStatus {
    /// Yüksek güven; otomatik bölündü.
    AutoApplied,
    /// Kullanıcı bölmeyi onayladı.
    Applied,
    /// Öneri; kullanıcı kararı bekleniyor.
    Pending,
    /// Otomatik bölme kullanıcı tarafından geri alındı (yeniden uygulanabilir).
    Undone,
}

/// `mix_findings` öğesi.
#[derive(Debug, Clone, PartialEq)]
pub struct MixFindingView {
    /// Karar metotlarına (`*_by_key`) verilecek benzersiz anahtar.
    pub key: MixKey,
    pub finding: MixFinding,
    pub status: MixStatus,
    /// Bölme uygulandıysa güncel blok listesinde `(kalan haber, ayrılan haber)` indeksleri.
    pub blocks: Option<(usize, usize)>,
}

/// Bulgular (anahtarıyla) ve uygulandıysa `(kalan blok, yeni blok)` indeksleri.
type MixState = Vec<(MixKey, MixFinding, Option<(usize, usize)>)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MixDecision {
    Applied,
    Rejected,
    Undone,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ManualKey {
    Headline(String),
    /// Normalize anahtarı boş başlıklar satır indeksine bağlanır.
    Row(usize),
}

struct RankingFile {
    name: String,
    document: Document,
    loaded_at: NaiveDateTime,
    check: RankingCheck,
    automation_slot: Option<BulletinSlot>,
}

pub struct RankingSession {
    settings: SessionSettings,
    clock: Box<dyn Clock + Send + Sync>,
    /// Seçim sırasıyla haber dosyaları (D5).
    news: Vec<(String, Document)>,
    /// `news` ile aynı sırada oturum kimlikleri.
    news_ids: Vec<NewsId>,
    next_news_id: u64,
    news_warnings: Vec<Vec<ScheduleWarning>>,
    ranking: Option<RankingFile>,
    manual: BTreeMap<ManualKey, Vec<(String, String)>>,
    /// Kullanıcı seçimi: satır → blok. Haber ya da sıralama değişince sıfırlanır.
    picks: BTreeMap<usize, usize>,
    output: BulletinOutput,
    no_slot: bool,
    /// D20 kullanıcı kararları.
    mix_decisions: BTreeMap<MixKey, MixDecision>,
    /// Son hesaplanan `Auto`/`Suggest` bulgular ve uygulandıysa blok yerleri.
    mix: MixState,
}

impl RankingSession {
    /// `clock` yalnız haber dosyası tarih kontrolü için kullanılır.
    pub fn new(settings: SessionSettings, clock: Box<dyn Clock + Send + Sync>) -> Self {
        let output = compute(
            &settings,
            &[],
            &[],
            None,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .0;
        Self {
            settings,
            clock,
            news: Vec::new(),
            news_ids: Vec::new(),
            next_news_id: 0,
            news_warnings: Vec::new(),
            ranking: None,
            manual: BTreeMap::new(),
            picks: BTreeMap::new(),
            output,
            no_slot: false,
            mix_decisions: BTreeMap::new(),
            mix: Vec::new(),
        }
    }

    pub fn settings(&self) -> &SessionSettings {
        &self.settings
    }

    /// Ayarları değiştirir; yüklü sıralama dosyası kendi yükleme anına göre yeniden denetlenir.
    pub fn set_settings(&mut self, settings: SessionSettings) {
        self.settings = settings;
        if let Some(ranking) = &mut self.ranking {
            if let Some(slot) = &mut ranking.automation_slot {
                let bulletins = day_bulletins(
                    slot.date,
                    &self.settings.schedule.week,
                    &self.settings.schedule.exceptions,
                );
                if let Some(bulletin) = bulletins
                    .into_iter()
                    .find(|bulletin| bulletin.id == slot.bulletin.id)
                {
                    slot.bulletin = bulletin;
                }
                ranking.check = check_scheduled_ranking(&ranking.name, slot, &self.settings);
            } else {
                ranking.check = check_ranking(&ranking.name, ranking.loaded_at, &self.settings);
            }
        }
        self.recompute();
    }

    /// Haber dosyasını ekler ve oturumdaki benzersiz kimliğini döndürür.
    pub fn add_news(&mut self, name: impl Into<String>, document: Document) -> NewsId {
        let name = name.into();
        let today = self.clock.now().date();
        let date = recognize_date(&name, FileKind::News, today);
        let id = NewsId(self.next_news_id);
        self.next_news_id += 1;
        self.news_warnings.push(check_news_file(&date, today));
        self.news.push((name, document));
        self.news_ids.push(id);
        self.news_changed();
        id
    }

    pub fn remove_news(&mut self, index: usize) -> Result<(), SessionError> {
        if index >= self.news.len() {
            return Err(SessionError::NewsOutOfRange {
                index,
                count: self.news.len(),
            });
        }
        self.news.remove(index);
        self.news_ids.remove(index);
        self.news_warnings.remove(index);
        self.news_changed();
        Ok(())
    }

    pub fn clear_news(&mut self) {
        self.news.clear();
        self.news_ids.clear();
        self.news_warnings.clear();
        self.news_changed();
    }

    /// Seçim sırasıyla haber dosyası adları.
    pub fn news_names(&self) -> Vec<&str> {
        self.news.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// `news_names` ile aynı sırada oturum kimlikleri.
    pub fn news_ids(&self) -> &[NewsId] {
        &self.news_ids
    }

    /// Seçim sırasıyla haber dosyaları (kimlik, ad, DSF mi).
    pub fn news_files(&self) -> Vec<NewsFile> {
        self.news
            .iter()
            .zip(&self.news_ids)
            .map(|((name, _), id)| NewsFile {
                id: *id,
                name: name.clone(),
            })
            .collect()
    }

    /// Sıralama dosyasını yükler; asla reddetmez, uyarıları döndürür.
    /// Manuel KJ'ler ve blok seçimleri sıfırlanır (D9).
    pub fn set_ranking(
        &mut self,
        name: impl Into<String>,
        document: Document,
        now: NaiveDateTime,
    ) -> RankingCheck {
        let name = name.into();
        let check = check_ranking(&name, now, &self.settings);
        self.ranking = Some(RankingFile {
            name,
            document,
            loaded_at: now,
            check: check.clone(),
            automation_slot: None,
        });
        self.manual.clear();
        self.picks.clear();
        self.recompute();
        check
    }

    /// Aynı kaynakların başarıyla yeniden okunan belgelerini tek işlemde uygular.
    pub fn reload_documents(
        &mut self,
        news: Vec<Document>,
        ranking: Option<Document>,
    ) -> Result<usize, SessionError> {
        if news.len() != self.news.len() || ranking.is_some() != self.ranking.is_some() {
            return Err(SessionError::ReloadSources);
        }

        let before = self.reload_rows();
        let mut decisions = BTreeMap::new();
        if !self.mix_decisions.is_empty() {
            for (key, finding, _) in &self.mix {
                decisions
                    .entry(mix_reload_key(key, finding))
                    .and_modify(|unique| *unique = None)
                    .or_insert_with(|| self.mix_decisions.get(key).copied());
            }
            decisions.retain(|_, decision| decision.is_some());
        }

        for ((_, previous), document) in self.news.iter_mut().zip(news) {
            *previous = document;
        }
        if let (Some(file), Some(document)) = (&mut self.ranking, ranking) {
            let (_, headers) = ranking_rows(&document);
            let keys: BTreeSet<_> = headers
                .iter()
                .enumerate()
                .filter(|(row, header)| {
                    !normalize_headline_key(header).is_empty()
                        || before.get(*row).is_some_and(|old| &old.header == *header)
                })
                .map(|(row, header)| manual_key(header, row))
                .collect();
            self.manual.retain(|key, _| keys.contains(key));
            file.document = document;
        }
        self.picks.clear();
        self.mix_decisions.clear();
        self.recompute();

        // Paragraf eklenince bulgu indeksi kayabilir. Yalnız tekil başlık çiftlerini eşleştir.
        if !decisions.is_empty() {
            let mut new_keys = BTreeMap::new();
            for (key, finding, _) in &self.mix {
                new_keys
                    .entry(mix_reload_key(key, finding))
                    .and_modify(|unique| *unique = None)
                    .or_insert_with(|| Some(key.clone()));
            }
            self.mix_decisions.extend(
                decisions
                    .into_iter()
                    .filter_map(|(key, decision)| Some((new_keys.remove(&key)??, decision?))),
            );
            if !self.mix_decisions.is_empty() {
                self.recompute();
            }
        }

        let after = self.reload_rows();
        Ok(before.len().abs_diff(after.len())
            + before
                .iter()
                .zip(&after)
                .filter(|(old, new)| old != new)
                .count())
    }

    /// Ortak alan klasörünün bülteni, dosya adı tanınmasa da otomatik XML'e yazılır.
    pub fn load_scheduled_documents(
        &mut self,
        news: Vec<(String, Document)>,
        ranking: (String, Document),
        slot: BulletinSlot,
    ) {
        let now = self.clock.now();
        let today = now.date();
        self.news_ids.clear();
        self.news_warnings.clear();
        for (name, _) in &news {
            let date = recognize_date(name, FileKind::News, today);
            self.news_warnings.push(check_news_file(&date, today));
            self.news_ids.push(NewsId(self.next_news_id));
            self.next_news_id += 1;
        }
        self.news = news;
        let (name, document) = ranking;
        let check = check_scheduled_ranking(&name, &slot, &self.settings);
        self.ranking = Some(RankingFile {
            name,
            document,
            loaded_at: now,
            check,
            automation_slot: Some(slot),
        });
        self.manual.clear();
        self.picks.clear();
        self.mix_decisions.clear();
        self.recompute();
    }

    /// Aynı sıralama dosyası otomasyonun seçtiği kaynaksa KJ kararları kalır.
    pub fn use_scheduled_slot(&mut self, slot: BulletinSlot) -> Result<(), SessionError> {
        let ranking = self.ranking.as_mut().ok_or(SessionError::NoRanking)?;
        ranking.check = check_scheduled_ranking(&ranking.name, &slot, &self.settings);
        ranking.automation_slot = Some(slot);
        (self.output.xml.header, self.no_slot) = xml_header(&self.settings, self.ranking.as_ref());
        Ok(())
    }

    fn reload_rows(&self) -> Vec<ReloadRow> {
        self.output
            .rows
            .iter()
            .zip(&self.output.xml.rows)
            .enumerate()
            .map(|(index, (row, output))| {
                let matched = row.matched.as_ref().and_then(|matched| {
                    let index = matched.item_index;
                    let layout = self.output.extract.layouts.get(index)?;
                    let block = self.output.extract.blocks.get(index)?;
                    Some((
                        *self.news_ids.get(layout.doc_index)?,
                        block.headline.clone(),
                    ))
                });
                ReloadRow {
                    header: row.header.clone(),
                    order: row.order.clone(),
                    quality: if self.picks.contains_key(&index) {
                        MatchQuality::Manual
                    } else {
                        row.quality
                    },
                    matched,
                    output: output.clone(),
                }
            })
            .collect()
    }

    pub fn ranking_name(&self) -> Option<&str> {
        self.ranking.as_ref().map(|ranking| ranking.name.as_str())
    }

    pub fn ranking_check(&self) -> Option<&RankingCheck> {
        self.ranking.as_ref().map(|ranking| &ranking.check)
    }

    /// Son hesaplanan çıktı; sıralama yüklenmemişse satırsızdır.
    pub fn output(&self) -> &BulletinOutput {
        &self.output
    }

    pub fn rows(&self) -> Vec<RowView> {
        (0..self.output.rows.len())
            .map(|row| self.row_view(row))
            .collect()
    }

    pub fn row(&self, row: usize) -> Option<RowView> {
        (row < self.output.rows.len()).then(|| self.row_view(row))
    }

    /// Satır başlığına göre bütün bloklar, skor azalan (eşitlikte blok sırası).
    pub fn suggestions(&self, row: usize, limit: usize) -> Vec<Suggestion> {
        let Some(report) = self.output.rows.get(row) else {
            return Vec::new();
        };
        let used_by = self.used_by();
        let mut suggestions: Vec<_> = match_candidates(&self.output.extract)
            .iter()
            .enumerate()
            .map(|(block_index, candidate)| Suggestion {
                block_index,
                score: score_headline_item(&report.header, candidate),
                headline: candidate.headline.clone(),
                used_by: used_by.get(&block_index).copied(),
            })
            .collect();
        suggestions.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(a.block_index.cmp(&b.block_index))
        });
        suggestions.truncate(limit);
        suggestions
    }

    pub fn all_blocks(&self) -> Vec<BlockView> {
        let used_by = self.used_by();
        self.output
            .extract
            .blocks
            .iter()
            .enumerate()
            .map(|(block_index, block)| BlockView {
                block_index,
                headline: block.headline.clone(),
                source: block.source.clone(),
                kj_lines: block.kj_lines.clone(),
                used_by: used_by.get(&block_index).copied(),
            })
            .collect()
    }

    /// Satıra bloğu atar. Blok başka satırdaysa önce oradan alınır (kural 6);
    /// satırın manuel KJ'si silinir. Satır zaten bu bloğu kullanıyorsa hiçbir şey değişmez.
    pub fn pick_block(&mut self, row: usize, block: usize) -> Result<PickOutcome, SessionError> {
        self.editable_row(row)?;
        let count = self.output.extract.blocks.len();
        if block >= count {
            return Err(SessionError::BlockOutOfRange { block, count });
        }
        let owner = self.used_by().get(&block).copied();
        if owner == Some(row) {
            return Ok(PickOutcome { taken_from: None });
        }
        self.picks.retain(|_, picked| *picked != block);
        self.picks.insert(row, block);
        self.manual.remove(&self.manual_key(row));
        self.recompute();
        Ok(PickOutcome { taken_from: owner })
    }

    /// Satıra manuel KJ girer (legacy `saveKJModal` kuralları); satırın blok seçimi kalkar.
    pub fn assign_manual(
        &mut self,
        row: usize,
        pairs: Vec<(String, String)>,
    ) -> Result<(), SessionError> {
        self.editable_row(row)?;
        manual_items(&self.output.rows[row].order, &pairs)?;
        self.picks.remove(&row);
        self.manual.insert(self.manual_key(row), pairs);
        self.recompute();
        Ok(())
    }

    pub fn clear_manual(&mut self, row: usize) -> Result<(), SessionError> {
        self.check_row(row)?;
        if self.manual.remove(&self.manual_key(row)).is_some() {
            self.recompute();
        }
        Ok(())
    }

    /// Manuel pencereyi doldurmak için satırın kayıtlı çiftleri.
    pub fn manual_pairs(&self, row: usize) -> Option<&[(String, String)]> {
        if row >= self.output.rows.len() {
            return None;
        }
        self.manual.get(&self.manual_key(row)).map(Vec::as_slice)
    }

    pub fn summary(&self) -> Summary {
        let output = &self.output;
        let count = |quality: &[MatchQuality]| {
            output
                .rows
                .iter()
                .filter(|row| quality.contains(&row.quality))
                .count()
        };
        Summary {
            news_count: self.news.len(),
            block_count: output.extract.blocks.len(),
            kj_count: output.xml.items().count(),
            rows: output.rows.len(),
            transferred: output
                .xml
                .rows
                .iter()
                .filter(|row| matches!(row, RowOutput::Items(_)))
                .count(),
            missing: output.missing_rows.len(),
            review: count(&[MatchQuality::Review, MatchQuality::Low]),
            duplicate: output.duplicate_rows.len(),
            empty_alt: output.empty_alt_kj().len(),
        }
    }

    /// Kanonik XML metni; sıralama yüklenmemişse boş.
    pub fn xml_text(&self) -> String {
        if self.ranking.is_none() {
            return String::new();
        }
        render(&self.output.xml)
    }

    pub fn warnings(&self) -> Vec<SessionWarning> {
        let ranking = self
            .ranking
            .iter()
            .flat_map(|ranking| ranking.check.warnings.iter().cloned())
            .map(SessionWarning::Ranking);
        let news = self
            .news
            .iter()
            .zip(&self.news_warnings)
            .flat_map(|((file, _), warnings)| {
                warnings.iter().map(|warning| SessionWarning::News {
                    file: file.clone(),
                    warning: warning.clone(),
                })
            });
        let slot = self.no_slot.then_some(SessionWarning::NoBulletinSlot);
        let splits = self
            .mix_findings()
            .into_iter()
            .filter(|view| view.status == MixStatus::AutoApplied)
            .map(|view| SessionWarning::AutoSplit {
                id: view.finding.id,
                headline: view.finding.headline,
                new_headline: view.finding.new_headline,
                moved: view.finding.moved_kj_lines.len(),
            });
        ranking.chain(news).chain(slot).chain(splits).collect()
    }

    /// D20 karışma bulguları (`Auto` ve `Suggest`), blok ve paragraf sırasıyla.
    /// Reddedilen öneriler tekrar gösterilmez.
    pub fn mix_findings(&self) -> Vec<MixFindingView> {
        self.mix
            .iter()
            .filter_map(|(key, finding, blocks)| {
                let status = match (self.mix_decisions.get(key), finding.level) {
                    (Some(MixDecision::Rejected), _) => return None,
                    (Some(MixDecision::Undone), _) => MixStatus::Undone,
                    (Some(MixDecision::Applied), _) => MixStatus::Applied,
                    (None, MixLevel::Auto) => MixStatus::AutoApplied,
                    (None, _) => MixStatus::Pending,
                };
                Some(MixFindingView {
                    key: key.clone(),
                    finding: finding.clone(),
                    status,
                    blocks: *blocks,
                })
            })
            .collect()
    }

    /// Öneriyi (ya da geri alınmış otomatik bölmeyi) uygular: blok bölünür, eşleştirme ve
    /// XML yeniden hesaplanır. Aynı adlı birden çok dosyada aynı bulgu varsa
    /// [`SessionError::MixFindingAmbiguous`] döner; [`Self::apply_split_by_key`] kullanılmalı.
    pub fn apply_split(&mut self, id: &MixFindingId) -> Result<(), SessionError> {
        let key = self.unique_key(id)?;
        self.apply_split_by_key(&key)
    }

    pub fn apply_split_by_key(&mut self, key: &MixKey) -> Result<(), SessionError> {
        self.mix_finding(key)?;
        self.decide(key, MixDecision::Applied);
        Ok(())
    }

    /// Öneriyi reddeder ("Birleşik bırak"); bulgu bir daha gösterilmez. Uygulanmış bir
    /// bölme için de geçerlidir: blok birleşik kalır.
    pub fn reject_split(&mut self, id: &MixFindingId) -> Result<(), SessionError> {
        let key = self.unique_key(id)?;
        self.reject_split_by_key(&key)
    }

    pub fn reject_split_by_key(&mut self, key: &MixKey) -> Result<(), SessionError> {
        self.mix_finding(key)?;
        self.decide(key, MixDecision::Rejected);
        Ok(())
    }

    /// Otomatik bölmeyi geri alır; blok yeniden birleşir.
    pub fn undo_auto_split(&mut self, id: &MixFindingId) -> Result<(), SessionError> {
        let key = self.unique_key(id)?;
        self.undo_auto_split_by_key(&key)
    }

    pub fn undo_auto_split_by_key(&mut self, key: &MixKey) -> Result<(), SessionError> {
        let finding = self.mix_finding(key)?;
        let applied_auto = finding.level == MixLevel::Auto
            && !matches!(
                self.mix_decisions.get(key),
                Some(MixDecision::Undone | MixDecision::Rejected)
            );
        if !applied_auto {
            return Err(SessionError::NotAutoSplit(key.id.clone()));
        }
        self.decide(key, MixDecision::Undone);
        Ok(())
    }

    /// Eski (dosya adına bağlı) kimliği tek bir anahtara çözer. Reddedilmiş (gösterilmeyen)
    /// bulgular, gösterilen bir eşleşme varsa hesaba katılmaz.
    fn unique_key(&self, id: &MixFindingId) -> Result<MixKey, SessionError> {
        let matching: Vec<&MixKey> = self
            .mix
            .iter()
            .map(|(key, ..)| key)
            .filter(|key| &key.id == id)
            .collect();
        let shown: Vec<&MixKey> = matching
            .iter()
            .copied()
            .filter(|key| self.mix_decisions.get(*key) != Some(&MixDecision::Rejected))
            .collect();
        let candidates = if shown.is_empty() { matching } else { shown };
        let mut keys = candidates.into_iter();
        match (keys.next(), keys.next()) {
            (Some(key), None) => Ok(key.clone()),
            (None, _) => Err(SessionError::MixFindingNotFound(id.clone())),
            (Some(_), Some(_)) => Err(SessionError::MixFindingAmbiguous(id.clone())),
        }
    }

    fn mix_finding(&self, key: &MixKey) -> Result<&MixFinding, SessionError> {
        self.mix
            .iter()
            .find(|(candidate, ..)| candidate == key)
            .map(|(_, finding, _)| finding)
            .ok_or_else(|| SessionError::MixFindingNotFound(key.id.clone()))
    }

    fn decide(&mut self, key: &MixKey, decision: MixDecision) {
        if self.mix_decisions.insert(key.clone(), decision) != Some(decision) {
            // Blok indeksleri değişir; seçimler geçersizdir, manuel KJ'ler kalır (D9).
            self.picks.clear();
            self.recompute();
        }
    }

    /// Panel araması: sıra no, başlık ya da KJ metninde geçen satırlar (`normalize_search_text`).
    /// `only_missing` ise yalnız eksik satırlar.
    pub fn filter_rows(&self, query: &str, only_missing: bool) -> Vec<usize> {
        let query = normalize_search_text(query);
        self.rows()
            .into_iter()
            .enumerate()
            .filter(|(_, view)| !only_missing || view.quality == MatchQuality::Missing)
            .filter(|(_, view)| {
                if query.is_empty() {
                    return true;
                }
                let mut haystack = format!("{} {}", view.order, view.header);
                for (upper, lower) in &view.kj_preview {
                    haystack.push(' ');
                    haystack.push_str(upper);
                    haystack.push(' ');
                    haystack.push_str(lower);
                }
                normalize_search_text(&haystack).contains(&query)
            })
            .map(|(row, _)| row)
            .collect()
    }

    fn news_changed(&mut self) {
        // Blok indeksleri değiştiği için seçimler geçersizdir; manuel KJ'ler kalır (D9).
        self.picks.clear();
        // D20 kararları yalnız yüklü kalan dosyalar için korunur.
        let loaded: BTreeSet<NewsId> = self.news_ids.iter().copied().collect();
        self.mix_decisions
            .retain(|key, _| loaded.contains(&key.news));
        self.recompute();
    }

    fn recompute(&mut self) {
        let (output, no_slot, mix) = compute(
            &self.settings,
            &self.news,
            &self.news_ids,
            self.ranking.as_ref(),
            &self.manual,
            &self.picks,
            &self.mix_decisions,
        );
        self.output = output;
        self.no_slot = no_slot;
        self.mix = mix;
    }

    fn check_row(&self, row: usize) -> Result<(), SessionError> {
        if self.ranking.is_none() {
            return Err(SessionError::NoRanking);
        }
        let count = self.output.rows.len();
        if row >= count {
            return Err(SessionError::RowOutOfRange { row, count });
        }
        Ok(())
    }

    fn editable_row(&self, row: usize) -> Result<(), SessionError> {
        self.check_row(row)?;
        match self.output.rows[row].duplicate_of {
            Some(first_row) => Err(SessionError::DuplicateRow { row, first_row }),
            None => Ok(()),
        }
    }

    fn manual_key(&self, row: usize) -> ManualKey {
        manual_key(&self.output.rows[row].header, row)
    }

    /// Blok → onu kullanan satır.
    fn used_by(&self) -> BTreeMap<usize, usize> {
        self.output
            .rows
            .iter()
            .enumerate()
            .filter_map(|(row, report)| Some((report.matched.as_ref()?.item_index, row)))
            .collect()
    }

    fn row_view(&self, row: usize) -> RowView {
        let report = &self.output.rows[row];
        let quality = if self.picks.contains_key(&row) {
            MatchQuality::Manual
        } else {
            report.quality
        };
        let block_tokens: BTreeSet<String> = report
            .matched
            .as_ref()
            .map(|matched| &self.output.extract.blocks[matched.item_index])
            .into_iter()
            .flat_map(|block| [&block.headline, &block.match_headline])
            .flat_map(|title| tokenize_for_match(title))
            .collect();
        let header_tokens = report
            .header
            .split(is_js_whitespace)
            .filter(|word| !word.is_empty())
            .map(|word| {
                let shared = tokenize_for_match(word)
                    .iter()
                    .any(|token| block_tokens.contains(token));
                (word.to_owned(), shared)
            })
            .collect();
        let kj_preview = match &self.output.xml.rows[row] {
            RowOutput::Items(items) => items
                .iter()
                .map(|item| (item.upper().to_owned(), item.lower().to_owned()))
                .collect(),
            RowOutput::Missing { .. } | RowOutput::Duplicate { .. } => Vec::new(),
        };
        RowView {
            order: report.order.clone(),
            header: report.header.clone(),
            quality,
            matched_block: report.matched.as_ref().map(|matched| matched.item_index),
            header_tokens,
            kj_preview,
            duplicate_of: report.duplicate_of,
        }
    }
}

#[derive(PartialEq)]
struct ReloadRow {
    header: String,
    order: String,
    quality: MatchQuality,
    matched: Option<(NewsId, String)>,
    output: RowOutput,
}

fn mix_reload_key(key: &MixKey, finding: &MixFinding) -> (NewsId, String, String) {
    (
        key.news,
        normalize_headline_key(&finding.headline),
        normalize_headline_key(&finding.new_headline),
    )
}

fn manual_key(header: &str, row: usize) -> ManualKey {
    let key = normalize_headline_key(header);
    if key.is_empty() {
        ManualKey::Row(row)
    } else {
        ManualKey::Headline(key)
    }
}

fn check_ranking(name: &str, now: NaiveDateTime, settings: &SessionSettings) -> RankingCheck {
    let schedule = &settings.schedule;
    let today = now.date();
    let bulletins = day_bulletins(today, &schedule.week, &schedule.exceptions);
    let bulletin = recognize_bulletin(name, &bulletins);
    let date = recognize_date(name, FileKind::Ranking, today);
    check_ranking_file(&bulletin, &date, now, &schedule.week, &schedule.exceptions)
}

fn check_scheduled_ranking(
    name: &str,
    slot: &BulletinSlot,
    settings: &SessionSettings,
) -> RankingCheck {
    let mut check = check_ranking(name, slot.date.and_time(slot.bulletin.start), settings);
    check.slot_for_xml = Some(slot.clone());
    check
}

const NO_SLOT_TIME: &str = "00:00:00";

/// XML başlığı (D1): dosyadaki bülten, yoksa beklenen bülten, o da yoksa `00:00:00`.
/// İkinci değer `00:00:00` durumunu bildirir.
fn xml_header(settings: &SessionSettings, ranking: Option<&RankingFile>) -> (XmlHeader, bool) {
    let slot: Option<&BulletinSlot> = ranking.and_then(|ranking| {
        ranking
            .check
            .slot_for_xml
            .as_ref()
            .or(ranking.check.expected.as_ref())
    });
    let (date, time, no_slot) = match (slot, ranking) {
        (Some(slot), _) => (
            slot.date,
            slot.bulletin.start.format("%H:%M:%S").to_string(),
            false,
        ),
        (None, Some(ranking)) => (ranking.loaded_at.date(), NO_SLOT_TIME.to_owned(), true),
        (None, None) => (NaiveDate::default(), NO_SLOT_TIME.to_owned(), false),
    };
    let header = XmlHeader {
        id: settings.template_id.clone(),
        date: date.format("%Y-%m-%d").to_string(),
        type_: settings.type_.clone(),
        bulletin_time: time,
        tag_case: settings.tag_case,
    };
    (header, no_slot)
}

fn compute(
    settings: &SessionSettings,
    news: &[(String, Document)],
    news_ids: &[NewsId],
    ranking: Option<&RankingFile>,
    manual: &BTreeMap<ManualKey, Vec<(String, String)>>,
    picks: &BTreeMap<usize, usize>,
    mix_decisions: &BTreeMap<MixKey, MixDecision>,
) -> (BulletinOutput, bool, MixState) {
    let (orders, headers) =
        ranking.map_or_else(Default::default, |ranking| ranking_rows(&ranking.document));
    let extract = extract_many(news);
    let findings: Vec<(MixKey, MixFinding)> = detect_mixing(news, &extract, &headers)
        .into_iter()
        .filter(|finding| finding.level != MixLevel::None)
        .filter_map(|finding| {
            let doc_index = extract.layouts.get(finding.block_index)?.doc_index;
            let key = MixKey {
                news: *news_ids.get(doc_index)?,
                id: finding.id.clone(),
            };
            Some((key, finding))
        })
        .collect();
    let applied: Vec<(&MixKey, &MixFinding)> = findings
        .iter()
        .filter(|(key, finding)| match mix_decisions.get(key) {
            Some(decision) => *decision == MixDecision::Applied,
            None => finding.level == MixLevel::Auto,
        })
        .map(|(key, finding)| (key, finding))
        .collect();
    let applied_findings: Vec<&MixFinding> = applied.iter().map(|(_, finding)| *finding).collect();
    let (extract, placements) = apply_splits(extract, &applied_findings);
    let mix = findings
        .iter()
        .map(|(key, finding)| {
            let blocks = applied
                .iter()
                .position(|(applied, _)| *applied == key)
                .and_then(|index| placements[index]);
            (key.clone(), finding.clone(), blocks)
        })
        .collect();
    let candidates = match_candidates(&extract);
    let mut matches = resolve_matches_with_duplicates(&headers, &candidates);
    let picked_blocks: BTreeSet<usize> = picks.values().copied().collect();

    let mut manual_rows = Vec::with_capacity(headers.len());
    for (row, row_match) in matches.iter_mut().enumerate() {
        let items = row_match
            .duplicate_of
            .is_none()
            .then(|| manual.get(&manual_key(&headers[row], row)))
            .flatten()
            // Çiftler `assign_manual`'da doğrulandı; geçerlilik sıra numarasına bağlı değil.
            .and_then(|pairs| manual_items(&orders[row], pairs).ok());
        if items.is_some() {
            row_match.matched = None;
        } else if let Some(&block) = picks.get(&row) {
            let score = score_headline_item(&headers[row], &candidates[block]);
            let exact_match = candidates[block].is_exact(&headers[row]);
            row_match.matched = Some(Match {
                item_index: block,
                score,
                exact_match,
            });
        } else if row_match
            .matched
            .as_ref()
            .is_some_and(|matched| picked_blocks.contains(&matched.item_index))
        {
            row_match.matched = None;
        }
        manual_rows.push(items);
    }

    let (header, no_slot) = xml_header(settings, ranking);
    let output = assemble_bulletin(extract, orders, headers, matches, manual_rows, header);
    (output, no_slot, mix)
}
