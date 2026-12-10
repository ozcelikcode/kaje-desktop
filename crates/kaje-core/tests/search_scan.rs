//! KJ Arama taraması: önbellek, gizleme kuralları, `.doc`, iptal ve ilerleme.

mod common;

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use kaje_core::{
    repo::{RepoRoot, RepoRootKind},
    search::{DocConverter, IndexCache, KjIndex, ScanOptions, ScanProgress, ScanReport, scan},
};

fn root(path: &Path, label: &str) -> RepoRoot {
    RepoRoot {
        id: label.into(),
        label: label.into(),
        path: path.to_owned(),
        kind: RepoRootKind::Local,
    }
}

fn sample_docx() -> PathBuf {
    fs::read_dir(common::crate_dir().join("../../samples/word"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("NYA AJANDASI KJ'LER.docx")
        })
        .unwrap()
}

fn run(roots: &[RepoRoot], cache: &mut IndexCache, opts: &ScanOptions) -> ScanReport {
    scan(roots, cache, opts, &|_| {}, &AtomicBool::new(false))
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

#[test]
fn unchanged_files_are_not_reparsed_and_deleted_files_drop() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    write(&dir.join("a.txt"), "KJ: ŞEHİT - ANILDI\n");
    fs::copy(sample_docx(), dir.join("dünya.docx")).unwrap();
    write(&dir.join("alt/klasör/d.txt"), "ÜST_KJ: IĞDIR\nALT_KJ:KAR\n");
    write(&dir.join(".gizli.txt"), "KJ: GİZLİ - X\n");
    write(&dir.join("~$geçici.txt"), "KJ: GEÇİCİ - X\n");
    write(&dir.join("b.txt.kaje-lock"), "KJ: KİLİT - X\n");
    write(&dir.join(".kaje-cop/silinen.txt"), "KJ: ÇÖP - X\n");
    write(&dir.join(".kaje-copy-1.txt"), "KJ: KOPYA - X\n");
    write(&dir.join("belge.pdf"), "KJ: PDF - X\n");
    let roots = [root(dir, "Ortak")];
    let opts = ScanOptions::default();
    let mut cache = IndexCache::default();

    let first = run(&roots, &mut cache, &opts);
    assert_eq!((first.files, first.parsed, first.entries), (3, 3, 20));
    assert!(first.skipped.is_empty() && first.unreachable.is_empty() && !first.cancelled);

    let second = run(&roots, &mut cache, &opts);
    assert_eq!((second.files, second.parsed, second.entries), (3, 0, 20));

    // Aynı boyut ve aynı değiştirilme zamanı: içerik değişse de yeniden okunmaz.
    let a = dir.join("a.txt");
    let modified = fs::metadata(&a).unwrap().modified().unwrap();
    let same_size = "KJ: ŞEHİT - ANILDX\n";
    assert_eq!(same_size.len(), "KJ: ŞEHİT - ANILDI\n".len());
    write(&a, same_size);
    fs::File::options()
        .write(true)
        .open(&a)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let third = run(&roots, &mut cache, &opts);
    assert_eq!(third.parsed, 0);
    let index = KjIndex::from_cache(&cache);
    assert_eq!(index.search("anildi", 10).len(), 1);
    assert!(index.search("anildx", 10).is_empty());

    // Boyut değişince yeniden okunur; silinen dosya düşer.
    write(&a, "KJ: ŞEHİT - ANILDI VE UNUTULMADI\n");
    fs::remove_file(dir.join("alt/klasör/d.txt")).unwrap();
    let fourth = run(&roots, &mut cache, &opts);
    assert_eq!((fourth.files, fourth.parsed, fourth.entries), (2, 1, 19));
    let index = KjIndex::from_cache(&cache);
    assert_eq!(index.search("unutulmadi", 10).len(), 1);
    assert!(index.search("igdir", 10).is_empty());
    assert_eq!(index.search("smotrich", 10)[0].root_label, "Ortak");
}

#[test]
fn cache_round_trip_and_bad_cache_files() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("depo");
    write(&dir.join("a.txt"), "KJ: ŞEHİT - ANILDI\n");
    let mut cache = IndexCache::default();
    run(&[root(&dir, "Ortak")], &mut cache, &ScanOptions::default());

    let cache_path = temp.path().join("arama-onbellek.json");
    let (empty, warning) = IndexCache::load(&cache_path);
    assert!(empty.is_empty() && warning.is_none());

    cache.save(&cache_path).unwrap();
    cache.save(&cache_path).unwrap();
    let (loaded, warning) = IndexCache::load(&cache_path);
    assert!(warning.is_none());
    assert_eq!(loaded, cache);
    let leftovers = fs::read_dir(temp.path()).unwrap().count();
    assert_eq!(leftovers, 2, "geçici dosya kalmamalı");

    for bad in [
        &b"{bozuk"[..],
        b"",
        b"\xFF\xFE",
        b"[]",
        br#"{"version":2,"files":[{"path":3}]}"#,
    ] {
        fs::write(&cache_path, bad).unwrap();
        let (cache, warning) = IndexCache::load(&cache_path);
        assert!(cache.is_empty());
        assert!(warning.unwrap().contains("bozuk"));
    }
    // 029: ayrıştırıcı değişti (satır içi satır sonu, KJ öneki); 1. sürüm önbellekte
    // "KJ yok" diye saklanan dosyalar yeniden okunmalı.
    for version in [1, 999] {
        fs::write(
            &cache_path,
            format!(r#"{{"version":{version},"files":[]}}"#),
        )
        .unwrap();
        let (cache, warning) = IndexCache::load(&cache_path);
        assert!(cache.is_empty());
        assert!(warning.unwrap().contains("eski sürüm"), "{version}");
    }

    let (cache, warning) = IndexCache::load(temp.path());
    assert!(cache.is_empty());
    assert!(warning.unwrap().contains("okunamadı"));
}

#[test]
fn unreachable_root_is_reported_and_its_entries_kept() {
    let temp = tempfile::tempdir().unwrap();
    let local = temp.path().join("yerel");
    let network = temp.path().join("ağ");
    write(&local.join("a.txt"), "KJ: YEREL - KJ\n");
    write(&network.join("b.txt"), "KJ: AĞ - KJ\n");
    let roots = [root(&local, "Yerel"), root(&network, "Ağ Diski")];
    let mut cache = IndexCache::default();
    assert_eq!(run(&roots, &mut cache, &ScanOptions::default()).files, 2);

    fs::rename(&network, temp.path().join("bağlantı-koptu")).unwrap();
    let report = run(&roots, &mut cache, &ScanOptions::default());
    assert_eq!(report.unreachable.len(), 1);
    assert!(report.unreachable[0].starts_with("Ağ Diski"));
    assert_eq!((report.files, report.entries, report.parsed), (2, 2, 0));
}

struct FixedConverter(PathBuf);

impl DocConverter for FixedConverter {
    fn convert(&self, _src: &Path) -> Result<PathBuf, String> {
        Ok(self.0.clone())
    }
}

struct FailingConverter;

impl DocConverter for FailingConverter {
    fn convert(&self, _src: &Path) -> Result<PathBuf, String> {
        Err("Word açılamadı".into())
    }
}

#[test]
fn doc_files_need_a_converter() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("depo");
    write(&dir.join("eski.doc"), "ikili word");
    let roots = [root(&dir, "Ortak")];

    let mut cache = IndexCache::default();
    let report = run(&roots, &mut cache, &ScanOptions::default());
    assert_eq!(report.files, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].1.contains("dönüştürülemedi"));

    let failing = FailingConverter;
    let report = run(
        &roots,
        &mut cache,
        &ScanOptions {
            doc_converter: Some(&failing),
        },
    );
    assert!(report.skipped[0].1.contains("Word açılamadı"));

    let converter = FixedConverter(sample_docx());
    let report = run(
        &roots,
        &mut cache,
        &ScanOptions {
            doc_converter: Some(&converter),
        },
    );
    assert_eq!((report.files, report.entries), (1, 18));
    assert!(report.skipped.is_empty());
    assert_eq!(cache.files().next().unwrap().path, dir.join("eski.doc"));
}

#[test]
fn broken_files_are_skipped_with_message() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    write(&dir.join("bozuk.docx"), "zip değil");
    write(&dir.join("iyi.txt"), "KJ: İYİ - DOSYA\n");
    let mut cache = IndexCache::default();
    let report = run(&[root(dir, "Ortak")], &mut cache, &ScanOptions::default());
    assert_eq!(report.files, 1);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].1.contains("Word belgesi"));
}

fn many_files(dir: &Path, count: usize) {
    for i in 0..count {
        write(
            &dir.join(format!("k{}", i % 10)).join(format!("{i:04}.txt")),
            &format!("KJ: HABER {i} - ALT {i}\n"),
        );
    }
}

#[test]
fn progress_is_reported_for_every_file() {
    let temp = tempfile::tempdir().unwrap();
    many_files(temp.path(), 1000);
    let calls = RefCell::new(Vec::<ScanProgress>::new());
    let mut cache = IndexCache::default();
    let report = scan(
        &[root(temp.path(), "Ortak")],
        &mut cache,
        &ScanOptions::default(),
        &|progress| calls.borrow_mut().push(progress),
        &AtomicBool::new(false),
    );
    assert_eq!((report.files, report.entries), (1000, 1000));
    let calls = calls.into_inner();
    assert_eq!(calls.len(), 1000);
    for (i, call) in calls.iter().enumerate() {
        assert_eq!((call.done, call.total), (i + 1, 1000));
        assert_eq!(call.current.extension().unwrap(), "txt");
    }
}

#[test]
fn cancel_stops_without_dropping_cached_files() {
    let temp = tempfile::tempdir().unwrap();
    many_files(temp.path(), 20);
    let roots = [root(temp.path(), "Ortak")];

    let mut cache = IndexCache::default();
    let cancel = AtomicBool::new(true);
    let report = scan(
        &roots,
        &mut cache,
        &ScanOptions::default(),
        &|_| {},
        &cancel,
    );
    assert!(report.cancelled);
    assert_eq!((report.parsed, report.files), (0, 0));

    let cancel = AtomicBool::new(false);
    let report = scan(
        &roots,
        &mut cache,
        &ScanOptions::default(),
        &|progress| {
            if progress.done == 5 {
                cancel.store(true, Ordering::Relaxed);
            }
        },
        &cancel,
    );
    assert!(report.cancelled);
    assert_eq!((report.parsed, report.files), (5, 5));

    let report = run(&roots, &mut cache, &ScanOptions::default());
    assert_eq!((report.parsed, report.files), (15, 20));
}

#[test]
fn depth_is_limited() {
    let temp = tempfile::tempdir().unwrap();
    let mut deep = temp.path().to_owned();
    for level in 0..34 {
        deep.push(format!("d{level}"));
        write(&deep.join("k.txt"), &format!("KJ: DÜZEY {level} - X\n"));
    }
    let mut cache = IndexCache::default();
    let report = run(
        &[root(temp.path(), "Ortak")],
        &mut cache,
        &ScanOptions::default(),
    );
    assert_eq!(report.files, 32);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].1.contains("32"));
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("dışarı");
    write(&outside.join("gizli.txt"), "KJ: DIŞARI - X\n");
    let dir = temp.path().join("depo");
    write(&dir.join("a.txt"), "KJ: İÇERİ - X\n");
    std::os::unix::fs::symlink(&outside, dir.join("bağ")).unwrap();
    std::os::unix::fs::symlink(outside.join("gizli.txt"), dir.join("bağ.txt")).unwrap();
    let mut cache = IndexCache::default();
    let report = run(&[root(&dir, "Ortak")], &mut cache, &ScanOptions::default());
    assert_eq!(report.files, 1);
}

/// 029: indeks boşken arayüz kaç dosyanın tarandığını ve kaçında KJ bulunmadığını gösterebilmeli.
#[test]
fn report_counts_found_files_and_files_without_kj() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    write(&dir.join("kj/haber.txt"), "BAŞLIK\nKJ: ŞEHİT - ANILDI\n");
    write(&dir.join("kj/notlar.txt"), "Sadece düz metin.\n");
    write(&dir.join("kj/boş.txt"), "");
    write(&dir.join("resim.png"), "KJ: X - Y");
    let roots = [root(dir, "Yerel")];
    let mut cache = IndexCache::default();

    let first = run(&roots, &mut cache, &ScanOptions::default());
    assert_eq!(
        (
            first.found_files,
            first.files,
            first.files_without_kj,
            first.entries
        ),
        (3, 3, 2, 1)
    );
    // Önbellekten gelen dosyalar da sayılır.
    let second = run(&roots, &mut cache, &ScanOptions::default());
    assert_eq!(
        (second.found_files, second.parsed, second.files_without_kj),
        (3, 0, 2)
    );

    let empty = tempfile::tempdir().unwrap();
    let report = run(
        &[root(empty.path(), "Boş")],
        &mut IndexCache::default(),
        &ScanOptions::default(),
    );
    assert_eq!((report.found_files, report.files_without_kj), (0, 0));
}
