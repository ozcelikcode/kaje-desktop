use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use slint::ComponentHandle;

use kaje_core::{
    docx::read_docx_file,
    lock::{self, EditingStatus},
    repo::{RepoRoot, RepoRootKind, list_trash, restore},
    schedule::{Clock, SystemClock},
};

use super::{
    Command, Repository,
    edit::{Draft, User},
    preview::PdfPreview,
};

fn root(path: &Path, network: bool) -> RepoRoot {
    RepoRoot {
        id: if network { "ağ" } else { "yerel" }.into(),
        label: if network { "Ortak Depo" } else { "Yerel Depo" }.into(),
        path: path.to_owned(),
        kind: if network {
            RepoRootKind::Network
        } else {
            RepoRootKind::Local
        },
    }
}

fn repo(roots: Vec<RepoRoot>) -> Repository {
    Repository::new(
        roots,
        "{yıl}/{ay}/{gün}/{bülten}",
        kaje_core::repo::MonthFormat::Number,
        User::new("Ayşe", "iş"),
        PdfPreview::new(Vec::new()),
    )
}

fn sample_docx(paragraphs: &str) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    write!(archive, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{paragraphs}<w:sectPr/></w:body></w:document>"#).unwrap();
    archive
        .start_file(
            "word/media/original.bin",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive.write_all(b"unmodified ZIP entry").unwrap();
    archive.finish().unwrap().into_inner()
}

#[test]
fn lists_adds_renames_trashes_restores_and_purges() {
    let dir = tempfile::tempdir().unwrap();
    let source_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("I\u{307}Ş.txt");
    fs::write(&source, "özgün").unwrap();
    let local = root(dir.path(), false);
    let mut repo = repo(vec![local.clone()]);
    assert!(repo.entries.is_empty());
    repo.run(Command::NewFolder("Bülten".into())).unwrap();
    let sub = local.path.join("Bülten");
    repo.run(Command::Toggle(sub.to_string_lossy().into()))
        .unwrap();
    repo.run(Command::OpenFolder(sub.to_string_lossy().into()))
        .unwrap();
    repo.run(Command::Add(vec![source.clone(), source]))
        .unwrap();
    assert_eq!(repo.entries.len(), 2);
    assert!(
        repo.entries
            .iter()
            .any(|entry| entry.0.name.ends_with(" (2).txt"))
    );
    assert!(repo.run(Command::Rename(0, "../geçersiz".into())).is_err());
    repo.run(Command::Rename(0, "Haber.txt".into())).unwrap();
    let index = repo
        .entries
        .iter()
        .position(|entry| entry.0.name == "Haber.txt")
        .unwrap() as i32;
    repo.run(Command::Delete(index)).unwrap();
    let id = repo.trash[0].id().to_owned();
    assert!(!sub.join("Haber.txt").exists());
    repo.run(Command::Restore(id)).unwrap();
    assert_eq!(fs::read_to_string(sub.join("Haber.txt")).unwrap(), "özgün");
    let index = repo
        .entries
        .iter()
        .position(|entry| entry.0.name == "Haber.txt")
        .unwrap() as i32;
    repo.run(Command::Delete(index)).unwrap();
    repo.run(Command::Purge(repo.trash[0].id().into())).unwrap();
    assert!(repo.trash.is_empty());
    assert!(repo.run(Command::Delete(-1)).is_err());
}

#[test]
fn updates_only_the_edited_docx_paragraph_and_keeps_original_backup() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let file = dir.path().join("İş.docx");
    let first = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>BAŞLIK</w:t></w:r></w:p>"#;
    let original = sample_docx(&format!(
        r#"{first}<w:p><w:r><w:t>KJ: Eskisi</w:t></w:r></w:p>"#
    ));
    fs::write(&file, &original).unwrap();
    let mut repo = repo(vec![local.clone()]);
    repo.run(Command::OpenEntry(0)).unwrap();
    repo.run(Command::Edit(1, "KJ: İ ı I i Ş Ğ Ü Ö Ç I\u{307}".into()))
        .unwrap();
    repo.run(Command::Save).unwrap();
    let after = fs::read(&file).unwrap();
    let zip_part = |bytes: &[u8], name| -> Vec<u8> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut part = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name(name).unwrap(), &mut part).unwrap();
        part
    };
    let old_xml = String::from_utf8(zip_part(&original, "word/document.xml")).unwrap();
    let new_xml = String::from_utf8(zip_part(&after, "word/document.xml")).unwrap();
    assert_eq!(
        new_xml,
        old_xml.replace("KJ: Eskisi", "KJ: İ ı I i Ş Ğ Ü Ö Ç I\u{307}")
    );
    assert_eq!(
        zip_part(&after, "word/media/original.bin"),
        b"unmodified ZIP entry"
    );
    let backups = list_trash(&local).unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].reason(), Some("Düzenleme öncesi yedek"));
    assert_eq!(
        fs::read(restore(&backups[0]).unwrap().path).unwrap(),
        original
    );
    assert_eq!(
        lock::editing_status(&file, SystemClock.now()).unwrap(),
        EditingStatus::Free
    );
}

#[test]
fn supports_empty_docx_and_preserves_txt_bom_and_mixed_endings() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let user = User::new("Ayşe", "iş");
    let docx = dir.path().join("boş.docx");
    fs::write(&docx, sample_docx("<w:p/>")).unwrap();
    let mut draft = Draft::load(docx.clone()).unwrap();
    draft.insert(-1).unwrap();
    draft.edit(0, "KJ: ışık & kişi".into()).unwrap();
    draft.insert(0).unwrap();
    draft.edit(1, "KJ: ikinci".into()).unwrap();
    draft.save(&local, &user).unwrap();
    let document = read_docx_file(&docx).unwrap();
    assert_eq!(document.paragraphs[0].text, "KJ: ışık & kişi");
    assert_eq!(document.paragraphs[1].text, "KJ: ikinci");

    let txt = dir.path().join("ışık.txt");
    fs::write(&txt, "\u{feff}A\r\nB\nC").unwrap();
    let mut draft = Draft::load(txt.clone()).unwrap();
    draft.edit(1, "Ş".repeat(25_000)).unwrap();
    draft.save(&local, &user).unwrap();
    assert_eq!(
        fs::read_to_string(txt).unwrap(),
        format!("\u{feff}A\r\n{}\nC", "Ş".repeat(25_000))
    );
}

#[test]
fn app_and_word_locks_are_advisory_and_save_failure_keeps_draft() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let file = dir.path().join("haber.docx");
    let content = sample_docx(r#"<w:p><w:r><w:t>KJ: Haber</w:t></w:r></w:p>"#);
    fs::write(&file, &content).unwrap();
    let owner = dir.path().join("~$haber.docx");
    fs::write(&owner, b"").unwrap();
    let mut repo = repo(vec![local.clone()]);
    assert_eq!(repo.entries[0].1, "Birisi düzenliyor");
    repo.run(Command::OpenEntry(0)).unwrap();
    assert!(repo.editing_banner.contains("Birisi"));
    let ranking = dir.path().join("sıralama.xml");
    let settings = kaje_platform::Settings {
        output_path: Some(ranking.clone()),
        ..Default::default()
    };
    let mut state = crate::state::State::new(settings, Box::new(SystemClock));
    state
        .change(crate::state::Change::Load(
            crate::state::LoadKind::Ranking,
            vec![file.clone()],
        ))
        .unwrap();
    assert!(ranking.exists());
    repo.run(Command::Discard).unwrap();

    lock::acquire(&file, "Ece", "öteki", SystemClock.now()).unwrap();
    repo.run(Command::OpenEntry(0)).unwrap();
    assert!(repo.editing_banner.contains("Ece"));
    repo.run(Command::Edit(0, "KJ: taslak".into())).unwrap();
    // Dışarıdan değişen belge sürümünün üzerine yazılmamalı.
    fs::write(
        &file,
        sample_docx(r#"<w:p><w:r><w:t>Dış değişiklik</w:t></w:r></w:p>"#),
    )
    .unwrap();
    assert!(repo.run(Command::Save).is_err());
    assert_eq!(repo.draft.as_ref().unwrap().lines[0].text, "KJ: taslak");
    assert!(list_trash(&local).unwrap().is_empty());
    fs::write(&file, &content).unwrap();
    repo.run(Command::Save).unwrap();
    assert!(
        matches!(lock::editing_status(&file, SystemClock.now()).unwrap(), EditingStatus::App(info) if info.user == "Ece")
    );
}

#[test]
fn unavailable_root_and_missing_pdfium_allow_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let offline = root(&dir.path().join("erişilemez"), true);
    fs::write(dir.path().join("örnek.pdf"), b"%PDF-1.4").unwrap();
    let mut repo = repo(vec![offline.clone(), local]);
    assert!(repo.roots[0].problem.is_some());
    assert!(repo.roots[1].problem.is_none());
    repo.run(Command::SelectRoot(offline.id.clone())).unwrap();
    assert!(repo.entries.is_empty());
    fs::create_dir(&offline.path).unwrap();
    repo.run(Command::Retry).unwrap();
    assert!(repo.roots[0].problem.is_none());
    repo.run(Command::SelectRoot("yerel".into())).unwrap();
    let pdf = repo
        .entries
        .iter()
        .position(|entry| entry.0.name.ends_with(".pdf"))
        .unwrap() as i32;
    repo.run(Command::OpenEntry(pdf)).unwrap();
    assert!(
        repo.preview
            .error()
            .contains("PDF önizlemesi için pdfium bulunamadı")
    );
    assert!(repo.entry(pdf).is_ok());
}

#[test]
fn invalid_inputs_never_replace_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let file = dir.path().join("bozuk.txt");
    fs::write(&file, [0xff]).unwrap();
    assert!(Draft::load(file.clone()).is_err());
    fs::write(&file, "").unwrap();
    let mut draft = Draft::load(file.clone()).unwrap();
    assert!(draft.edit(-1, String::new()).is_err());
    assert!(draft.delete(0).is_err());
    assert!(draft.insert(1).is_err());
    draft.insert(-1).unwrap();
    draft.save(&local, &User::new("Ayşe", "iş")).unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "KJ: ");
}

#[test]
fn docx_insert_delete_and_edit_keep_paragraph_order() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("haber.docx");
    let local = root(dir.path(), false);
    fs::write(
        &file,
        sample_docx(concat!(
            "<w:p><w:r><w:t>KJ: Silinecek</w:t></w:r></w:p>",
            "<w:p><w:r><w:t>Korunacak</w:t></w:r></w:p>",
            "<w:p><w:r><w:t>Eski</w:t></w:r></w:p>",
        )),
    )
    .unwrap();
    let mut draft = Draft::load(file.clone()).unwrap();
    draft.insert(0).unwrap();
    draft.edit(1, "KJ: Yeni bir".into()).unwrap();
    draft.insert(1).unwrap();
    draft.edit(2, "KJ: Yeni iki".into()).unwrap();
    draft.delete(0).unwrap();
    draft.edit(3, "Güncel".into()).unwrap();
    draft.save(&local, &User::new("Ayşe", "iş")).unwrap();
    let document = read_docx_file(&file).unwrap();
    assert_eq!(
        document
            .paragraphs
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>(),
        ["KJ: Yeni bir", "KJ: Yeni iki", "Korunacak", "Güncel"]
    );
}

#[test]
fn same_named_news_cards_use_independent_ids() {
    use crate::{
        ranking_view::{Filter, View},
        state::{Change, LoadKind, State},
    };

    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("öteki");
    fs::create_dir(&other).unwrap();
    let a = dir.path().join("haber.docx");
    let b = other.join("haber.docx");
    let heading = "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>ŞEHİRDE HABER BAŞLIĞI</w:t></w:r></w:p>";
    let kj = "<w:p><w:r><w:t>KJ: ÜST - ALT</w:t></w:r></w:p>";
    fs::write(&a, sample_docx(&format!("{heading}{kj}"))).unwrap();
    fs::write(&b, sample_docx(heading)).unwrap();
    let mut app = State::new(Default::default(), Box::new(SystemClock));
    app.change(Change::Load(LoadKind::News, vec![a, b]))
        .unwrap();
    let view = View::new(&app.session, &Filter::default());
    assert_eq!(view.news[0].1, "1 blok · 1 KJ");
    assert_eq!(view.news[1].1, "0 blok · 0 KJ");
}

#[test]
fn large_image_is_scaled_and_corrupt_image_rejected() {
    use super::preview::{self, Preview};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("İmaj.png");
    let image = image::RgbImage::from_pixel(2100, 1050, image::Rgb([22, 55, 88]));
    image.save(&path).unwrap();
    let Preview::Image(buffer) = preview::image(&path).unwrap() else {
        panic!("Görsel önizlemesi bekleniyor");
    };
    assert_eq!((buffer.width(), buffer.height()), (1400, 700));
    fs::write(&path, b"bozuk png").unwrap();
    assert!(preview::image(&path).is_err());
}

#[test]
#[ignore = "KAJE_PDFIUM_PATH ile sürümü uyumlu gerçek PDFium kitaplığı gerekir"]
fn renders_pdf_and_changes_pages_with_real_library() {
    use super::preview::Preview;

    assert!(std::env::var_os("KAJE_PDFIUM_PATH").is_some());
    let mut renderer = PdfPreview::installed();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples/pdf");
    let path = fs::read_dir(samples)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("UBAT 2026.pdf")
        })
        .unwrap();
    let Preview::Pdf {
        page,
        count,
        pixels,
    } = renderer.render(&path, 1).unwrap()
    else {
        panic!("PDF önizlemesi bekleniyor");
    };
    assert_eq!(page, 1);
    assert!(count > 1);
    assert!(pixels.width() <= 1400 && pixels.height() <= 1400);
    assert!(matches!(
        renderer.render(&path, page + 1).unwrap(),
        Preview::Pdf { page: 2, .. }
    ));
    assert!(matches!(
        renderer.render(&path, page - 1).unwrap(),
        Preview::Pdf { page: 1, .. }
    ));
    assert!(
        matches!(renderer.render(&path, count + 1).unwrap(), Preview::Pdf { page, .. } if page == count)
    );
}

pub(crate) fn slint_callbacks_route_drop_edit_save_trash_and_pdf_fallback(
    window: &crate::AppWindow,
    events: &crate::tests::UiEvents,
) {
    use super::actions::bind_repository;
    use crate::tests::wait_for_view;
    use slint::{DataTransfer, Model, platform::update_timers_and_animations};

    let dir = tempfile::tempdir().unwrap();
    let incoming = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let offline = root(&dir.path().join("Ortak"), true);
    let source = incoming.path().join("Haber.txt");
    fs::write(&source, "\u{feff}BÜLTEN\r\nKJ: İlk").unwrap();
    window.set_dark(false);
    let settings = kaje_platform::Settings {
        repo_roots: vec![kaje_platform::RepoRootSetting {
            label: local.label.clone(),
            path: local.path.clone(),
        }],
        search_rescan_minutes: 0,
        ..kaje_platform::Settings::default()
    };
    let search = crate::search::bind_without_cache(window, &settings, |_, _| {}).unwrap();
    let binding = bind_repository(window, move || repo(vec![offline, local])).unwrap();
    let changes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = changes.clone();
    let rescan = search.rescan_requester();
    binding.on_files_changed(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        rescan();
    });
    let changed = || changes.load(std::sync::atomic::Ordering::SeqCst);
    window.set_current_page(2);
    update_timers_and_animations();
    let idle = || wait_for_view(events, || !window.get_repo_busy());
    idle();
    wait_for_view(events, || !window.get_indexing());
    assert!(window.get_index_empty());
    assert_eq!(window.get_current_root(), "yerel");
    assert!(!window.get_roots().row_data(0).unwrap().reachable);

    let mut transfer = DataTransfer::default();
    transfer.set_file_paths(vec![source]);
    assert!(window.invoke_can_drop_repo_files(transfer.clone()));
    window.invoke_drop_repo_transfer(transfer);
    assert!(window.get_repo_busy());
    idle();
    assert_eq!(window.get_entries().row_count(), 1);
    let file = dir.path().join("Haber.txt");
    assert!(file.exists());
    // 029: Depo'ya eklenen dosya Arama'ya yeniden tarama isteği gönderir; otomatik
    // tarama kapalıyken (0 dk) de KJ aranabilir olur.
    assert_eq!(changed(), 1);
    wait_for_view(events, || {
        !window.get_indexing() && window.get_results().row_count() == 1
    });
    assert_eq!(
        window.get_results().row_data(0).unwrap().source_name,
        "Haber.txt"
    );
    assert!(!window.get_index_empty());
    // 032: köşedeki kaynak satırı, tüm KJ listesi ve sayfa açılışında artımlı tarama.
    assert_eq!(
        window.get_source_summary().as_str(),
        format!("Kaynak: Yerel Depo ({})", dir.path().display())
    );
    assert_eq!(window.get_scan_detail(), "");
    assert_eq!(window.get_result_label(), "Tüm KJ'ler (1)");
    let copied = dir.path().join("Explorer'dan.txt");
    fs::write(&copied, "KJ: KOPYALANAN DOSYA - ARAMADA GÖRÜNÜR\n").unwrap();
    // 034: son tarama 30 sn'den yeni; sayfa açılışı yeni tarama istemez.
    let requests = search.scan_requests();
    window.set_current_page(1);
    update_timers_and_animations();
    assert_eq!(requests.in_flight(), 0);
    assert!(!window.get_indexing());
    assert_eq!(window.get_results().row_count(), 1);
    window.set_current_page(2);
    update_timers_and_animations();
    // 30 sn dolmuş gibi: sayfa açılışında artımlı tarama (032).
    requests.set_page_open_interval(std::time::Duration::ZERO);
    window.set_current_page(1);
    update_timers_and_animations();
    // İlk tarama değil; ince ilerleme çubuğu yine açılır.
    wait_for_view(events, || window.get_indexing());
    wait_for_view(events, || {
        !window.get_indexing() && window.get_results().row_count() == 2
    });
    assert_eq!(window.get_result_label(), "Tüm KJ'ler (2)");
    fs::remove_file(&copied).unwrap();
    window.set_current_page(2);
    update_timers_and_animations();
    window.set_current_page(1);
    update_timers_and_animations();
    wait_for_view(events, || {
        !window.get_indexing() && window.get_results().row_count() == 1
    });
    // 034: hızlı sayfa geçişi. Sayfa değişimi geri çağrıları (Depo görünürlüğü,
    // Arama açılışı, Ayarlar) beklemeden döner ve taramalar yığılmaz.
    let mut slowest = std::time::Duration::ZERO;
    for step in 0..300 {
        let started = std::time::Instant::now();
        window.set_current_page([1, 2, 0, 4, 1, 3][step % 6]);
        update_timers_and_animations();
        slowest = slowest.max(started.elapsed());
        assert!(requests.in_flight() <= 1, "adım {step}");
    }
    eprintln!("034 pencere: 300 sayfa geçişi, en yavaş {slowest:?}");
    assert!(
        slowest < std::time::Duration::from_millis(50),
        "en yavaş sayfa geçişi {slowest:?}"
    );
    wait_for_view(events, || {
        requests.in_flight() == 0 && !window.get_indexing()
    });
    requests.set_page_open_interval(crate::search::PAGE_OPEN_MIN_INTERVAL);
    window.set_current_page(2);
    update_timers_and_animations();
    idle();

    window.set_rename_text("CON.txt".into());
    window.invoke_rename_entry(0, "CON.txt".into());
    idle();
    assert_eq!(window.get_rename_index(), 0);
    assert!(window.get_repo_rename_error().contains("Geçerli"));
    assert!(window.get_repo_folder_ready());
    capture(window, "020-gecersiz-ad.png");
    window.invoke_rename_entry(0, "Bülten.txt".into());
    idle();
    assert_eq!(window.get_rename_index(), -1);
    assert_eq!(changed(), 2, "yalnız başarılı yeniden adlandırma");
    let file = dir.path().join("Bülten.txt");
    assert!(file.exists());

    window.invoke_select_entry(0);
    window.invoke_open_entry(0);
    idle();
    assert_eq!(window.get_preview_kind(), "text");
    assert_eq!(window.get_edit_lines().row_count(), 2);
    let lease = lock::lock_path(&file).unwrap();
    assert!(lease.exists());
    window.invoke_edit_line(1, "KJ: İkinci".into());
    wait_for_view(events, || window.get_repo_edit_dirty_count() == 1);
    capture(window, "020-editor.png");
    window.set_current_page(0);
    update_timers_and_animations();
    wait_for_view(events, || !lease.exists());
    window.set_current_page(2);
    update_timers_and_animations();
    wait_for_view(events, || lease.exists());
    assert_eq!(
        window.get_edit_lines().row_data(1).unwrap().text,
        "KJ: İkinci"
    );
    let before_save = changed();
    window.invoke_save_edits();
    idle();
    assert_eq!(changed(), before_save + 1);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "\u{feff}BÜLTEN\r\nKJ: İkinci"
    );
    assert!(!lease.exists());

    window.invoke_delete_entry(0);
    idle();
    assert!(!file.exists());
    assert_eq!(changed(), before_save + 2);
    assert_eq!(window.get_trash().row_count(), 2);
    window.set_trash_open(true);
    update_timers_and_animations();
    idle();
    let deleted = window.get_trash().row_data(0).unwrap();
    window.invoke_restore_trash(deleted.id);
    idle();
    window.set_trash_open(false);
    assert!(file.exists());
    assert_eq!(changed(), before_save + 3);
    // Seçim, önizleme ve çöp kutusu listesi tarama istemez.
    window.invoke_select_entry(0);
    idle();
    assert_eq!(changed(), before_save + 3);
    // 032: .txt seçimi salt okunur içerik önizlemesi gösterir.
    assert_eq!(window.get_preview_kind(), "document");
    let lines = window.get_preview_lines();
    assert_eq!(lines.row_count(), 2);
    assert_eq!(lines.row_data(0).unwrap().text, "BÜLTEN");
    assert!(lines.row_data(1).unwrap().is_kj);
    assert_eq!(lines.row_data(1).unwrap().text, "KJ: İkinci");

    for number in 0..205 {
        fs::write(dir.path().join(format!("dosya-{number}.psd")), b"").unwrap();
    }
    fs::write(dir.path().join("Örnek.pdf"), b"%PDF-1.4").unwrap();
    window.invoke_refresh();
    assert!(window.get_repo_busy());
    // Üretimde başka bir işçi kullanan sıralama sayfasının busy durumu değişmez.
    assert!(!window.get_busy());
    idle();
    assert_eq!(window.get_entries().row_count(), 207);
    let pdf = window
        .get_entries()
        .iter()
        .position(|entry| entry.kind == "pdf")
        .unwrap() as i32;
    window.invoke_open_entry(pdf);
    idle();
    assert_eq!(window.get_preview_kind(), "unsupported");
    assert_eq!(
        window.get_repo_preview_error(),
        "PDF önizlemesi için pdfium bulunamadı"
    );
    capture(window, "020-pdf-yok.png");

    window.invoke_select_root("ağ".into());
    idle();
    assert!(window.get_error_text().contains("erişilemiyor"));
    capture(window, "020-erisim-yok.png");
}

fn capture(window: &crate::AppWindow, filename: &str) {
    if let Some(dir) = std::env::var_os("KAJE_020_CAPTURE_DIR") {
        slint::platform::update_timers_and_animations();
        let frame = window.window().take_snapshot().unwrap();
        image::save_buffer(
            PathBuf::from(dir).join(filename),
            frame.as_bytes(),
            frame.width(),
            frame.height(),
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[cfg(any(unix, windows))]
#[test]
fn atomic_save_error_keeps_draft_and_publishes_backup() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    let nested = dir.path().join("Bülten");
    fs::create_dir(&nested).unwrap();
    let file = nested.join("haber.docx");
    let original = sample_docx("<w:p><w:r><w:t>KJ: Özgün</w:t></w:r></w:p>");
    fs::write(&file, &original).unwrap();
    let mut repo = repo(vec![local.clone()]);
    repo.run(Command::OpenFolder(nested.to_string_lossy().into()))
        .unwrap();
    repo.run(Command::OpenEntry(0)).unwrap();
    repo.run(Command::Edit(0, "KJ: Taslak".into())).unwrap();

    #[cfg(unix)]
    let failed = {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::metadata(&nested).unwrap().permissions();
        fs::set_permissions(&nested, fs::Permissions::from_mode(0o555)).unwrap();
        let failed = repo.run(Command::Save);
        fs::set_permissions(&nested, permissions).unwrap();
        failed
    };
    #[cfg(windows)]
    let failed = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&file)
            .unwrap();
        let failed = repo.run(Command::Save);
        drop(held);
        failed
    };

    assert!(failed.is_err());
    assert_eq!(fs::read(&file).unwrap(), original);
    assert_eq!(repo.draft.as_ref().unwrap().lines[0].text, "KJ: Taslak");
    assert_eq!(repo.trash[0].reason(), Some("Düzenleme öncesi yedek"));
    repo.run(Command::Save).unwrap();
    assert_eq!(
        read_docx_file(&file).unwrap().paragraphs[0].text,
        "KJ: Taslak"
    );
}

#[test]
fn split_command_targets_one_of_two_same_named_news_files() {
    use crate::state::{Change, Split, State};

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../kaje-core/tests/fixtures/karisma/karisma-acik.haber.docx");
    let mut app = State::new(Default::default(), Box::new(SystemClock));
    for _ in 0..2 {
        let news = read_docx_file(&fixture).unwrap();
        app.session.add_news("Haber.docx", news);
    }
    let before = app.session.mix_findings();
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].key.id, before[1].key.id);
    assert_ne!(before[0].key.news, before[1].key.news);
    app.change(Change::Split(0, Split::Reject)).unwrap();
    let after = app.session.mix_findings();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].key, before[1].key);
}

#[test]
fn reveal_opens_folder_expands_tree_and_selects_file() {
    let local_dir = tempfile::tempdir().unwrap();
    let other_dir = tempfile::tempdir().unwrap();
    let nested = local_dir.path().join("2026").join("ŞUBAT").join("04");
    fs::create_dir_all(&nested).unwrap();
    let target = nested.join("bülten.txt");
    fs::write(&target, "KJ: ŞEHİT - ANILDI\n").unwrap();
    fs::write(nested.join("diğer.txt"), "x").unwrap();
    let other_file = other_dir.path().join("ağ.txt");
    fs::write(&other_file, "x").unwrap();
    let mut repo = repo(vec![
        root(other_dir.path(), true),
        root(local_dir.path(), false),
    ]);
    assert_eq!(repo.root_index, Some(0));

    repo.run(Command::Reveal(target.clone())).unwrap();
    assert_eq!(repo.root_index, Some(1));
    assert_eq!(repo.current.as_deref(), Some(nested.as_path()));
    assert_eq!(repo.selected.as_deref(), Some(target.as_path()));
    for folder in nested.ancestors().take(4) {
        assert!(repo.folders.contains_key(folder), "{}", folder.display());
    }

    repo.run(Command::Reveal(other_file.clone())).unwrap();
    assert_eq!(repo.root_index, Some(0));
    assert_eq!(repo.selected.as_deref(), Some(other_file.as_path()));

    let outside = tempfile::tempdir().unwrap();
    let error = repo
        .run(Command::Reveal(outside.path().join("x.txt")))
        .unwrap_err();
    assert_eq!(error.to_string(), "Dosya hiçbir depo kökünün içinde değil.");
    let error = repo
        .run(Command::Reveal(nested.join("silinmiş.txt")))
        .unwrap_err();
    assert!(error.to_string().contains("bulunamadı"));
    let error = repo
        .run(Command::Reveal(local_dir.path().join("..").join("x.txt")))
        .unwrap_err();
    assert!(!error.to_string().is_empty());
}

#[test]
fn restoring_a_partially_purged_item_warns_but_keeps_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), true);
    let folder = dir.path().join("Gündem İş");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("kalan.txt"), "kalan").unwrap();
    let item = kaje_core::repo::move_to_trash(
        &local,
        &folder,
        &kaje_core::repo::TrashUser {
            name: "Ayşe",
            machine: "iş",
        },
    )
    .unwrap();
    let record = dir
        .path()
        .join(".kaje-cop")
        .join(item.id())
        .join("meta.json");
    let meta = fs::read_to_string(&record).unwrap();
    let meta = meta.strip_suffix('}').unwrap().to_owned() + r#","partial":true}"#;
    fs::write(&record, meta).unwrap();

    let mut repo = repo(vec![local]);
    assert!(repo.trash[0].is_partial());
    let error = repo
        .run(Command::Restore(item.id().to_owned()))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Öğe geri yüklendi. Bazı dosyalar kalıcı silme sırasında silinmişti."
    );
    assert_eq!(
        fs::read_to_string(folder.join("kalan.txt")).unwrap(),
        "kalan"
    );
    assert!(repo.trash.is_empty());
}

/// 029: dosya/klasör ekleme yalnız o an açık klasöre (`current`) yazar.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn additions_go_only_to_the_open_folder_even_when_tree_selection_differs() {
    let dir = tempfile::tempdir().unwrap();
    let incoming = tempfile::tempdir().unwrap();
    let source = incoming.path().join("Haber.docx");
    fs::write(
        &source,
        sample_docx("<w:p><w:r><w:t>KJ: A - B</w:t></w:r></w:p>"),
    )
    .unwrap();
    let source_folder = incoming.path().join("kj");
    fs::create_dir(&source_folder).unwrap();
    fs::write(source_folder.join("İç.txt"), "KJ: İÇ - DIŞ").unwrap();
    let root_path = dir.path().to_owned();
    let open = root_path.join("Açık");
    let other = root_path.join("Diğer");
    fs::create_dir_all(other.join("Alt")).unwrap();
    fs::create_dir(&open).unwrap();
    let mut repo = repo(vec![root(&root_path, false)]);

    // Ağaçta "Diğer" genişletilir (seçili düğüm), listede "Açık" açıktır.
    repo.run(Command::OpenFolder(open.to_string_lossy().into()))
        .unwrap();
    repo.run(Command::Toggle(other.to_string_lossy().into()))
        .unwrap();
    assert_eq!(repo.current.as_deref(), Some(open.as_path()));

    repo.run(Command::NewFolder("Yeni".into())).unwrap();
    repo.run(Command::Add(vec![source.clone(), source_folder.clone()]))
        .unwrap();
    assert_eq!(names(&open), ["Haber.docx", "Yeni", "kj"]);
    assert_eq!(names(&open.join("kj")), ["İç.txt"]);
    assert_eq!(names(&root_path), ["Açık", "Diğer"]);
    assert_eq!(names(&other), ["Alt"]);

    // Ağaçtaki bir klasöre geçince ekleme oraya gider.
    let nested = other.join("Alt");
    repo.run(Command::OpenFolder(nested.to_string_lossy().into()))
        .unwrap();
    repo.run(Command::NewFolder("Bülten".into())).unwrap();
    assert_eq!(names(&nested), ["Bülten"]);
    assert_eq!(names(&open), ["Haber.docx", "Yeni", "kj"]);
}

#[test]
fn switching_roots_moves_the_target_and_unreachable_root_writes_nothing() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let missing = second.path().join("ağ-yok");
    let incoming = tempfile::tempdir().unwrap();
    let source = incoming.path().join("not.txt");
    fs::write(&source, "KJ: X - Y").unwrap();
    let make = |id: &str, path: &Path, kind| RepoRoot {
        id: id.into(),
        label: id.into(),
        path: path.to_owned(),
        kind,
    };
    let mut repo = repo(vec![
        make("bir", first.path(), RepoRootKind::Local),
        make("iki", second.path(), RepoRootKind::Local),
        make("ağ", &missing, RepoRootKind::Network),
    ]);
    let sub = first.path().join("Alt");
    fs::create_dir(&sub).unwrap();
    repo.run(Command::Refresh).unwrap();
    repo.run(Command::OpenFolder(sub.to_string_lossy().into()))
        .unwrap();

    repo.run(Command::SelectRoot("iki".into())).unwrap();
    assert_eq!(repo.current.as_deref(), Some(second.path()));
    repo.run(Command::Add(vec![source.clone()])).unwrap();
    repo.run(Command::NewFolder("Yeni".into())).unwrap();
    assert_eq!(names(second.path()), ["Yeni", "not.txt"]);
    assert!(names(&sub).is_empty());

    // Erişilemeyen ağ kökü: ekleme reddedilir, başka hiçbir yere yazılmaz.
    repo.run(Command::SelectRoot("ağ".into())).unwrap();
    assert!(repo.run(Command::Add(vec![source.clone()])).is_err());
    assert!(repo.run(Command::NewFolder("Kaçak".into())).is_err());
    assert!(!missing.exists());
    assert_eq!(names(second.path()), ["Yeni", "not.txt"]);
    assert_eq!(names(first.path()), ["Alt"]);
}

#[test]
fn writes_outside_the_root_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root_path = dir.path().join("Depo");
    let open = root_path.join("Açık");
    fs::create_dir_all(&open).unwrap();
    let mut repo = repo(vec![root(&root_path, false)]);
    repo.run(Command::OpenFolder(open.to_string_lossy().into()))
        .unwrap();

    for name in ["../Kaçak", "..", "a/b", "a\\b", "C:Kaçak"] {
        assert!(repo.run(Command::NewFolder(name.into())).is_err(), "{name}");
    }
    assert!(
        repo.run(Command::OpenFolder(outside.path().to_string_lossy().into()))
            .is_err()
    );
    assert!(
        repo.run(Command::OpenFolder(dir.path().to_string_lossy().into()))
            .is_err()
    );
    assert_eq!(repo.current.as_deref(), Some(open.as_path()));

    // Açık klasör dışarıdan silinirse ekleme köke düşmez, hata verir.
    fs::remove_dir(&open).unwrap();
    assert!(repo.run(Command::NewFolder("Yeni".into())).is_err());
    assert_eq!(names(&root_path), Vec::<String>::new());
    assert!(names(outside.path()).is_empty());
    assert_eq!(names(dir.path()), ["Depo"]);
}

fn document_lines(repo: &Repository) -> Vec<(String, bool, bool)> {
    match &repo.preview {
        super::preview::Preview::Document(lines) => lines
            .iter()
            .map(|line| (line.text.clone(), line.is_kj, line.is_heading))
            .collect(),
        _ => panic!("belge önizlemesi bekleniyordu"),
    }
}

#[test]
fn selecting_docx_and_txt_shows_marked_content_and_refreshes_after_editing() {
    let dir = tempfile::tempdir().unwrap();
    let local = root(dir.path(), false);
    fs::write(
        dir.path().join("a-İş.docx"),
        sample_docx(concat!(
            r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>ŞEHİT AİLELERİ ZİYARET EDİLDİ</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:t>KJ: ŞEHİT - ANILDI</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:t>Muhabir: Ayşe</w:t></w:r></w:p>"#,
        )),
    )
    .unwrap();
    fs::write(
        dir.path().join("b-kısa.txt"),
        "\u{feff}BÜLTEN\r\nKJ: İlk\r\n",
    )
    .unwrap();
    let long: String = (0..2_100).map(|index| format!("satır {index}\n")).collect();
    fs::write(dir.path().join("c-uzun.txt"), long).unwrap();
    fs::write(dir.path().join("d-bozuk.docx"), b"zip degil").unwrap();
    let mut repo = repo(vec![local]);
    let index = |repo: &Repository, prefix: &str| {
        repo.entries
            .iter()
            .position(|(entry, _)| entry.name.starts_with(prefix))
            .unwrap() as i32
    };

    repo.run(Command::SelectEntry(index(&repo, "a-"))).unwrap();
    assert_eq!(
        document_lines(&repo),
        vec![
            ("ŞEHİT AİLELERİ ZİYARET EDİLDİ".to_owned(), false, true),
            ("KJ: ŞEHİT - ANILDI".to_owned(), true, false),
            ("Muhabir: Ayşe".to_owned(), false, false),
        ]
    );

    let short = index(&repo, "b-");
    repo.run(Command::SelectEntry(short)).unwrap();
    assert_eq!(
        document_lines(&repo)[1],
        ("KJ: İlk".to_owned(), true, false)
    );
    // Düzenle: mevcut düzenleyiciye geçer; kaydettikten sonra önizleme yenilenir.
    repo.run(Command::OpenEntry(short)).unwrap();
    assert!(repo.draft.is_some());
    assert!(matches!(repo.preview, super::preview::Preview::None));
    repo.run(Command::Edit(1, "KJ: İkinci - ALT".into()))
        .unwrap();
    repo.run(Command::Save).unwrap();
    assert!(repo.draft.is_none());
    assert_eq!(
        document_lines(&repo)[1],
        ("KJ: İkinci - ALT".to_owned(), true, false)
    );
    repo.run(Command::OpenEntry(short)).unwrap();
    repo.run(Command::Discard).unwrap();
    assert_eq!(document_lines(&repo).len(), 2);

    repo.run(Command::SelectEntry(index(&repo, "c-"))).unwrap();
    let lines = document_lines(&repo);
    assert_eq!(lines.len(), 2_002);
    assert_eq!(lines[1_999].0, "satır 1999");
    assert_eq!(lines[2_000].0, "");
    assert_eq!(lines[2_001].0, "Devamı için dosyayı uygulamada açın.");

    repo.run(Command::SelectEntry(index(&repo, "d-"))).unwrap();
    assert!(matches!(
        repo.preview,
        super::preview::Preview::Unsupported(ref error) if !error.is_empty()
    ));
}

#[test]
fn truncated_docx_points_to_word_and_pdf_size_follows_the_window() {
    use super::preview::{document_lines, render_size};
    use kaje_core::{
        repo::FileKind,
        search::{DocumentPreview, PreviewLine},
    };

    let preview = DocumentPreview {
        lines: vec![PreviewLine {
            text: "KJ: A - B".into(),
            is_kj: true,
            is_heading: false,
        }],
        truncated: true,
    };
    let lines = document_lines(preview.clone(), FileKind::Docx);
    assert_eq!(lines.last().unwrap().text, "Devamı için Word'de açın.");
    assert_eq!(
        document_lines(
            DocumentPreview {
                truncated: false,
                ..preview
            },
            FileKind::Docx
        )
        .len(),
        1
    );

    // A4 dikey (595×842 pt).
    assert_eq!(render_size(595.0, 842.0, (0, 0)), (989, 1400));
    // 1280×720 @1x: kutu 640×720 → alt sınır 1000 px.
    assert_eq!(render_size(595.0, 842.0, (1280, 720)).1, 1000);
    // 1920×1080 @%150 (2880×1620 fiziksel): sayfa yüksekliği 1620 px.
    assert_eq!(render_size(595.0, 842.0, (2880, 1620)), (1145, 1620));
    // Çok büyük ekranda üst sınır.
    assert_eq!(render_size(842.0, 595.0, (10_000, 10_000)).0, 3200);
}
