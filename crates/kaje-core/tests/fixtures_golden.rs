mod common;

use std::{
    collections::BTreeSet,
    error::Error,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use common::{crate_dir, golden_dir, paths};
use kaje_core::{
    docx::{Document, ParagraphKind, read_docx_file},
    extract::{EmptyAltReason, ExtractResult, extract_many},
    ranking::{
        Match, MatchCandidate, MatchQuality, RowMatch, build_display_rows, extract_lines,
        resolve_matches_with_duplicates, score_headline_item,
    },
    text::split_kj,
};
use serde_json::{Value, json};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct Fixture {
    golden: Value,
    news: Vec<(String, Document)>,
    ranking: Option<(String, Document)>,
}

fn fixtures_dir() -> PathBuf {
    crate_dir().join("tests/fixtures")
}

fn invalid_fixture(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn read_fixture_docx(name: &Value) -> TestResult<(String, Document)> {
    let name = name
        .as_str()
        .ok_or_else(|| invalid_fixture("Fixture dosya adı eksik"))?;
    let path = Path::new(name);
    if path.file_name().is_none_or(|part| part != name)
        || path.extension().is_none_or(|extension| extension != "docx")
    {
        return Err(invalid_fixture("Geçersiz fixture dosya adı").into());
    }
    Ok((name.to_owned(), read_docx_file(&fixtures_dir().join(path))?))
}

impl Fixture {
    fn read(path: &Path) -> TestResult<Self> {
        const MAX_GOLDEN_BYTES: u64 = 1024 * 1024;
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_GOLDEN_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_GOLDEN_BYTES {
            return Err(invalid_fixture("Fixture golden 1 MiB sınırını aşıyor").into());
        }
        let golden: Value = serde_json::from_slice(&bytes)?;
        assert_eq!(golden["error"], Value::Null, "{}", path.display());
        assert_eq!(golden["harness"]["network_calls"], 0, "{}", path.display());
        let news = golden["news_files"]
            .as_array()
            .filter(|files| !files.is_empty())
            .ok_or_else(|| invalid_fixture("Fixture haber dosyaları eksik"))?
            .iter()
            .map(read_fixture_docx)
            .collect::<TestResult<_>>()?;
        let ranking = golden
            .get("ranking_file")
            .filter(|file| !file.is_null())
            .map(read_fixture_docx)
            .transpose()?;
        Ok(Self {
            golden,
            news,
            ranking,
        })
    }

    fn named(file: &str) -> TestResult<Self> {
        Self::read(&golden_dir().join("fixtures").join(file))
    }

    fn extract(&self) -> ExtractResult {
        extract_many(&self.news)
    }
}

fn mammoth_lines<'a>(docs: impl IntoIterator<Item = &'a (String, Document)>) -> Value {
    docs.into_iter()
        .flat_map(|(_, doc)| &doc.paragraphs)
        .map(|paragraph| {
            let tag = match paragraph.kind {
                ParagraphKind::Heading(level) => format!("h{level}"),
                ParagraphKind::ListItem { .. } => "li".into(),
                ParagraphKind::Normal | ParagraphKind::TableCell => "p".into(),
            };
            json!({
                "tag": tag,
                "text": paragraph.text,
                "has_strong": paragraph.has_bold_run,
            })
        })
        .collect()
}

fn assert_extract(actual: &ExtractResult, expected: &Value, label: &str) {
    let blocks: Value = actual
        .blocks
        .iter()
        .map(|block| {
            json!({
                "headline": block.headline,
                "matchHeadline": block.match_headline,
                "kjBlock": block.kj_lines,
                "source": block.source,
            })
        })
        .collect();
    let warnings: Value = actual
        .empty_kj_warnings
        .iter()
        .map(|warning| {
            json!({
                "headline": warning.headline.as_deref().unwrap_or("Başlık bulunamadı"),
                "kjText": warning.kj_text,
                "source": warning.source,
            })
        })
        .collect();
    assert_eq!(blocks, expected["blocks"], "{label} blokları");
    assert_eq!(warnings, expected["empty_kj_warnings"], "{label} uyarıları");
    assert_eq!(
        json!(actual.empty_alt_indices),
        expected["empty_alt_indices"],
        "{label} boş ALT_KJ blokları"
    );
}

fn assert_ranking_input(doc: &Document, golden: &Value, label: &str) -> Vec<String> {
    let raw = extract_lines(doc);
    let panel = &golden["panel3"];
    assert_eq!(json!(raw), panel["raw_lines"], "{label} ham satırlar");

    let rows = build_display_rows(&raw);
    let display_rows: Value = rows
        .iter()
        .map(|row| match (&row.text, row.news_index) {
            (Some(text), Some(index)) => json!({
                "order": row.order,
                "isTransition": row.is_transition(),
                "text": text,
                "newsIndex": index,
            }),
            (None, None) => json!({"order": row.order, "isTransition": row.is_transition()}),
            _ => panic!("{label}: geçersiz sıralama satırı {row:?}"),
        })
        .collect();
    assert_eq!(display_rows, panel["display_rows"], "{label} görünümü");
    let (orders, headers): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .filter_map(|row| row.text.map(|text| (row.order, text)))
        .unzip();
    assert_eq!(json!(orders), panel["orders"], "{label} sıra numaraları");
    assert_eq!(json!(headers), panel["news_lines"], "{label} başlıkları");
    headers
}

fn candidates(extract: &ExtractResult) -> Vec<MatchCandidate> {
    extract
        .blocks
        .iter()
        .map(|block| MatchCandidate {
            headline: block.headline.clone(),
            match_headline: block.match_headline.clone(),
            // D23: bütün ÜST KJ'ler de tam eşleşme adayıdır; golden sonuçları değişmez.
            kj_uppers: block
                .kj_lines
                .iter()
                .map(|line| split_kj(line).0)
                .filter(|upper| !upper.is_empty())
                .collect(),
        })
        .collect()
}

fn assert_matches(
    headers: &[String],
    extract: &ExtractResult,
    golden: &Value,
    label: &str,
) -> TestResult {
    let rows = resolve_matches_with_duplicates(headers, &candidates(extract));
    let expected = golden["matches"]
        .as_array()
        .ok_or_else(|| invalid_fixture("Golden eşleşme dizisi eksik"))?;
    assert_eq!(rows.len(), expected.len(), "{label} eşleşme sayısı");
    for (index, (row, expected)) in rows.iter().zip(expected).enumerate() {
        assert_eq!(row.duplicate_of, None, "{label} satır {index}");
        let has_kj = match &row.matched {
            Some(matched) => {
                assert_eq!(
                    json!(matched.item_index),
                    expected["itemIndex"],
                    "{label} satır {index}"
                );
                assert_eq!(
                    json!(matched.exact_match),
                    expected["exactMatch"],
                    "{label} satır {index}"
                );
                let score = expected["score"]
                    .as_f64()
                    .ok_or_else(|| invalid_fixture("Golden eşleşme skoru eksik"))?;
                assert_eq!(
                    matched.score.to_bits(),
                    score.to_bits(),
                    "{label} satır {index}"
                );
                assert_eq!(expected["reused"], false, "{label} satır {index}");
                extract
                    .blocks
                    .get(matched.item_index)
                    .is_some_and(|block| !block.kj_lines.is_empty())
            }
            None => {
                assert_eq!(expected, &Value::Null, "{label} satır {index}");
                false
            }
        };
        let status = match row.quality(has_kj, false) {
            MatchQuality::Exact => "success",
            MatchQuality::Review => "warning",
            MatchQuality::Low => "low",
            MatchQuality::Missing => "error",
            other => panic!("{label} satır {index}: beklenmeyen sınıf {other:?}"),
        };
        assert_eq!(
            golden["verification"]["rows"][index]["status"], status,
            "{label} satır {index}"
        );
    }
    Ok(())
}

#[test]
fn sentetik_belgeler_legacy_golden_ile_eslesir() -> TestResult {
    let goldens = paths(&golden_dir().join("fixtures"), "json");
    assert!(goldens.len() >= 12, "En az 12 sentetik golden bekleniyor");
    let mut covered = BTreeSet::new();
    for path in goldens {
        let fixture = Fixture::read(&path)?;
        let label = path.display().to_string();
        let golden = &fixture.golden;
        let news = &fixture.news;
        let nfd = path.ends_with("nfd-baslik.json");
        let multi = news.len() > 1;
        assert_eq!(
            mammoth_lines(news),
            golden["mammoth_lines"],
            "{label} haber paragrafları"
        );
        let extract = fixture.extract();
        if !multi && !nfd {
            assert_extract(&extract, golden, &label);
        }
        covered.extend(news.iter().map(|(name, _)| fixtures_dir().join(name)));
        if let Some((name, doc)) = &fixture.ranking {
            covered.insert(fixtures_dir().join(name));
            assert_eq!(
                mammoth_lines(&fixture.ranking),
                golden["ranking_mammoth_lines"],
                "{label} sıralama paragrafları"
            );
            let headers = assert_ranking_input(doc, golden, &label);
            if !multi && !nfd && !path.ends_with("tekrar-baslik.json") {
                assert_matches(&headers, &extract, golden, &label)?;
            }
        }
        println!(
            "{}: {} haber dosyası, {} blok",
            path.file_name().unwrap_or_default().to_string_lossy(),
            news.len(),
            extract.blocks.len()
        );
    }
    assert_eq!(
        covered,
        paths(&fixtures_dir(), "docx").into_iter().collect()
    );
    Ok(())
}

#[test]
#[allow(non_snake_case)]
fn degisiklik_D5_secim_sirasi_eslesmeyi_belirler() -> TestResult {
    let mut fixture = Fixture::named("coklu-dosya.json")?;
    let golden = &fixture.golden;
    let expected = &golden["d5_selection_order"];
    let (_, ranking) = fixture
        .ranking
        .as_ref()
        .ok_or_else(|| invalid_fixture("D5 sıralama belgesi eksik"))?;
    let headers = assert_ranking_input(ranking, golden, "D5");
    let selection = fixture.extract();
    assert_extract(&selection, expected, "D5 seçim sırası");
    assert_matches(&headers, &selection, expected, "D5 seçim sırası")?;

    fixture.news.reverse();
    let reversed = fixture.extract();
    assert_extract(&reversed, golden, "D5 legacy bitiş sırası");
    assert_matches(&headers, &reversed, golden, "D5 legacy bitiş sırası")?;
    assert_eq!(golden["xml"]["items"][0]["alt"], "İKİNCİ DOSYA");
    assert_eq!(expected["xml"]["items"][0]["alt"], "İLK DOSYA");
    assert_eq!(
        selection.blocks.first().map(|block| block.source.as_str()),
        Some("coklu-dosya.haber-1.docx")
    );
    Ok(())
}

#[test]
#[allow(non_snake_case)]
fn degisiklik_D8_bos_alt_kj_nedenleri_birlikte_raporlanir() -> TestResult {
    use EmptyAltReason::{EmptyAfterPipe, NoSeparator, TrailingDash};

    let fixture = Fixture::named("bos-kj.json")?;
    let result = fixture.extract();
    let empty_alt: Vec<_> = result
        .empty_alt_kj
        .iter()
        .map(|entry| {
            assert_eq!(entry.source, "bos-kj.haber.docx");
            assert_eq!(entry.headline.as_deref(), Some("ŞEHİRDE YENİ ULAŞIM PLANI"));
            (entry.kj_line.as_str(), entry.block_index, entry.reason)
        })
        .collect();
    assert_eq!(
        empty_alt,
        [
            ("ASCII TİRE -", None, TrailingDash),
            ("ORTA TİRE –", None, TrailingDash),
            ("UZUN TİRE —", None, TrailingDash),
            ("DİKEY ÇİZGİ |", Some(0), EmptyAfterPipe),
            ("AYRAÇSIZ ALT BAŞLIK", Some(0), NoSeparator),
        ]
    );
    assert_eq!(
        fixture.golden["xml"]["items"],
        json!([
            {"row": 0, "no": "1", "üst": "ULAŞIM PLANI", "alt": "YENİ GÜZERGÂH"}
        ])
    );
    Ok(())
}

#[test]
#[allow(non_snake_case)]
fn degisiklik_D16_ikinci_satir_bloku_tekrar_kullanmaz() -> TestResult {
    let fixture = Fixture::named("tekrar-baslik.json")?;
    let golden = &fixture.golden;
    assert_eq!(golden["matches"][0]["reused"], false);
    assert_eq!(golden["matches"][1]["reused"], true);
    assert_eq!(golden["matches"][1]["itemIndex"], 0);
    assert_eq!(golden["xml"]["items"][0]["no"], "1");
    assert_eq!(golden["xml"]["items"][1]["no"], "2");
    let (_, ranking) = fixture
        .ranking
        .as_ref()
        .ok_or_else(|| invalid_fixture("D16 sıralama belgesi eksik"))?;
    let headers = assert_ranking_input(ranking, golden, "D16");
    let rows = resolve_matches_with_duplicates(&headers, &candidates(&fixture.extract()));
    assert_eq!(
        rows,
        [
            RowMatch {
                matched: Some(Match {
                    item_index: 0,
                    score: 1.0,
                    exact_match: true
                }),
                duplicate_of: None,
            },
            RowMatch {
                matched: None,
                duplicate_of: Some(0)
            },
        ]
    );
    assert_eq!(rows[1].quality(false, false), MatchQuality::Duplicate);
    Ok(())
}

#[test]
#[allow(non_snake_case)]
fn degisiklik_D_NFC_ayrik_turkce_harflerle_tam_eslesir() -> TestResult {
    let fixture = Fixture::named("nfd-baslik.json")?;
    let golden = &fixture.golden;
    assert_eq!(
        golden["blocks"][0]["headline"],
        "S\u{327}EHI\u{307}RDE YENİ ULAŞIM PLANI"
    );
    assert_eq!(golden["matches"][0]["exactMatch"], false);
    assert_eq!(golden["matches"][0]["score"], 0.6);
    let result = fixture.extract();
    assert_eq!(result.blocks.len(), 1);
    let block = &result.blocks[0];
    assert_eq!(block.headline, "ŞEHİRDE YENİ ULAŞIM PLANI");
    assert_eq!(block.match_headline, "ÖNLEM");
    assert_eq!(block.kj_lines, ["ÖNLEM - ULAŞIMDA DEĞİŞİKLİK"]);
    let (_, ranking) = fixture
        .ranking
        .as_ref()
        .ok_or_else(|| invalid_fixture("NFC sıralama belgesi eksik"))?;
    let rows = resolve_matches_with_duplicates(&extract_lines(ranking), &candidates(&result));
    assert_eq!(
        rows,
        [RowMatch {
            matched: Some(Match {
                item_index: 0,
                score: 1.0,
                exact_match: true
            }),
            duplicate_of: None,
        }]
    );
    Ok(())
}

#[test]
fn esit_skorlu_iki_adaydan_ilk_blok_secilir() -> TestResult {
    let fixture = Fixture::named("esit-skor.json")?;
    let candidates = candidates(&fixture.extract());
    let (_, ranking) = fixture
        .ranking
        .as_ref()
        .ok_or_else(|| invalid_fixture("Eşit skor sıralama belgesi eksik"))?;
    let headers = extract_lines(ranking);
    assert_eq!(headers, ["YAĞMUR UYARISI"]);
    let scores: Vec<_> = candidates
        .iter()
        .map(|candidate| score_headline_item(&headers[0], candidate))
        .collect();
    assert_eq!(scores, [1.0 / 3.0, 1.0 / 3.0]);
    assert_eq!(fixture.golden["matches"][0]["itemIndex"], 0);
    Ok(())
}
