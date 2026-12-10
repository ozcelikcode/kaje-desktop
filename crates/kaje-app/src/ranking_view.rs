use std::collections::{HashMap, HashSet};

use kaje_core::{
    ranking::MatchQuality,
    schedule::ScheduleWarning,
    session::{
        BlockView, MixFindingView, MixStatus, NewsId, RankingSession, RowView, SessionWarning,
        Summary,
    },
    text::normalize_search_text,
};
use slint::{ModelRc, VecModel};

use crate::{Banner, KjBlock, MixFinding, NewsFile, RankingRow, Suggestion, Token, state::Notice};

#[derive(Default, PartialEq, Eq)]
pub struct Filter {
    pub rows: String,
    pub only_missing: bool,
    pub blocks: String,
}

pub struct View {
    pub news: Vec<(String, String, String)>,
    pub ranking_name: String,
    pub ranking_status: &'static str,
    pub summary: Summary,
    pub summary_title: String,
    pub rows: Vec<(usize, RowView)>,
    pub blocks: Vec<BlockView>,
    pub filtered_blocks: Option<Vec<usize>>,
    pub banners: Vec<Notice>,
    findings: Vec<MixCard>,
    row_orders: Vec<String>,
}

struct MixCard {
    id: usize,
    block: usize,
    view: MixFindingView,
}

impl View {
    pub fn new(session: &RankingSession, filter: &Filter) -> Self {
        let warnings = session.warnings();
        let blocks = session.all_blocks();
        let ids = session.news_ids();
        let mut counts = HashMap::<NewsId, (usize, usize)>::new();
        for (block, layout) in blocks.iter().zip(&session.output().extract.layouts) {
            if let Some(id) = ids.get(layout.doc_index) {
                let (count, kj_count) = counts.entry(*id).or_default();
                *count += 1;
                *kj_count += block.kj_lines.len();
            }
        }
        let news_warnings: HashMap<_, _> = warnings
            .iter()
            .filter_map(|warning| match warning {
                SessionWarning::News { file, warning } => {
                    Some((file.as_str(), warning.to_string()))
                }
                _ => None,
            })
            .collect();
        let news = session
            .news_names()
            .into_iter()
            .zip(ids)
            .map(|(name, id)| {
                let (blocks, kj) = counts.get(id).copied().unwrap_or_default();
                (
                    name.to_owned(),
                    format!("{blocks} blok · {kj} KJ"),
                    news_warnings.get(name).cloned().unwrap_or_default(),
                )
            })
            .collect();
        let summary = session.summary();
        let ranking_name = session.ranking_name().unwrap_or_default().to_owned();
        let summary_title = if session.ranking_name().is_some() {
            format!(
                "{} / {} satır aktarıldı · {} KJ",
                summary.transferred, summary.rows, summary.kj_count
            )
        } else {
            String::new()
        };
        let selected_rows = if filter.rows.is_empty() && !filter.only_missing {
            (0..summary.rows).collect()
        } else {
            session.filter_rows(&filter.rows, filter.only_missing)
        };
        let row_orders = session
            .output()
            .rows
            .iter()
            .map(|row| row.order.clone())
            .collect();
        let rows = selected_rows
            .into_iter()
            .filter_map(|index| session.row(index).map(|row| (index, row)))
            .collect();
        let filtered_blocks = filter_blocks(&blocks, &filter.blocks);
        let findings = mix_cards(session.mix_findings(), blocks.len());
        let mut banners: Vec<_> = warnings.into_iter().map(warning_notice).collect();
        if summary.empty_alt > 0 {
            banners.push(Notice::info(format!(
                "{} boş ALT KJ kaydı XML çıktısına alınmadı.",
                summary.empty_alt
            )));
        }
        Self {
            news,
            ranking_name,
            ranking_status: ranking_status(session),
            summary,
            summary_title,
            rows,
            blocks,
            filtered_blocks,
            banners,
            findings,
            row_orders,
        }
    }

    pub fn news_model(&self) -> ModelRc<NewsFile> {
        model(
            self.news
                .iter()
                .map(|(name, detail, warning)| NewsFile {
                    name: name.into(),
                    detail: detail.into(),
                    warning: warning.into(),
                    dsf: kaje_core::extract::is_dsf_name(name),
                })
                .collect(),
        )
    }

    pub fn rows_model(&self) -> ModelRc<RankingRow> {
        model(
            self.rows
                .iter()
                .map(|(_, row)| RankingRow {
                    order: row.order.as_str().into(),
                    header: row.header.as_str().into(),
                    quality: quality_label(row.quality).into(),
                    tokens: model(
                        row.header_tokens
                            .iter()
                            .map(|(text, matched)| Token {
                                text: text.into(),
                                matched: *matched,
                            })
                            .collect(),
                    ),
                    block_index: row.matched_block.map_or(-1, slint_index),
                    note: row.duplicate_of.map_or_else(Default::default, |index| {
                        format!("{}. satırdaki başlığın tekrarı", self.order(index)).into()
                    }),
                })
                .collect(),
        )
    }

    pub fn blocks_model(&self, filtered: bool) -> ModelRc<KjBlock> {
        let to_block = |block: &BlockView| KjBlock {
            headline: block.headline.as_str().into(),
            // Arayüz DSF bloğunu `source == "DSF"` ile vurgular (port-notes §3.4).
            source: if kaje_core::extract::is_dsf_name(&block.source) {
                "DSF".into()
            } else {
                block.source.as_str().into()
            },
            kj_count: slint_index(block.kj_lines.len()),
            lines: model(block.kj_lines.iter().map(Into::into).collect()),
            used_by: self.used_by(block.used_by),
        };
        model(match (filtered, &self.filtered_blocks) {
            (true, Some(indices)) => indices
                .iter()
                .filter_map(|&index| self.blocks.get(index))
                .map(to_block)
                .collect(),
            _ => self.blocks.iter().map(to_block).collect(),
        })
    }

    pub fn suggestions_model(
        &self,
        suggestions: Vec<kaje_core::session::Suggestion>,
    ) -> ModelRc<Suggestion> {
        model(
            suggestions
                .into_iter()
                .map(|suggestion| Suggestion {
                    block_index: slint_index(suggestion.block_index),
                    headline: suggestion.headline.into(),
                    score_label: format!("%{:.0}", suggestion.score.clamp(0.0, 1.0) * 100.0).into(),
                    used_by: self.used_by(suggestion.used_by),
                })
                .collect(),
        )
    }

    pub fn findings_model(&self) -> ModelRc<MixFinding> {
        model(
            self.findings
                .iter()
                .map(|card| {
                    let finding = &card.view.finding;
                    MixFinding {
                        id: slint_index(card.id),
                        block_index: slint_index(card.block),
                        level: if card.view.status == MixStatus::AutoApplied {
                            "auto"
                        } else {
                            "suggest"
                        }
                        .into(),
                        title: "Bu blokta iki haber karışmış olabilir".into(),
                        detail: format!(
                            "{} · %{} güven · {} KJ",
                            finding.new_headline,
                            (finding.confidence * 100.0).round(),
                            finding.moved_kj_lines.len()
                        )
                        .into(),
                        reasons: model(finding.reasons.iter().map(Into::into).collect()),
                    }
                })
                .collect(),
        )
    }

    pub fn blocks_with_mix(&self) -> ModelRc<bool> {
        let mut flags = vec![false; self.blocks.len()];
        for card in &self.findings {
            flags[card.block] = true;
        }
        model(flags)
    }

    pub fn mix_suggestion_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|card| card.view.status != MixStatus::AutoApplied)
            .count()
    }

    fn order(&self, index: usize) -> &str {
        self.row_orders.get(index).map_or("", String::as_str)
    }

    fn used_by(&self, row: Option<usize>) -> slint::SharedString {
        row.map_or("", |index| self.order(index)).into()
    }
}

fn filter_blocks(blocks: &[BlockView], query: &str) -> Option<Vec<usize>> {
    let query = normalize_search_text(query);
    if query.is_empty() {
        return None;
    }
    Some(
        blocks
            .iter()
            .filter(|block| {
                normalize_search_text(&block.headline).contains(&query)
                    || block
                        .kj_lines
                        .iter()
                        .any(|line| normalize_search_text(line).contains(&query))
            })
            .map(|block| block.block_index)
            .collect(),
    )
}

fn mix_cards(findings: Vec<MixFindingView>, block_count: usize) -> Vec<MixCard> {
    let inserted: HashSet<_> = findings
        .iter()
        .filter_map(|view| view.blocks.map(|(_, new)| new))
        .collect();
    // Bir önerinin özgün blok indeksi, önceki otomatik ayrımlardan sonra değişebilir.
    let original: Vec<_> = (0..block_count)
        .filter(|index| !inserted.contains(index))
        .collect();
    findings
        .into_iter()
        .enumerate()
        .filter(|(_, view)| view.status != MixStatus::Applied)
        .filter_map(|(id, view)| {
            let block = *original.get(view.finding.block_index)?;
            Some(MixCard { id, block, view })
        })
        .collect()
}

fn warning_notice(warning: SessionWarning) -> Notice {
    let kind = match warning {
        SessionWarning::AutoSplit { .. }
        | SessionWarning::Ranking(ScheduleWarning::BulletinUnknown { .. }) => "info",
        _ => "warning",
    };
    Notice {
        kind,
        text: warning.to_string(),
    }
}

fn ranking_status(session: &RankingSession) -> &'static str {
    let Some(check) = session.ranking_check() else {
        return "";
    };
    match check.warnings.as_slice() {
        [] => "Uyumlu",
        [ScheduleWarning::WrongBulletin { .. }] => "Saat uyumsuz",
        [ScheduleWarning::WrongDate { .. }] => "Tarih uyumsuz",
        [ScheduleWarning::BulletinUnknown { .. }] => "Bülten tanınmadı",
        _ => "Uyarı",
    }
}

pub fn quality_label(quality: MatchQuality) -> &'static str {
    match quality {
        MatchQuality::Exact => "exact",
        MatchQuality::Review => "review",
        MatchQuality::Low => "low",
        MatchQuality::Missing => "missing",
        MatchQuality::Manual => "manual",
        MatchQuality::Duplicate => "duplicate",
    }
}

pub fn banner(notice: &Notice) -> Banner {
    Banner {
        kind: notice.kind.into(),
        text: notice.text.as_str().into(),
    }
}

pub fn model<T: Clone + 'static>(data: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(data))
}

pub fn slint_index(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}
