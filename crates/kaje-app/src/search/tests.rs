// Tek aralıklı dilimler bilerek kullanılıyor (vurgu aralığı listesi).
#![allow(clippy::single_range_in_vec_init)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use chrono::NaiveDate;
use kaje_core::{
    repo::{RepoRoot, RepoRootKind},
    search::{DocConverter, KjIndex, ScanReport},
};
use slint::Model;

use super::{
    QueryClock,
    engine::{CACHE_FILE, Engine, WordConverter, fnv1a},
    run_query,
    view::{self, CopyKind, copy_text, date_label, spans, thousands},
};

fn root(path: &Path, label: &str, kind: RepoRootKind) -> RepoRoot {
    RepoRoot {
        id: label.into(),
        label: label.into(),
        path: path.to_owned(),
        kind,
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn parts(spans: &[crate::TextSpan]) -> Vec<(String, bool)> {
    spans
        .iter()
        .map(|span| (span.text.to_string(), span.hit))
        .collect()
}

#[test]
fn late_result_of_old_query_is_dropped() {
    let clock = QueryClock::default();
    let index = KjIndex::new();
    let first = clock.next();
    // Kullanıcı ilk sorgunun sonucu gelmeden yazmaya devam etti.
    let second = clock.next();
    assert!(run_query(&index, &[], &clock, "şehit", first).is_none());
    assert!(run_query(&index, &[], &clock, "şehitler", second).is_some());
    // Sonuç hesaplandıktan sonra yeni düzenleme gelirse arayüz eskiyi uygulamaz.
    assert!(clock.is_current(second));
    let third = clock.next();
    assert!(!clock.is_current(second));
    assert!(clock.is_current(third));
}

#[test]
fn text_spans_use_char_ranges() {
    let text = "ŞEHİT İĞDIRLI ÖĞRETMEN";
    assert_eq!(
        parts(&spans(text, &[0..5])),
        vec![
            ("ŞEHİT".to_owned(), true),
            (" İĞDIRLI ÖĞRETMEN".to_owned(), false)
        ]
    );
    // bitişik + örtüşen aralıklar birleşir
    assert_eq!(
        parts(&spans(text, &[6..9, 9..13, 7..10])),
        vec![
            ("ŞEHİT ".to_owned(), false),
            ("İĞDIRLI".to_owned(), true),
            (" ÖĞRETMEN".to_owned(), false)
        ]
    );
    // boş ve taşan aralık
    assert_eq!(
        parts(&spans(text, &[3..3, 14..400])),
        vec![
            ("ŞEHİT İĞDIRLI ".to_owned(), false),
            ("ÖĞRETMEN".to_owned(), true)
        ]
    );
    assert!(spans("", &[0..3]).is_empty());
    // NFD: birleşik işaret ayrı char, aralığın içinde kalır
    let nfd = "S\u{327}EHI\u{307}T";
    assert_eq!(
        parts(&spans(nfd, &[0..2])),
        vec![
            ("S\u{327}".to_owned(), true),
            ("EHI\u{307}T".to_owned(), false)
        ]
    );
    let long = "ı".repeat(10_000);
    assert_eq!(spans(&long, &[0..10_000]).len(), 1);
}

#[test]
fn turkish_number_date_and_labels() {
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1_312), "1.312");
    assert_eq!(thousands(12_480), "12.480");
    assert_eq!(thousands(1_234_567), "1.234.567");
    let date = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
    assert_eq!(date_label(date(2, 4)), "04 Şubat 2026");
    assert_eq!(date_label(date(8, 31)), "31 Ağustos 2026");
    assert_eq!(date_label(date(12, 9)), "09 Aralık 2026");
    assert_eq!(
        view::progress_label(412, 1_312),
        "Taranıyor: 412 / 1.312 dosya"
    );
    assert_eq!(view::result_label(false, 38, 38), "38 sonuç");
    assert_eq!(view::result_label(false, 200, 200), "200 sonuç");
    assert_eq!(
        view::result_label(false, 200, 1_234),
        "1.234 sonuç, ilk 200 gösteriliyor"
    );
    assert_eq!(
        view::result_label(true, 12_480, 12_480),
        "Tüm KJ'ler (12.480)"
    );
    assert_eq!(view::result_label(true, 0, 0), "");
    assert_eq!(view::result_label(false, 0, 0), "");
    let at = date(2, 4).and_hms_opt(14, 32, 0).unwrap();
    assert_eq!(
        view::summary(12_480, 1_312, at, date(2, 4)),
        "12.480 KJ, 1.312 dosya. Son güncelleme 14:32"
    );
    assert_eq!(
        view::summary(1, 1, at, date(2, 5)),
        "1 KJ, 1 dosya. Son güncelleme 04 Şubat 2026 14:32"
    );
}

#[test]
fn copy_text_is_verbatim_and_lower_may_be_empty() {
    let upper = "İSTANBUL'DA i̇ı KAR  ";
    assert_eq!(
        copy_text(CopyKind::Upper, upper, "ALT"),
        Ok((upper.to_owned(), "ÜST KJ kopyalandı"))
    );
    assert_eq!(
        copy_text(CopyKind::Lower, upper, "ulaşım aksadı"),
        Ok(("ulaşım aksadı".to_owned(), "ALT KJ kopyalandı"))
    );
    assert_eq!(
        copy_text(CopyKind::Both, upper, "ALT"),
        Ok((format!("{upper}\nALT"), "KJ kopyalandı"))
    );
    assert_eq!(
        copy_text(CopyKind::Both, upper, ""),
        Ok((upper.to_owned(), "KJ kopyalandı"))
    );
    assert!(copy_text(CopyKind::Lower, upper, "").is_err());
    assert!(copy_text(CopyKind::Upper, "", "ALT").is_err());
    assert!(copy_text(CopyKind::Both, "", "").is_err());
}

#[test]
fn scan_warning_names_unreachable_root_and_skipped_files() {
    let local = root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local);
    let share = root(
        Path::new("/sunucu/paylasim"),
        "Ağ Deposu",
        RepoRootKind::Network,
    );
    let report = ScanReport {
        unreachable: vec!["Ağ Deposu (/sunucu/paylasim): bulunamadı".into()],
        skipped: vec![
            (PathBuf::from("/depo/a.docx"), "bozuk".into()),
            (
                PathBuf::from("/depo/b.doc"),
                "Word ile dönüştürülemedi".into(),
            ),
        ],
        ..ScanReport::default()
    };
    let (warning, skipped) = view::scan_warning(&[local.clone(), share.clone()], &report, &[]);
    assert_eq!(
        warning,
        "/sunucu/paylasim erişilemedi; yalnız yerel depo arandı. 2 dosya okunamadı."
    );
    assert_eq!(
        skipped,
        vec![
            "/depo/a.docx — bozuk",
            "/depo/b.doc — Word ile dönüştürülemedi"
        ]
    );
    let (warning, _) = view::scan_warning(&[share], &report, &[]);
    assert!(warning.starts_with("/sunucu/paylasim erişilemedi; önceki taramanın"));
    let clean = ScanReport::default();
    assert_eq!(view::scan_warning(&[local], &clean, &[]).0, "");
}

#[test]
fn source_folder_is_relative_to_root() {
    let roots = [
        root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local),
        root(Path::new("/depo/ağ"), "Ağ deposu", RepoRootKind::Network),
    ];
    assert_eq!(
        view::source_folder(
            Path::new("/depo/2026/ŞUBAT/04/a.docx"),
            "Yerel Depo",
            &roots
        ),
        "Yerel Depo › 2026/ŞUBAT/04"
    );
    assert_eq!(
        view::source_folder(Path::new("/depo/ağ/x/a.docx"), "Ağ deposu", &roots),
        "Ağ deposu › x"
    );
    assert_eq!(
        view::source_folder(Path::new("/depo/a.txt"), "Yerel Depo", &roots),
        "Yerel Depo"
    );
    assert_eq!(
        view::source_folder(Path::new("/başka/a.txt"), "Eski", &roots),
        "Eski › /başka"
    );
}

#[test]
fn word_converter_names_are_stable_and_follow_size_and_mtime() {
    assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    let converter = WordConverter {
        dir: PathBuf::from("/önbellek/doc-cache"),
    };
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_770_000_000);
    let src = Path::new("/depo/ŞUBAT.doc");
    let first = converter.target(src, 10, at);
    assert_eq!(first, converter.target(src, 10, at));
    assert_ne!(first, converter.target(src, 11, at));
    assert_ne!(
        first,
        converter.target(src, 10, at + Duration::from_secs(1))
    );
    assert_ne!(
        first,
        converter.target(Path::new("/depo/SUBAT.doc"), 10, at)
    );
    assert!(first.starts_with("/önbellek/doc-cache"));
    assert_eq!(first.extension().unwrap(), "docx");
}

#[test]
fn doc_conversion_is_reused_or_reported_in_turkish() {
    let temp = tempfile::tempdir().unwrap();
    let src = temp.path().join("eski.doc");
    fs::write(&src, b"KJ: ESKI - BELGE").unwrap();
    let converter = WordConverter {
        dir: temp.path().join("doc-cache"),
    };
    match converter.convert(&src) {
        // macOS textutil / Windows Word var: ikinci çağrı aynı dosyayı yeniden kullanır,
        // kaynak değişince eski dönüşüm silinir.
        Ok(first) => {
            let stamp = fs::metadata(&first).unwrap().modified().unwrap();
            assert_eq!(converter.convert(&src).unwrap(), first);
            assert_eq!(fs::metadata(&first).unwrap().modified().unwrap(), stamp);
            fs::write(&src, b"KJ: YENI - BELGE UZUN").unwrap();
            let second = converter.convert(&src).unwrap();
            assert_ne!(second, first);
            assert!(!first.exists());
            assert_eq!(fs::read_dir(&converter.dir).unwrap().count(), 1);
        }
        Err(error) => assert!(error.starts_with("Word ile dönüştürülemedi"), "{error}"),
    }
}

#[test]
fn scan_then_search_builds_result_model_and_cache_is_used_on_next_start() {
    let temp = tempfile::tempdir().unwrap();
    let depo = temp.path().join("depo");
    let cache = temp.path().join("önbellek");
    write(
        &depo.join("2026/ŞUBAT/04/bülten.txt"),
        "KJ: ŞEHİT AİLELERİNE ZİYARET - VALİ TAZİYE ETTİ\nKJ: GAZZE'DE ATEŞKES GÖRÜŞMESİ |\n",
    );
    write(
        &depo.join("eski.txt"),
        "KJ: İSTANBUL'DA KAR - ULAŞIM AKSADI\n",
    );
    write(&depo.join("bozuk.docx"), "zip değil");
    let roots = vec![root(&depo, "Yerel Depo", RepoRootKind::Local)];

    let mut engine = Engine::new(roots.clone(), Some(cache.clone()));
    let loaded = engine.load();
    assert!(loaded.index.is_empty());
    assert!(loaded.warning.is_none());
    let scanned = engine.scan(&|_| {}, &AtomicBool::new(false));
    assert_eq!(scanned.index.len(), 3);
    assert_eq!(scanned.report.skipped.len(), 1);
    assert!(cache.join(CACHE_FILE).is_file());
    let (warning, skipped) = view::scan_warning(&roots, &scanned.report, &scanned.warnings);
    assert_eq!(warning, "1 dosya okunamadı.");
    assert_eq!(skipped.len(), 1);

    let clock = QueryClock::default();
    let version = clock.next();
    let (rows, label) = run_query(&scanned.index, &roots, &clock, "sehit", version).unwrap();
    assert_eq!(label, "1 sonuç");
    let row = &rows[0];
    assert_eq!(row.upper, "ŞEHİT AİLELERİNE ZİYARET");
    assert_eq!(row.lower, "VALİ TAZİYE ETTİ");
    assert_eq!(row.source_name, "bülten.txt");
    assert_eq!(row.source_folder, "Yerel Depo › 2026/ŞUBAT/04");
    let item = row.item();
    assert!(item.has_lower);
    let upper: Vec<_> = item.upper_spans.iter().collect();
    assert_eq!(parts(&upper)[0], ("ŞEHİT".to_owned(), true));
    let (both, _) = copy_text(CopyKind::Both, &row.upper, &row.lower).unwrap();
    assert_eq!(both, "ŞEHİT AİLELERİNE ZİYARET\nVALİ TAZİYE ETTİ");

    let version = clock.next();
    let (rows, _) = run_query(&scanned.index, &roots, &clock, "gazze", version).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].item().has_lower);
    assert_eq!(
        copy_text(CopyKind::Both, &rows[0].upper, &rows[0].lower)
            .unwrap()
            .0,
        "GAZZE'DE ATEŞKES GÖRÜŞMESİ"
    );

    let version = clock.next();
    let (all, label) = run_query(&scanned.index, &roots, &clock, "  ", version).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(label, "Tüm KJ'ler (3)");

    // Yeni açılış: tarama yapılmadan önbellekten aranabilir.
    let mut next = Engine::new(roots.clone(), Some(cache));
    let loaded = next.load();
    assert_eq!(loaded.index.len(), 3);
    assert_eq!(loaded.files, 2);
    assert!(loaded.saved_at.is_some());
    let version = clock.next();
    let (rows, _) = run_query(&loaded.index, &roots, &clock, "istanbul kar", version).unwrap();
    assert_eq!(rows[0].upper, "İSTANBUL'DA KAR");
}

#[test]
fn corrupt_cache_warns_and_missing_cache_dir_still_scans() {
    let temp = tempfile::tempdir().unwrap();
    let depo = temp.path().join("depo");
    write(&depo.join("a.txt"), "KJ: IĞDIR - KAR\n");
    let cache = temp.path().join("önbellek");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join(CACHE_FILE), b"{bozuk").unwrap();
    let roots = vec![root(&depo, "Yerel Depo", RepoRootKind::Local)];
    let loaded = Engine::new(roots.clone(), Some(cache)).load();
    assert!(loaded.index.is_empty());
    assert!(loaded.warning.is_some());

    let mut engine = Engine::new(roots, None);
    assert!(engine.load().index.is_empty());
    let scanned = engine.scan(&|_| {}, &AtomicBool::new(false));
    assert_eq!(scanned.index.len(), 1);
    assert!(scanned.warnings.is_empty());
}

struct Headless(std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>);

impl slint::platform::Platform for Headless {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(Self(self.0.clone())))
    }
}

impl slint::platform::EventLoopProxy for Headless {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0
            .send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}

/// Gerçek bağlamayla (`bind_engine`) Arama sayfasını yazılım çizicisinde çizer.
/// Ayrı çalıştırılır (Slint platformu süreç başına bir kez kurulur):
/// `KAJE_026_CAPTURE_DIR=… cargo test -p kaje-app search_page_capture -- --ignored`
#[test]
#[ignore = "ekran görüntüsü için; KAJE_026_CAPTURE_DIR ile ayrı çalıştırın"]
fn search_page_capture() {
    use slint::{ComponentHandle, PhysicalSize};

    let out = PathBuf::from(std::env::var_os("KAJE_026_CAPTURE_DIR").unwrap());
    let temp = tempfile::tempdir().unwrap();
    let depo = temp.path().join("Haber Deposu");
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples/word");
    for item in fs::read_dir(samples).unwrap() {
        let path = item.unwrap().path();
        let target = depo
            .join("2026")
            .join("ŞUBAT")
            .join(path.file_name().unwrap());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(&path, target).unwrap();
    }
    let roots = vec![root(&depo, "Yerel Depo", RepoRootKind::Local)];
    let (sender, events) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
    slint::platform::set_platform(Box::new(Headless(sender))).unwrap();
    let window = crate::AppWindow::new().unwrap();
    let revealed = std::rc::Rc::new(std::cell::RefCell::new(None));
    let seen = revealed.clone();
    let _binding = super::bind_engine(
        &window,
        Engine::new(roots, Some(temp.path().join("önbellek"))),
        0,
        move |_, path| *seen.borrow_mut() = Some(path),
    )
    .unwrap();
    window.set_current_page(1);
    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1440, 900));
    let pump = |ready: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while !ready() {
            assert!(std::time::Instant::now() < deadline, "zaman aşımı");
            slint::platform::update_timers_and_animations();
            if let Ok(event) = events.recv_timeout(Duration::from_millis(20)) {
                event();
            }
        }
    };
    pump(&|| !window.get_indexing() && !window.get_index_summary().is_empty());
    let snap = |name: &str| {
        let frame = window.window().take_snapshot().unwrap();
        let mut image = image::RgbImage::new(frame.width(), frame.height());
        for (pixel, source) in image.pixels_mut().zip(frame.as_slice()) {
            *pixel = image::Rgb([source.r, source.g, source.b]);
        }
        image.save(out.join(name)).unwrap();
    };
    for query in ["sehit", "gazze"] {
        window.set_query(query.into());
        window.invoke_query_edited(query.into());
        pump(&|| {
            !window.get_result_label().is_empty()
                || (window.get_results().row_count() == 0
                    && window.get_index_summary().contains("KJ"))
        });
        // debounce + arka plan arama
        let start = std::time::Instant::now();
        pump(&|| start.elapsed() > Duration::from_millis(400));
        eprintln!(
            "{query}: {} | {} | {}",
            window.get_result_label(),
            window.get_index_summary(),
            window.get_index_warning()
        );
        snap(&format!("search-{query}.png"));
    }
    window.invoke_copy_both(0);
    eprintln!("toast: {}", window.get_toast());
    snap("search-toast.png");
    window.invoke_open_source(0);
    eprintln!("reveal: {:?}", revealed.borrow());
}

#[test]
fn source_summary_and_scan_detail_texts() {
    let local = root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local);
    let share = root(
        Path::new("/sunucu/paylasim"),
        "Ağ deposu",
        RepoRootKind::Network,
    );
    let roots = [local.clone(), share.clone()];
    assert_eq!(
        view::source_summary(&roots, &[]),
        "Kaynak: Yerel Depo (/depo), Ağ deposu (/sunucu/paylasim)"
    );
    let report = ScanReport {
        unreachable: vec!["Ağ deposu (/sunucu/paylasim): bulunamadı".into()],
        found_files: 12,
        files_without_kj: 12,
        ..ScanReport::default()
    };
    let unreachable = view::unreachable_roots(&roots, &report);
    assert_eq!(
        view::source_summary(&roots, &unreachable),
        "Kaynak: Yerel Depo (/depo), Ağ deposu (/sunucu/paylasim) (erişilemedi)"
    );
    assert_eq!(
        view::source_summary(&[], &[]),
        "Kaynak: depo kökü tanımlı değil"
    );

    assert_eq!(
        view::scan_detail(&roots, &report, true),
        "12 dosya tarandı, hiçbirinde KJ bulunamadı."
    );
    assert_eq!(view::scan_detail(&roots, &report, false), "");
    let none = ScanReport::default();
    assert_eq!(
        view::scan_detail(&roots, &none, true),
        "Depo köklerinde .docx, .txt veya .doc dosyası bulunamadı."
    );
    let lost = ScanReport {
        unreachable: vec![
            "Yerel Depo (/depo): yok".into(),
            "Ağ deposu (/sunucu/paylasim): yok".into(),
        ],
        ..ScanReport::default()
    };
    assert_eq!(
        view::scan_detail(&roots, &lost, true),
        "Depo köklerine erişilemedi; dosya taranamadı."
    );
    let thousands_report = ScanReport {
        found_files: 1_312,
        ..ScanReport::default()
    };
    assert_eq!(
        view::scan_detail(&[local], &thousands_report, true),
        "1.312 dosya tarandı, hiçbirinde KJ bulunamadı."
    );
}

/// Eşit zamanlı olmayan `count` dosyalı indeks; her dosyada `per_file` KJ.
fn big_index(count: usize, per_file: usize) -> KjIndex {
    use kaje_core::search::{KjEntry, SourceFile};
    let mut index = KjIndex::new();
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for file in 0..count {
        index.add_file(
            SourceFile {
                path: PathBuf::from(format!("/depo/{file:05}.docx")),
                modified: start + Duration::from_secs(file as u64 * 60),
                size: 1,
                root_label: "Yerel Depo".into(),
            },
            (0..per_file).map(|paragraph| KjEntry {
                upper: format!("ŞEHİT {file} İĞDIR {paragraph}"),
                lower: format!("ALT {paragraph}"),
                heading: None,
                paragraph,
            }),
        );
    }
    index
}

#[test]
fn empty_query_lists_every_kj_newest_first_through_a_lazy_model() {
    let index = big_index(1_248, 10);
    let roots = [root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local)];
    let clock = QueryClock::default();
    let (rows, label) = run_query(&index, &roots, &clock, "", clock.next()).unwrap();
    assert_eq!(rows.len(), 12_480);
    assert_eq!(label, "Tüm KJ'ler (12.480)");
    // Yeni → eski; aynı dosyada paragraf sırası.
    assert_eq!(rows[0].source_name, "01247.docx");
    assert_eq!(rows[0].upper, "ŞEHİT 1247 İĞDIR 0");
    assert_eq!(rows[9].upper, "ŞEHİT 1247 İĞDIR 9");
    assert_eq!(rows[12_479].source_name, "00000.docx");

    let model = view::HitModel::new(rows.clone());
    assert_eq!(model.row_count(), 12_480);
    let last = model.row_data(12_479).unwrap();
    assert_eq!(last.source_name, "00000.docx");
    assert!(model.row_data(12_480).is_none());

    let (rows, label) = run_query(&index, &roots, &clock, "ığdır", clock.next()).unwrap();
    assert_eq!(rows.len(), super::RESULT_LIMIT);
    assert_eq!(label, "12.480 sonuç, ilk 200 gösteriliyor");
    let (rows, label) = run_query(&index, &roots, &clock, "şehit 1247 ", clock.next()).unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(label, "10 sonuç");
}

/// Tüm KJ listesinin hazırlanma süresi (release'te ölçmek için):
/// `cargo test --release -p kaje-app full_list_timing -- --ignored --nocapture`
#[test]
#[ignore = "performans ölçümü"]
fn full_list_timing() {
    use std::time::Instant;

    let roots = [root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local)];
    for (files, per_file) in [(1_248, 10), (5_000, 10)] {
        let index = big_index(files, per_file);
        let clock = QueryClock::default();
        let started = Instant::now();
        let (rows, _) = run_query(&index, &roots, &clock, "", clock.next()).unwrap();
        let query = started.elapsed();
        let started = Instant::now();
        let model = view::HitModel::new(rows.clone());
        let visible: Vec<_> = (0..30).filter_map(|row| model.row_data(row)).collect();
        let model_time = started.elapsed();
        let started = Instant::now();
        let eager: Vec<_> = rows.iter().map(view::HitRow::item).collect();
        let eager_time = started.elapsed();
        eprintln!(
            "{} KJ: arka plan sorgusu {query:?}; tembel model + 30 görünür satır {model_time:?} ({}); tüm satırları baştan kurmak {eager_time:?} ({})",
            rows.len(),
            visible.len(),
            eager.len()
        );
    }
}

/// Gerçek pencerede 12.480 satırlık tüm KJ listesinin uygulanma, ilk çizim ve
/// kaydırma süresi. Ayrı çalıştırılır:
/// `cargo test --release -p kaje-app full_list_ui_timing -- --ignored --nocapture`
#[test]
#[ignore = "performans ölçümü; ayrı süreçte çalıştırın"]
fn full_list_ui_timing() {
    use slint::{ComponentHandle, PhysicalSize};
    use std::time::Instant;

    let (sender, _events) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
    slint::platform::set_platform(Box::new(Headless(sender))).unwrap();
    let window = crate::AppWindow::new().unwrap();
    window.set_current_page(1);
    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1280, 720));
    window.window().take_snapshot().unwrap();

    let roots = [root(Path::new("/depo"), "Yerel Depo", RepoRootKind::Local)];
    let index = big_index(1_248, 10);
    let clock = QueryClock::default();
    let version = clock.next();
    let started = Instant::now();
    let (rows, label) = run_query(&index, &roots, &clock, "", version).unwrap();
    let query = started.elapsed();
    let store = super::Rows::default();
    let started = Instant::now();
    assert!(super::apply_results(
        &window, &store, &clock, version, rows, label
    ));
    let apply = started.elapsed();
    let started = Instant::now();
    window.window().take_snapshot().unwrap();
    let first = started.elapsed();
    assert_eq!(window.get_result_label(), "Tüm KJ'ler (12.480)");
    let mut scroll = Duration::ZERO;
    for row in [100, 2_000, 6_000, 12_470] {
        window.set_selected_index(row);
        let started = Instant::now();
        window.window().take_snapshot().unwrap();
        scroll += started.elapsed();
    }
    eprintln!(
        "12.480 KJ arayüz: arka plan sorgusu {query:?}; modeli uygulama (UI iş parçacığı) {apply:?}; ilk çizim {first:?}; 4 seçim değişikliği + çizim toplam {scroll:?}"
    );
}

/// 034: Ağ kökü saniyelerce yanıt vermezken (Windows'ta UNC `metadata`) sayfa
/// açılışı geri çağrısı beklemez, taramalar üst üste yığılmaz ve son tarama
/// 30 sn'den yeniyse sayfa açılışı tarama istemez. Pencere gerekmez.
#[test]
fn page_open_returns_fast_and_does_not_pile_up_scans_while_root_is_slow() {
    use super::{PAGE_OPEN_MIN_INTERVAL, PageScan, ScanJob, ScanRequests, next_batch};
    use std::{sync::mpsc, thread, time::Instant};

    const BUDGET: Duration = Duration::from_millis(50);
    let (jobs, job_rx) = mpsc::channel();
    let requests = ScanRequests::new(jobs);
    let (started_tx, started) = mpsc::channel::<usize>();
    let (unblock, unblock_rx) = mpsc::channel::<()>();
    let worker_requests = requests.clone();
    // Gerçek işçinin kuyruk mantığı (`next_batch` + `finished`); tarama yerine
    // yavaş kök: işçi, test izin verene kadar G/Ç'de takılı kalır.
    let worker = thread::spawn(move || {
        let mut batches = Vec::new();
        while let Some((job, merged)) = next_batch(&job_rx) {
            if matches!(job, ScanJob::Stop) {
                break;
            }
            started_tx.send(merged).unwrap();
            unblock_rx.recv().unwrap();
            worker_requests.finished(merged);
            batches.push(merged);
        }
        batches
    });
    let timed = |requests: &ScanRequests| {
        let at = Instant::now();
        let outcome = requests.page_opened();
        (outcome, at.elapsed())
    };

    let (first, took) = timed(&requests);
    assert_eq!(first, PageScan::Queued);
    assert!(took < BUDGET, "ilk açılış {took:?}");
    assert_eq!(started.recv_timeout(Duration::from_secs(5)).unwrap(), 1);

    // Tarama yavaş kökte takılıyken kullanıcı sayfalar arasında hızla gidip gelir;
    // bu sırada Depo'dan beş dosya değişikliği bildirimi gelir.
    let mut slowest = Duration::ZERO;
    for round in 0..500 {
        let (outcome, took) = timed(&requests);
        assert_eq!(outcome, PageScan::Pending, "tur {round}");
        slowest = slowest.max(took);
        if round % 100 == 0 {
            assert!(requests.send(ScanJob::Scan));
        }
    }
    eprintln!("034 yavaş kök: 500 sayfa açılışı, en yavaş {slowest:?}");
    assert!(slowest < BUDGET, "en yavaş sayfa açılışı {slowest:?}");
    assert_eq!(requests.in_flight(), 6);

    // Takılan tarama biter; biriken beş istek tek taramada birleşir.
    unblock.send(()).unwrap();
    assert_eq!(started.recv_timeout(Duration::from_secs(5)).unwrap(), 5);
    assert_eq!(timed(&requests).0, PageScan::Pending);
    unblock.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while requests.in_flight() != 0 {
        assert!(Instant::now() < deadline, "tarama bitmedi");
        thread::yield_now();
    }

    // Son tarama az önce bitti: 30 sn dolmadan sayfa açılışı tarama istemez.
    assert_eq!(PAGE_OPEN_MIN_INTERVAL, Duration::from_secs(30));
    assert_eq!(timed(&requests).0, PageScan::Recent);
    assert_eq!(requests.in_flight(), 0);
    assert!(started.recv_timeout(Duration::from_millis(50)).is_err());

    // Süre dolunca (testte 0) yeniden artımlı tarama.
    requests.set_page_open_interval(Duration::ZERO);
    assert_eq!(timed(&requests).0, PageScan::Queued);
    assert_eq!(started.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
    unblock.send(()).unwrap();

    assert!(requests.jobs.send(ScanJob::Stop).is_ok());
    assert_eq!(worker.join().unwrap(), vec![1, 5, 1]);
}

/// 034: `Reload` kuyrukta sonraki `Scan`'leri kapsar; `Stop` her şeyi keser.
#[test]
fn queued_scan_requests_merge_into_one_batch() {
    use super::{ScanJob, next_batch};
    use std::sync::{Arc, mpsc};

    let (jobs, rx) = mpsc::channel();
    for job in [
        ScanJob::Scan,
        ScanJob::Scan,
        ScanJob::Reload {
            revision: 3,
            roots: Arc::default(),
        },
        ScanJob::Scan,
    ] {
        jobs.send(job).unwrap();
    }
    let (job, merged) = next_batch(&rx).unwrap();
    assert!(matches!(job, ScanJob::Reload { revision: 3, .. }));
    assert_eq!(merged, 4);

    jobs.send(ScanJob::Scan).unwrap();
    jobs.send(ScanJob::Stop).unwrap();
    jobs.send(ScanJob::Scan).unwrap();
    assert!(matches!(next_batch(&rx), Some((ScanJob::Stop, 1))));
    drop(jobs);
    assert!(matches!(next_batch(&rx), Some((ScanJob::Scan, 1))));
    assert!(next_batch(&rx).is_none());
}
