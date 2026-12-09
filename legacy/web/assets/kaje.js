// PDF.js worker configuration
    pdfjsLib.GlobalWorkerOptions.workerSrc = 'https://cdnjs.cloudflare.com/ajax/libs/pdf.js/3.11.174/pdf.worker.min.js';

    // PDF okuma fonksiyonu
    async function readPDFFile(file) {
      const arrayBuffer = await file.arrayBuffer();
      const pdf = await pdfjsLib.getDocument({ data: arrayBuffer }).promise;
      let fullText = '';

      for (let i = 1; i <= pdf.numPages; i++) {
        const page = await pdf.getPage(i);
        const textContent = await page.getTextContent();

        // Her text item'ı ayrı satır olarak işle
        let previousY = null;
        textContent.items.forEach(item => {
          // Y pozisyonu değiştiyse yeni satır
          if (previousY !== null && Math.abs(item.transform[5] - previousY) > 2) {
            fullText += '\n';
          }
          fullText += item.str + ' ';
          previousY = item.transform[5];
        });
        fullText += '\n';
      }

      // Temizlik: çift boşlukları tek yap, gereksiz satırları kaldır
      fullText = fullText
        .replace(/\s+/g, ' ')
        .replace(/ \n/g, '\n')
        .replace(/\n+/g, '\n')
        .trim();

      // HTML formatına çevir (satır başlarını <p> tag'leri ile)
      const lines = fullText.split('\n').filter(line => line.trim());
      const html = lines.map(line => `<p>${line.trim()}</p>`).join('');
      return html;
    }

    // Theme Toggle
    const themeToggle = document.getElementById('themeToggle');
    const themeIcon = document.getElementById('themeIcon');
    const currentTheme = localStorage.getItem('theme') || 'light';

    if (currentTheme === 'dark') {
      document.documentElement.setAttribute('data-theme', 'dark');
      themeIcon.innerHTML = '<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z"></path>';
    }

    themeToggle.addEventListener('click', () => {
      const theme = document.documentElement.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
      document.documentElement.setAttribute('data-theme', theme);
      localStorage.setItem('theme', theme);

      if (theme === 'dark') {
        themeIcon.innerHTML = '<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z"></path>';
      } else {
        themeIcon.innerHTML = '<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z"></path>';
      }
    });

    // Tarih ve saat
    function updateDateTime() {
      const d = new Date();
      const str = d.toLocaleString('tr-TR', { hour12: false });
      document.getElementById('dateTime').innerText = str;
    }
    setInterval(updateDateTime, 1000);
    updateDateTime();

    // Tooltip
    function showTooltip(message, btn) {
      const t = document.getElementById('tooltip');
      const rect = btn.getBoundingClientRect();
      t.style.top = rect.top - 30 + 'px';
      t.style.left = rect.left + 'px';
      t.innerText = message;
      t.style.display = 'block';
      setTimeout(() => t.style.display = 'none', 3000);
    }

    // Toast Notice
    function showToastNotice(text, bg) {
      let n = document.getElementById('toastNotice');
      if (!n) {
        n = document.createElement('div');
        n.id = 'toastNotice';
        n.className = 'center-notice';
        document.body.appendChild(n);
      }
      n.style.background = bg;
      n.style.color = '#fff';
      n.style.display = 'block';
      n.innerText = text;
      setTimeout(() => { n.style.display = 'none'; }, 2000);
    }

    function renderFileList(targetEl, files) {
      if (!targetEl) return;
      targetEl.innerHTML = '';
      if (!files || files.length === 0) return;

      const list = document.createElement('div');
      list.className = 'file-chip-list';

      Array.from(files).forEach(file => {
        const chip = document.createElement('span');
        chip.className = 'file-chip';
        chip.title = file.name;
        chip.innerText = file.name;
        list.appendChild(chip);
      });

      targetEl.appendChild(list);
    }

    // Manuel KJ Modal
    let currentKJModalTarget = null;
    let currentKJModalXmlNo = 1;

    function openKJModal(targetElement, xmlNo) {
      currentKJModalTarget = targetElement;
      currentKJModalXmlNo = xmlNo;
      document.getElementById('kjModal').classList.add('active');
      const pairList = document.getElementById('kjPairList');
      pairList.innerHTML = '';
      addKJPairRow();
      pairList.querySelector('.kj-upper-input')?.focus();
    }

    function closeKJModal() {
      document.getElementById('kjModal').classList.remove('active');
      currentKJModalTarget = null;
    }

    function addKJPairRow(upper = '', lower = '') {
      const pairList = document.getElementById('kjPairList');
      if (!pairList) return;
      const row = document.createElement('div');
      row.className = 'kj-pair-editor-row';
      row.innerHTML = `
        <label class="kj-pair-field">
          <span>ÜST KJ</span>
          <textarea class="kj-upper-input" rows="3" placeholder="Üst KJ metni"></textarea>
        </label>
        <div class="kj-pair-separator" aria-hidden="true">→</div>
        <label class="kj-pair-field">
          <span>ALT KJ</span>
          <textarea class="kj-lower-input" rows="3" placeholder="Alt KJ metni"></textarea>
        </label>
        <button type="button" class="kj-pair-remove" title="Bu KJ satırını kaldır" aria-label="Bu KJ satırını kaldır">×</button>`;
      row.querySelector('.kj-upper-input').value = upper;
      row.querySelector('.kj-lower-input').value = lower;
      row.querySelector('.kj-pair-remove').addEventListener('click', () => {
        if (pairList.children.length === 1) {
          row.querySelectorAll('textarea').forEach(input => { input.value = ''; });
          row.querySelector('.kj-upper-input').focus();
          return;
        }
        row.remove();
      });
      pairList.appendChild(row);
    }

    function refreshPanel4StatusFromDom() {
      const blocks = Array.from(document.querySelectorAll('#panel4Content .xml-block-editable'));
      missingIndices = blocks
        .filter(block => block.innerText.includes('HABER BULUNAMADI'))
        .map(block => Number(block.dataset.panel3Index))
        .filter(index => Number.isInteger(index));
      window.missingIndices = missingIndices;
      currentMissingIndex = Math.min(currentMissingIndex, Math.max(0, missingIndices.length - 1));
      const missing = missingIndices.length;
      const matched = Math.max(0, panel3Lines.length - missing);
      const footer = document.getElementById('panel4Footer');
      footer.innerText = `SIRALANAN KAJE SAYISI: ${matched}`;
      footer.style.background = missing === 0 ? '#016B61' : '#ef5350';
      footer.style.color = '#fff';
      updateReport(panel3Lines.length, matched, missing, emptyAltKajeIndices.length);
    }

    function saveKJModal() {
      const rows = Array.from(document.querySelectorAll('#kjPairList .kj-pair-editor-row'));

      let xmlGroup = "";
      let validKJCount = 0;
      let incompleteRowCount = 0;
      rows.forEach(row => {
        const upper = (row.querySelector('.kj-upper-input')?.value || '').trim();
        const lower = (row.querySelector('.kj-lower-input')?.value || '').trim();

        if (!upper && !lower) return;
        if (!upper || !lower) {
          incompleteRowCount++;
          row.classList.add('kj-pair-editor-row-error');
          return;
        }
        row.classList.remove('kj-pair-editor-row-error');

        // KRİTİK: ALT_KJ boşsa KJ'yi ASLA ekleme!
        // Upper ve Lower KJ'nin ikisinin de anlamlı olduğundan emin ol
        if (upper && upper.length > 3 && /[a-zA-ZçÇğĞıİöÖşŞüÜ]/.test(upper) &&
            lower && lower.length > 3 && /[a-zA-ZçÇğĞıİöÖşŞüÜ]/.test(lower)) {
          xmlGroup += `<news>\n<no>${currentKJModalXmlNo}</no>\n<ÜST_KJ>${escapeXmlText(upper)}</ÜST_KJ>\n<ALT_KJ>${escapeXmlText(lower)}</ALT_KJ>\n</news>\n`;
          validKJCount++;
        }
      });

      if (incompleteRowCount > 0) {
        showToastNotice("Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı", '#d32f2f');
        return;
      }

      if (validKJCount === 0) {
        showToastNotice("Lütfen en az bir ÜST KJ ve ALT KJ çifti girin", '#d32f2f');
        return;
      }

      if (currentKJModalTarget) {
        currentKJModalTarget.classList.remove('xml-missing-block', 'verify-status-error');
        currentKJModalTarget.title = '';
        const rawXml = xmlGroup + "\n\n\n\n\n";
        currentKJModalTarget.dataset.rawXml = rawXml;
        currentKJModalTarget.innerHTML = formatXmlForDisplay(rawXml);
        attachXmlEditableHandlers(currentKJModalTarget);
        refreshPanel4StatusFromDom();
        scheduleAutomaticVerification();
      }

      showToastNotice(`${validKJCount} Kaje manuel olarak eklendi`, '#016B61');
      closeKJModal();
    }

    // ESC tuşu ile modal kapatma
    document.addEventListener('keydown', function (e) {
      if (e.key === 'Escape') {
        const aiCheckModal = document.getElementById('aiCheckModal');
        const kjModal = document.getElementById('kjModal');

        if (aiCheckModal && aiCheckModal.classList.contains('active')) {
          closeAICheckModal();
        } else if (kjModal && kjModal.classList.contains('active')) {
          closeKJModal();
        }
      }
    });

    // Modal dışına tıklayınca kapatma
    document.getElementById('kjModal').addEventListener('click', function (e) {
      if (e.target === this) {
        closeKJModal();
      }
    });

    // Panel ve dosya yönetimi
    let panel2KJBlocks = [], panel3Lines = [], panel3DisplayRows = [], panel3LineOrders = [], panel3ResolvedMatches = [], lastPanel1Files = [], lastPanel3File = null, panel1HaberSayisi = 0;
    let panel1LoadVersion = 0;
    let panel3LoadVersion = 0;
    const MIN_HEADLINE_MATCH_SCORE = 0.28;
    let panel2GroupToPanel1GroupEl = [];
    let panel1Headlines = [];
    let isDSFIncluded = false; // DSF dosyası dahil mi?

    // Rapor verileri
    let missingIndices = []; // Eksik kajeler (Panel 3'te bulunamayan)
    let emptyAltKajeIndices = []; // Boş alt kajeli satırlar (Panel 2'de)
    let currentMissingIndex = 0; // Eksik kajede gezinme
    let currentEmptyIndex = 0; // Boş kajede gezinme

    function prepareOutputRefresh(message) {
      clearVerifyStatus();
      setAutoVerifyStatus('checking', message);
      if (!panel3Lines.length) return;
      const panel4Content = document.getElementById('panel4Content');
      panel4Content.innerHTML = `<div class="output-refresh-state">${message}</div>`;
      document.getElementById('panel4Footer').innerText = 'ÇIKTI YENİLENİYOR';
    }

    // Boş alt kaje tespit fonksiyonu
    function hasEmptyAltKaje(kjLine) {
      if (!kjLine || typeof kjLine !== 'string') return false;
      const trimmed = kjLine.trim();
      // "BAŞLIK - " veya "BAŞLIK | " formatında boş alt kaje
      return /[-|]\s*$/.test(trimmed);
    }

    // Rapor verilerini güncelle
    function updateReport(totalNews, matchedNews, missing, emptyAlt) {
      const reportSection = document.getElementById('reportSection');
      const reportTotal = document.getElementById('reportTotal');
      const reportMatched = document.getElementById('reportMatched');
      const reportMissing = document.getElementById('reportMissing');
      const reportEmpty = document.getElementById('reportEmpty');

      if (totalNews > 0) {
        reportSection.style.display = 'flex';
        reportTotal.innerText = totalNews;
        reportMatched.innerText = matchedNews;
        reportMissing.innerText = missing;
        reportEmpty.innerText = emptyAlt;
      } else {
        reportSection.style.display = 'none';
      }
    }

    // Word dosya yükleme
    function loadPanel1(files) {
      const selectedFiles = Array.from(files || []);
      if (selectedFiles.length === 0) return Promise.resolve();
      const loadVersion = ++panel1LoadVersion;
      lastPanel1Files = selectedFiles;
      prepareOutputRefresh('Haber dosyası işleniyor; XML çıktısı otomatik yenilenecek…');
      const panel1Content = document.getElementById('panel1Content');
      panel1Content.innerHTML = "";
      renderFileList(document.getElementById('panel1DosyaAdi'), selectedFiles);
      document.getElementById('panel2Content').innerHTML = '';
      document.getElementById('panel1Footer').innerText = 'HABER SAYISI: 0';
      document.getElementById('panel2Footer').innerText = 'HABER SAYISI: 0 | TOPLAM KAJE SAYISI: 0';
      panel2KJBlocks = [];
      panel2GroupToPanel1GroupEl = [];
      panel1Headlines = [];
      panel3ResolvedMatches = [];

      // DSF dosyası var mı kontrol et
      isDSFIncluded = selectedFiles.some(f => f.name.toUpperCase().includes('DSF'));
      if (isDSFIncluded) {
        console.log('✅ DSF dosyası tespit edildi - İki taraflı tarama aktif');
      }

      // Tüm dosyaları Promise ile işle
      const filePromises = selectedFiles.map(file => {
        return new Promise(async (resolve, reject) => {
          try {
            let html = '';

            // Dosya tipine göre okuma
            if (file.name.toLowerCase().endsWith('.pdf')) {
              console.log(`📄 ${file.name} (PDF) işleniyor...`);
              html = await readPDFFile(file);
            } else if (file.name.toLowerCase().endsWith('.docx')) {
              console.log(`📄 ${file.name} (DOCX) işleniyor...`);
              const arrayBuffer = await file.arrayBuffer();
              const result = await mammoth.convertToHtml({ arrayBuffer });
              html = result.value;
            } else {
              throw new Error(`Desteklenmeyen dosya formatı: ${file.name}`);
            }

            if (loadVersion !== panel1LoadVersion) {
              resolve({ stale: true, file: file.name, blocks: 0, emptyKJs: [] });
              return;
            }

            // HTML işleme devam et
              const wrapper = document.createElement('div');
              wrapper.className = 'word-wrapper';
              wrapper.innerHTML = `<div class="word-title"><svg style="width:16px;height:16px" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"></path></svg> ${file.name}</div>`;
              const groupsContainer = document.createElement('div');
              groupsContainer.className = 'panel1-groups';
              wrapper.appendChild(groupsContainer);
              const rawSection = document.createElement('details');
              rawSection.className = 'panel1-raw';
              rawSection.innerHTML = `<summary>Orijinal Metin</summary><div class="panel1-raw-content">${html}</div>`;
              wrapper.appendChild(rawSection);
              panel1Content.appendChild(wrapper);
              if (typeof filterPanel1 === 'function') { filterPanel1(); }

              console.log(`📄 ${file.name} işleniyor...`);
              const tempDiv = document.createElement('div'); tempDiv.innerHTML = html;
              let inBlock = false, currentGroup = [], addedLines = new Set(), currentHeadline = '', headlineFound = false;
              let emptyKJWarnings = []; // Boş KJ uyarıları
              let fileBlocks = []; // Bu dosyadaki bloklar
              let fileHeadlines = []; // Bu dosyadaki başlıklar
              let currentBlockRawText = ''; // Blok içindeki tüm ham metni sakla

              function pushCurrentGroup() {
                const validGroup = currentGroup.filter(line => line && line.trim().length > 0);

                if (validGroup.length > 0 && currentHeadline && currentHeadline.trim()) {
                  const firstKJLine = validGroup[0] || '';
                  let kjHeadline = '';
                  if (firstKJLine) {
                    const kjParts = splitKJ(firstKJLine);
                    kjHeadline = (kjParts.upper || '').trim();
                  }
                  const matchHeadline = kjHeadline || currentHeadline.trim();

                  fileBlocks.push([...validGroup]);
                  fileHeadlines.push({
                    headline: currentHeadline.trim(),
                    matchHeadline,
                    kjBlock: [...validGroup],
                    source: file.name,
                    rawText: currentBlockRawText // Ham metni kaydet
                  });
                  const gdiv = document.createElement('div');
                  gdiv.className = 'group-frame panel1-group kj-card panel1-card';
                  gdiv.dataset.blockIndex = String(panel2GroupToPanel1GroupEl.length + 1);

                  const header = document.createElement('div');
                  header.className = 'kj-card-header panel1-card-header';

                  const metaRow = document.createElement('div');
                  metaRow.className = 'kj-card-meta panel1-card-meta';

                  const orderChip = document.createElement('span');
                  orderChip.className = 'kj-chip kj-chip-order';
                  orderChip.innerText = 'Haber ' + (panel2GroupToPanel1GroupEl.length + 1);
                  metaRow.appendChild(orderChip);

                  const sourceChip = document.createElement('span');
                  sourceChip.className = 'kj-chip kj-chip-source';
                  const normalizedName = file.name.replace(/\.(pdf|docx)$/i, '');
                  const shortName = normalizedName.length > 18 ? normalizedName.slice(0, 15) + '...' : normalizedName;
                  sourceChip.innerText = shortName;
                  sourceChip.title = 'Kaynak: ' + file.name;
                  metaRow.appendChild(sourceChip);

                  header.appendChild(metaRow);

                  const title = document.createElement('div');
                  title.className = 'kj-card-title panel1-card-title';
                  title.innerText = currentHeadline.trim();
                  title.title = currentHeadline.trim();
                  header.appendChild(title);

                  gdiv.appendChild(header);

                  const body = document.createElement('div');
                  body.className = 'kj-card-body panel1-card-body';

                  validGroup.forEach(line => {
                    const pair = document.createElement('div');
                    pair.className = 'kj-pair';

                    let upperText = line;
                    let lowerText = '';

                    if (line.includes('|')) {
                      const [upper, lower] = line.split('|');
                      upperText = (upper || '').trim();
                      lowerText = (lower || '').trim();
                    } else {
                      const parts = splitKJ(line);
                      upperText = parts.upper || line;
                      lowerText = parts.lower || '';
                    }

                    const upperEl = document.createElement('div');
                    upperEl.className = 'kj-upper';
                    upperEl.innerText = upperText;
                    pair.appendChild(upperEl);

                    if (lowerText && lowerText.trim().length > 0) {
                      const lowerEl = document.createElement('div');
                      lowerEl.className = 'kj-lower';
                      lowerEl.innerText = lowerText;
                      pair.appendChild(lowerEl);
                    } else {
                      pair.classList.add('kj-pair-single');
                    }

                    body.appendChild(pair);
                  });

                  gdiv.appendChild(body);
                  groupsContainer.appendChild(gdiv);
                  panel2GroupToPanel1GroupEl.push(gdiv);
                  console.log(`   ✓ Blok kaydedildi: "${currentHeadline.substring(0, 50)}"..." - ${validGroup.length} KJ`);
                }
                currentGroup = [];
                currentHeadline = '';
                headlineFound = false;
                addedLines.clear(); // Yeni blok için temizle
                currentBlockRawText = ''; // Reset
              }

              const contentNodes = tempDiv.querySelectorAll('p, li, h1, h2, h3, h4, h5, h6');
              contentNodes.forEach(node => {
                const text = node.innerText || "";
                const trimmed = text.trim();

                // Boş satırları atla
                if (!trimmed) return;

                // "***" işaretini tespit et - yeni haber bloğu başlıyor
                if (text.includes("***") || trimmed === "***") {
                  if (inBlock && currentHeadline) {
                    pushCurrentGroup();
                  }
                  inBlock = true;
                  headlineFound = false;
                  return;
                }

                const upperRatio = (trimmed.match(/[A-ZÇĞİÖŞÜ0-9 ']/g) || []).length / trimmed.length;
                const isLikelyHeadline = trimmed.length > 15 && upperRatio > 0.70;
                const isEmphasized = /^H[1-6]$/.test(node.tagName) || Boolean(node.querySelector('strong, b'));
                const kjPrefixMatch = trimmed.match(/^k\s*j(?:(?:\s*:\s*)|\s+)(.+)$/i);
                const isIgnoredMetadataLine = /^(?:https?:\/\/|VTR\b|EDİTÖR\s*:)/i.test(trimmed);

                // Ayraç unutulmuşsa, KJ'leri tamamlanmış bloktan sonra gelen
                // kalın başlığı güvenli bir yeni haber sınırı olarak kabul et.
                if (!kjPrefixMatch && inBlock && headlineFound && currentGroup.length > 0 &&
                    !isIgnoredMetadataLine && isEmphasized && isLikelyHeadline) {
                  pushCurrentGroup();
                  inBlock = true;
                  currentHeadline = trimmed;
                  headlineFound = true;
                  currentBlockRawText = trimmed + '\n';
                  console.warn(`⚠️ Eksik *** ayracı kurtarıldı: "${trimmed.substring(0, 60)}"`);
                  return;
                }

                // Blok içindeyse tüm satırları rawText'e ekle
                if (inBlock) {
                  currentBlockRawText += trimmed + '\n';
                }

                // KJ:, Kj:, kj, KJ gibi güvenli önek varyasyonlarını işle.
                if (kjPrefixMatch) {
                  if (!inBlock) {
                    console.warn(`   ⚠️ KJ bulundu ama blok başlamamış: "${trimmed.substring(0, 50)}"...`);
                    return;
                  }

                  const line = kjPrefixMatch[1].trim();

                  // Tire sonrası boş kontrolü
                  if (/[-–—]\s*$/.test(line)) {
                    const headlineForWarning = currentHeadline || 'Başlık bulunamadı';
                    emptyKJWarnings.push({
                      headline: headlineForWarning,
                      kjText: line
                    });
                    console.warn(`⚠️ Boş KJ tespit edildi: "${headlineForWarning}" - "${line}"`);
                    return;
                  }

                  // Geçerli KJ satırını ekle
                  if (line.length > 5) {
                    const normalizedKey = line.toLowerCase().replace(/\s+/g, ' ').trim();
                    if (!addedLines.has(normalizedKey)) {
                      currentGroup.push(line);
                      addedLines.add(normalizedKey);
                    }
                  }
                  return;
                }

                // URL ve özel ifadeleri atla
                if (isIgnoredMetadataLine) {
                  return;
                }

                // İlk haber - blok başlat
                if (!inBlock && isLikelyHeadline) {
                  inBlock = true;
                  currentHeadline = trimmed;
                  headlineFound = true;
                  return;
                }

                // Blok içinde başlık (henüz KJ gelmemiş)
                if (inBlock && !headlineFound && isLikelyHeadline) {
                  currentHeadline = trimmed;
                  headlineFound = true;
                  return;
                }
              });

              // Son bloğu kaydet
              if (inBlock && currentHeadline) {
                pushCurrentGroup();
              }

              // Bu dosyadan gelen blokları ve başlıkları global arraylere ekle
              fileBlocks.forEach(block => panel2KJBlocks.push(block));
              fileHeadlines.forEach(item => panel1Headlines.push(item));

              console.log(`✅ ${file.name}: ${fileHeadlines.length} haber, ${fileBlocks.reduce((sum, block) => sum + block.length, 0)} KJ`);

              // Boş KJ uyarılarını console'a yazdır
              if (emptyKJWarnings.length > 0) {
                console.warn(`⚠️ ${file.name} - TOPLAM ${emptyKJWarnings.length} ADET BOŞ KJ:`);
                emptyKJWarnings.forEach((w, idx) => {
                  console.warn(`  ${idx + 1}. "${w.headline}" - KJ: "${w.kjText}"`);
                });
              }

            resolve({ file: file.name, blocks: fileBlocks.length, emptyKJs: emptyKJWarnings });
          } catch (error) {
            console.error(`❌ ${file.name} işlenirken hata:`, error);
            reject(error);
          }
        });
      });

      // Tüm dosyalar işlenince Panel2'yi güncelle
      return Promise.all(filePromises).then(results => {
        if (loadVersion !== panel1LoadVersion || results.some(result => result.stale)) return;
        panel1HaberSayisi = panel2KJBlocks.length;

        console.log('\n📊 ÖZET:');
        console.log(`Toplam ${panel2KJBlocks.length} haber bloğu`);
        console.log(`Toplam ${panel1Headlines.length} başlık`);
        console.log(`Toplam ${panel2KJBlocks.reduce((sum, block) => sum + block.length, 0)} KJ`);

        // Tüm boş KJ'leri topla
        const allEmptyKJs = results.reduce((sum, r) => sum + r.emptyKJs.length, 0);
        if (allEmptyKJs > 0) {
          showToastNotice(`⚠️ ${allEmptyKJs} adet boş KJ tespit edildi (Console'u kontrol edin)`, '#ff9800');
        }

        updatePanel2();
        if (panel3Lines.length > 0) {
          updatePanel4();
        } else {
          setAutoVerifyStatus('idle', 'Sıralama dosyası bekleniyor');
        }
        performGlobalSearch();
      }).catch(err => {
        if (loadVersion !== panel1LoadVersion) return;
        console.error('❌ Dosya işleme hatası:', err);
        setAutoVerifyStatus('error', 'Haber dosyası işlenemedi; çıktı güncellenemedi');
        showToastNotice('Dosya işlenirken hata oluştu', '#d32f2f');
      });
    }

    // Panel2 güncelle

    function updatePanel2() {
      const panel2Content = document.getElementById('panel2Content');
      panel2Content.innerHTML = "";
      let totalKJ = 0;
      const validGroups = panel2KJBlocks.filter(g => g && g.length > 0 && g.some(line => line && line.trim()));

      emptyAltKajeIndices = [];

      validGroups.forEach((group, index) => {
        totalKJ += group.length;

        const card = document.createElement('div');
        card.className = 'group-frame kj-card';
        card.dataset.blockIndex = String(index + 1);

        const matchingHeadline = panel1Headlines.find(h =>
          h.kjBlock && JSON.stringify(h.kjBlock) === JSON.stringify(group)
        );

        const header = document.createElement('div');
        header.className = 'kj-card-header';

        const metaRow = document.createElement('div');
        metaRow.className = 'kj-card-meta';

        const orderChip = document.createElement('span');
        orderChip.className = 'kj-chip kj-chip-order';
        orderChip.innerText = 'Haber ' + (index + 1);
        metaRow.appendChild(orderChip);

        if (matchingHeadline?.source) {
          const fileName = matchingHeadline.source;
          const sourceChip = document.createElement('span');
          sourceChip.className = 'kj-chip kj-chip-source';
          const isDSF = fileName.toUpperCase().includes('DSF');
          if (isDSF) {
            sourceChip.classList.add('kj-chip-dsf');
            sourceChip.innerText = 'DSF';
          } else {
            const normalizedName = fileName.replace(/\.(pdf|docx)$/i, '');
            const shortName = normalizedName.length > 18 ? normalizedName.slice(0, 15) + '...' : normalizedName;
            sourceChip.innerText = shortName;
          }
          sourceChip.title = 'Kaynak: ' + fileName;
          metaRow.appendChild(sourceChip);
        }

        if (metaRow.childElementCount > 0) {
          header.appendChild(metaRow);
        }

        const titleText = matchingHeadline?.matchHeadline || matchingHeadline?.headline || ('KAJE BLOGU ' + (index + 1));
        const title = document.createElement('div');
        title.className = 'kj-card-title';
        title.innerText = titleText;
        title.title = titleText;
        header.appendChild(title);

        if (matchingHeadline?.headline && matchingHeadline.matchHeadline && matchingHeadline.matchHeadline !== matchingHeadline.headline) {
          const subtitle = document.createElement('div');
          subtitle.className = 'kj-card-subtitle';
          subtitle.innerText = matchingHeadline.headline;
          subtitle.title = matchingHeadline.headline;
          header.appendChild(subtitle);
        }

        card.appendChild(header);

        const body = document.createElement('div');
        body.className = 'kj-card-body';

        let hasEmptyKJ = false;
        group.forEach(line => {
          const pair = document.createElement('div');
          pair.className = 'kj-pair';

          let upperText = line;
          let lowerText = '';

          if (line.includes('|')) {
            const [upper, lower] = line.split('|');
            upperText = (upper || '').trim();
            lowerText = (lower || '').trim();
          } else {
            const parts = splitKJ(line);
            upperText = parts.upper || line;
            lowerText = parts.lower || '';
          }

          const upperEl = document.createElement('div');
          upperEl.className = 'kj-upper';
          upperEl.innerText = upperText;
          pair.appendChild(upperEl);

          if (lowerText && lowerText.trim().length > 0) {
            const lowerEl = document.createElement('div');
            lowerEl.className = 'kj-lower';
            lowerEl.innerText = lowerText;
            pair.appendChild(lowerEl);
          } else {
            pair.classList.add('kj-pair-single');
          }

          if (hasEmptyAltKaje(line)) {
            pair.classList.add('kj-pair-warning', 'empty-alt-kaje-line');
            hasEmptyKJ = true;
          }

          body.appendChild(pair);
        });

        if (hasEmptyKJ) {
          card.classList.add('kj-card-warning', 'empty-alt-kaje');
          emptyAltKajeIndices.push(index);
        }

        card.appendChild(body);
        panel2Content.appendChild(card);
      });

      document.getElementById('panel2Footer').innerText = 'HABER SAYISI: ' + validGroups.length + ' | TOPLAM KAJE SAYISI: ' + totalKJ;
      document.getElementById('panel1Footer').innerText = 'HABER SAYISI: ' + panel1HaberSayisi;
      const panel2Footer = document.getElementById('panel2Footer');
      if (panel2Footer) {
        if (panel1HaberSayisi > 0 && validGroups.length === panel1HaberSayisi) {
          panel2Footer.style.background = '#016B61';
          panel2Footer.style.color = '#fff';
        } else {
          panel2Footer.style.background = '#ef5350';
          panel2Footer.style.color = '#fff';
        }
      }
      if (panel2KJBlocks.length > 0) {
        showToastNotice('KJ bloklari aktarildi', '#2e7d32');
      } else {
        showToastNotice('KJ bulunamadi', '#d32f2f');
      }

      setTimeout(() => {
        if (typeof lucide !== 'undefined' && lucide.createIcons) {
          lucide.createIcons();
        }
      }, 100);
    }


    // Panel3 import
    async function loadPanel3(file) {
      const loadVersion = ++panel3LoadVersion;
      lastPanel3File = file;
      prepareOutputRefresh('Sıralama dosyası işleniyor; XML çıktısı otomatik yenilenecek…');
      panel3Lines = [];
      panel3DisplayRows = [];
      panel3LineOrders = [];
      panel3ResolvedMatches = [];
      const panel3Content = document.getElementById('panel3Content');
      panel3Content.innerHTML = "";
      document.getElementById('panel3Footer').innerText = 'SIRALANAN HABER SAYISI: 0';
      renderFileList(document.getElementById('panel3DosyaAdi'), [file]);

      try {
        let html = '';

        // Dosya tipine göre okuma
        if (file.name.toLowerCase().endsWith('.pdf')) {
          console.log(`📄 ${file.name} (PDF) sıralama olarak işleniyor...`);
          html = await readPDFFile(file);
        } else if (file.name.toLowerCase().endsWith('.docx')) {
          console.log(`📄 ${file.name} (DOCX) sıralama olarak işleniyor...`);
          const arrayBuffer = await file.arrayBuffer();
          const result = await mammoth.convertToHtml({ arrayBuffer });
          html = result.value;
        } else {
          throw new Error(`Desteklenmeyen dosya formatı: ${file.name}`);
        }

        if (loadVersion !== panel3LoadVersion) return;

        const rawLines = extractPanel3LinesFromHtml(html);
        const { newsLines, displayRows, lineOrders } = buildPanel3DisplayRows(rawLines);
        panel3Lines = newsLines;
        panel3DisplayRows = displayRows;
        panel3LineOrders = lineOrders;
        renderPanel3Lines();
        document.getElementById('panel3Footer').innerText = `SIRALANAN HABER SAYISI: ${panel3Lines.length}`;
        updatePanel4();
        performGlobalSearch();
        panel3Content.tabIndex = 0;
        if (!panel3Content.dataset.listenersBound) {
          panel3Content.addEventListener('click', onPanel3Click);
          panel3Content.addEventListener('keydown', onPanel3KeyNav);
          enablePanel3Hover(panel3Content);
          panel3Content.dataset.listenersBound = 'true';
        }
      } catch (error) {
        if (loadVersion !== panel3LoadVersion) return;
        console.error(`❌ ${file.name} işlenirken hata:`, error);
        setAutoVerifyStatus('error', 'Sıralama dosyası işlenemedi; çıktı güncellenemedi');
        showToastNotice('Dosya işlenirken hata oluştu', '#d32f2f');
      }
    }

    // Panel4 oluşturma
    function wordSimilarity(s1, s2) {
      const w1 = s1.toLowerCase().split(/\s+/);
      const w2 = s2.toLowerCase().split(/\s+/);
      if (!w1.length || !w2.length) return 0;
      let match = 0; w1.forEach(word => { if (w2.includes(word)) match++; });
      return match / w1.length;
    }

    function splitKJ(text) {
      const raw = text || "";
      const s = raw.replace(/\s+/g, ' ').trim();
      const dashSeparators = [' — ', ' – ', ' - ', '—', '–', '-'];
      for (const sep of dashSeparators) {
        const idx = s.indexOf(sep);
        if (idx > 0) {
          const upper = s.slice(0, idx).trim();
          const lower = s.slice(idx + sep.length).trim();
          return { upper, lower };
        }
      }
      return { upper: s, lower: '' };
    }



    function normalizeText(str) {
      return (str || "")
        .replace(/[\u2018\u2019\u201a\u201b´]/g, "'")
        .replace(/[\u201c\u201d\u201e]/g, '"')
        .replace(/[\u2013\u2014\u2212]/g, '-')
        .toLocaleLowerCase('tr-TR')
        .replace(/[^a-z0-9çğıöşüıİâêîôû\s-]/g, ' ')
        .replace(/[\s_-]+/g, ' ')
        .trim();
    }

    function escapeHtml(text) {
      return (text || '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;');
    }

    function escapeXmlText(text) {
      return String(text || '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;');
    }

    function formatXmlForDisplay(xmlText) {
      const escaped = escapeHtml(xmlText);
      return escaped.replace(/&lt;(\/?)(([\p{L}0-9_:-]+))(.*?)&gt;/gu, (match, slash, name, nameOnly, attrs) => {
        const attrText = attrs ? `<span class="xml-attr">${attrs}</span>` : '';
        return `<span class="xml-bracket">&lt;${slash}</span><span class="xml-tag">${name}</span>${attrText}<span class="xml-bracket">&gt;</span>`;
      });
    }

    function attachXmlEditableHandlers(el) {
      if (!el || el.dataset.xmlHandlers) return;
      el.dataset.xmlHandlers = 'true';
      el.addEventListener('focus', () => {
        if (el.dataset.rawXml) {
          el.textContent = el.dataset.rawXml;
        }
      });
      el.addEventListener('blur', () => {
        const raw = el.textContent || '';
        el.dataset.rawXml = raw;
        el.innerHTML = formatXmlForDisplay(raw);
      });
    }

    const MATCH_STOPWORDS = new Set([
      've', 'ile', 'da', 'de', 'ya', 'veya', 'ama', 'fakat', 'ancak',
      'bir', 'bu', 'şu', 'o', 'olarak', 'için', 'gibi',
      'mi', 'mı', 'mu', 'mü', 'çok', 'az', 'daha', 'en', 'ise', 'ki',
      // Tek başına ayırt edici olmayan yayın/sıralama ifadeleri.
      'haber', 'tur', 'turu'
    ]);

    const TURKISH_MATCH_SUFFIXES = [
      'larındaki', 'lerindeki', 'larından', 'lerinden', 'larında', 'lerinde',
      'larının', 'lerinin', 'ların', 'lerin', 'ları', 'leri', 'lar', 'ler',
      'ından', 'inden', 'undan', 'ünden'
    ];

    function stemTurkishMatchToken(token) {
      let stem = token || '';
      for (const suffix of TURKISH_MATCH_SUFFIXES) {
        if (stem.endsWith(suffix) && stem.length - suffix.length >= 3) {
          stem = stem.slice(0, -suffix.length);
          break;
        }
      }
      return stem;
    }

    function normalizeHeadlineKey(text) {
      return normalizeText(text).replace(/\s+/g, ' ').trim();
    }

    function tokenizeForMatch(text) {
      return normalizeText(text)
        .split(' ')
        .map(t => t.trim())
        .filter(t => t.length > 1 && !MATCH_STOPWORDS.has(t))
        .map(stemTurkishMatchToken)
        .filter(t => t.length > 1 && !MATCH_STOPWORDS.has(t));
    }

    function jaccardSimilarity(a, b) {
      const aSet = new Set(tokenizeForMatch(a));
      const bSet = new Set(tokenizeForMatch(b));
      if (aSet.size === 0 || bSet.size === 0) return 0;
      let inter = 0; aSet.forEach(w => { if (bSet.has(w)) inter++; });
      const union = aSet.size + bSet.size - inter;
      return inter / union;
    }

    function scoreHeadlineItem(header, item) {
      const normalizedHeader = normalizeHeadlineKey(header);
      const candidates = [item?.headline, item?.matchHeadline]
        .map(text => (text || '').trim())
        .filter(Boolean);
      let bestScore = -1;
      let bestText = '';
      let exactMatch = false;

      for (const candidate of candidates) {
        if (normalizedHeader && normalizedHeader === normalizeHeadlineKey(candidate)) {
          return { score: 1, text: candidate, exactMatch: true };
        }
        const score = jaccardSimilarity(header, candidate);
        if (score > bestScore) {
          bestScore = score;
          bestText = candidate;
        }
      }

      return { score: bestScore, text: bestText, exactMatch };
    }

    /*
     * Sıralamanın tamamını tek seferde çözer. Böylece erken gelen zayıf bir
     * eşleşme, ilerideki tam eşleşmenin haber bloğunu tüketemez.
     */
    function resolvePanel3Matches(headers = panel3Lines, headlineItems = panel1Headlines) {
      const results = new Array(headers.length).fill(null);
      const availableItemIndices = new Set(headlineItems.map((_, index) => index));

      function assign(rowIndex, itemIndex, scored, reused = false) {
        const item = headlineItems[itemIndex];
        results[rowIndex] = {
          item,
          itemIndex,
          score: scored.score,
          text: scored.text,
          exactMatch: scored.exactMatch,
          reused
        };
        if (!reused) availableItemIndices.delete(itemIndex);
      }

      // 1) Bütün tam eşleşmeleri önce ayır.
      headers.forEach((header, rowIndex) => {
        for (const itemIndex of availableItemIndices) {
          const scored = scoreHeadlineItem(header, headlineItems[itemIndex]);
          if (scored.exactMatch) {
            assign(rowIndex, itemIndex, scored);
            return;
          }
        }
      });

      // 2) Kalan satır/haber çiftlerini güven puanına göre global olarak dağıt.
      const fuzzyCandidates = [];
      headers.forEach((header, rowIndex) => {
        if (results[rowIndex]) return;
        availableItemIndices.forEach(itemIndex => {
          const scored = scoreHeadlineItem(header, headlineItems[itemIndex]);
          if (scored.score >= MIN_HEADLINE_MATCH_SCORE) {
            fuzzyCandidates.push({ rowIndex, itemIndex, scored });
          }
        });
      });

      fuzzyCandidates.sort((a, b) =>
        b.scored.score - a.scored.score || a.rowIndex - b.rowIndex || a.itemIndex - b.itemIndex
      );
      fuzzyCandidates.forEach(candidate => {
        if (results[candidate.rowIndex] || !availableItemIndices.has(candidate.itemIndex)) return;
        assign(candidate.rowIndex, candidate.itemIndex, candidate.scored);
      });

      // 3) Sıralamada aynı başlık gerçekten tekrar ediyorsa aynı KJ yeniden kullanılabilir.
      const resolvedByHeader = new Map();
      headers.forEach((header, rowIndex) => {
        const key = normalizeHeadlineKey(header);
        if (results[rowIndex] && key && !resolvedByHeader.has(key)) {
          resolvedByHeader.set(key, results[rowIndex]);
        }
      });
      headers.forEach((header, rowIndex) => {
        if (results[rowIndex]) return;
        const previous = resolvedByHeader.get(normalizeHeadlineKey(header));
        if (!previous) return;
        results[rowIndex] = { ...previous, reused: true };
      });

      return results;
    }

    let selectedPanel3Index = -1;
    function clearHighlights() {
      document.querySelectorAll('#panel1Content .word-wrapper.highlight').forEach(e => e.classList.remove('highlight'));
      document.querySelectorAll('#panel1Content .panel1-group.highlight').forEach(e => e.classList.remove('highlight'));
      document.querySelectorAll('#panel2Content .group-frame.highlight').forEach(e => e.classList.remove('highlight'));
      document.querySelectorAll('#panel3Content .highlight').forEach(e => e.classList.remove('highlight'));
      document.querySelectorAll('#panel4Content .group-frame.highlight').forEach(e => e.classList.remove('highlight'));
    }

    function findPanel2IndexByHeadlineItem(item) {
      if (!item || !item.kjBlock) return -1;
      const target = JSON.stringify(item.kjBlock);
      return panel2KJBlocks.findIndex(g => JSON.stringify(g) === target);
    }
    function selectPanel3Index(i) {
      selectedPanel3Index = i;
      clearHighlights();
      let bestIdx = -1;
      const resolvedMatch = panel3ResolvedMatches[i];
      if (resolvedMatch?.item) {
        bestIdx = findPanel2IndexByHeadlineItem(resolvedMatch.item);
      }

      const p2Blocks = document.querySelectorAll('#panel2Content .group-frame');
      if (bestIdx >= 0 && p2Blocks[bestIdx]) {
        p2Blocks[bestIdx].classList.add('highlight');
        p2Blocks[bestIdx].scrollIntoView({ block: 'center' });
      }

      if (bestIdx >= 0 && panel2GroupToPanel1GroupEl[bestIdx]) {
        panel2GroupToPanel1GroupEl[bestIdx].classList.add('highlight');
        panel2GroupToPanel1GroupEl[bestIdx].scrollIntoView({ block: 'center' });
      }
      const p4Blocks = document.querySelectorAll('#panel4Content .group-frame');
      const p4Idx = i + 1;
      if (p4Blocks[p4Idx]) {
        p4Blocks[p4Idx].classList.add('highlight');
        p4Blocks[p4Idx].scrollIntoView({ block: 'center' });
      }
      
      // Focus on the selected item in panel3
      const activeItem = document.querySelector(`#panel3Content .ranking-item[data-line-index="${i}"]`);
      if (activeItem) {
        activeItem.classList.add('highlight');
        activeItem.scrollIntoView({ block: 'center', behavior: 'smooth' });
        if (typeof activeItem.focus === 'function') {
          activeItem.focus();
        }
      }
    }
    function onPanel3KeyNav(e) {
      if (!panel3Lines || panel3Lines.length === 0) return;
      if (e.key === 'ArrowDown') {
        e.preventDefault(); if (selectedPanel3Index < panel3Lines.length - 1) selectPanel3Index(selectedPanel3Index + 1);
      } else if (e.key === 'ArrowUp') {
        e.preventDefault(); if (selectedPanel3Index > 0) selectPanel3Index(selectedPanel3Index - 1);
      }
    }
    function onPanel3Click(e) {
      const rankingItem = e.target.closest('.ranking-item');
      if (rankingItem && rankingItem.dataset.lineIndex) {
        selectPanel3Index(parseInt(rankingItem.dataset.lineIndex, 10));
        return;
      }
      if (rankingItem && rankingItem.classList.contains('ranking-item-transition')) {
        return;
      }
      const sel = window.getSelection();
      const clickedText = ((sel && sel.anchorNode && sel.anchorNode.parentElement) ? sel.anchorNode.parentElement.innerText : (e.target.innerText || '')).trim();
      if (!clickedText) return;
      let idx = panel3Lines.findIndex(l => l.trim() === clickedText);
      if (idx === -1) {
        let best = 0; let bestIdx = -1;
        panel3Lines.forEach((l, i) => { const s = jaccardSimilarity(clickedText, l); if (s > best) { best = s; bestIdx = i; } });
        if (best >= 0.3) idx = bestIdx;
      }
      if (idx >= 0) selectPanel3Index(idx);
    }

    let panel3HoverEl = null;
    function enablePanel3Hover(container) {
      container.addEventListener('mousemove', e => {
        const el = e.target.closest('.ranking-item');
        if (panel3HoverEl === el) return;
        if (panel3HoverEl) { panel3HoverEl.classList.remove('hover-green'); panel3HoverEl = null; }
        if (el && container.contains(el)) {
          el.classList.add('hover-green');
          panel3HoverEl = el;
        }
      });
      container.addEventListener('mouseleave', () => {
        if (panel3HoverEl) { panel3HoverEl.classList.remove('hover-green'); panel3HoverEl = null; }
      });
    }

    function extractPanel3LinesFromHtml(html) {
      const tempDiv = document.createElement('div');
      tempDiv.innerHTML = html;
      const selectors = 'p, li, h1, h2, h3, h4, h5, h6';
      const lines = [];
      tempDiv.querySelectorAll(selectors).forEach(node => {
        const text = (node.textContent || '').replace(/\s+/g, ' ').trim();
        if (!text) return;
        lines.push(text);
      });
      if (lines.length === 0) {
        return (tempDiv.textContent || '')
          .split(/\r?\n/)
          .map(line => line.trim())
          .filter(Boolean);
      }
      return lines;
    }

    function buildPanel3DisplayRows(rawLines) {
      const displayRows = [];
      const newsLines = [];
      const lineOrders = [];

      rawLines.forEach(raw => {
        const match = raw.match(/^(\d+)[\.\-]\s*(.*)$/);
        const order = match ? match[1] : String(displayRows.length + 1);
        const remainder = match ? match[2] : raw;

        if (!remainder || !remainder.trim()) {
          displayRows.push({ order, isTransition: true });
          return;
        }

        const text = remainder.trim();
        const newsIndex = newsLines.length;
        newsLines.push(text);
        lineOrders.push(order);
        displayRows.push({
          order,
          text,
          newsIndex,
          isTransition: false
        });
      });

      return { newsLines, displayRows, lineOrders };
    }

    function renderPanel3Lines() {
      const panel3Content = document.getElementById('panel3Content');
      if (!panel3Content) return;
      panel3Content.innerHTML = "";

      if (!panel3DisplayRows || panel3DisplayRows.length === 0) {
        const emptyState = document.createElement('div');
        emptyState.className = 'ranking-empty';
        emptyState.innerText = 'Sıralama dosyası yüklenmedi.';
        panel3Content.appendChild(emptyState);
        return;
      }

      const list = document.createElement('div');
      list.className = 'ranking-list';

      panel3DisplayRows.forEach(row => {
        const item = document.createElement('div');
        item.className = 'ranking-item';

        const order = document.createElement('span');
        order.className = 'ranking-index';
        order.innerText = row.order ? `${row.order}.` : '';
        item.appendChild(order);

        if (row.isTransition) {
          item.classList.add('ranking-item-transition');
          item.setAttribute('role', 'note');
          const text = document.createElement('span');
          text.className = 'ranking-text ranking-transition-text';
          text.innerText = 'Geçiş var - Bu sırada haber yok';
          item.appendChild(text);
        } else {
          item.dataset.lineIndex = String(row.newsIndex);
          item.tabIndex = 0;
          item.setAttribute('role', 'button');

          const text = document.createElement('span');
          text.className = 'ranking-text';
          text.innerText = row.text.trim();
          item.appendChild(text);

          item.addEventListener('click', () => selectPanel3Index(row.newsIndex));
          item.addEventListener('keydown', (ev) => {
            if (ev.key === 'Enter' || ev.key === ' ') {
              ev.preventDefault();
              selectPanel3Index(row.newsIndex);
            }
          });
        }
        list.appendChild(item);
      });

      panel3Content.appendChild(list);
    }

    function markMissingXmlBlock(groupDiv, displayOrder, header, panel3Index) {
      groupDiv.classList.add('xml-missing-block');
      groupDiv.title = 'Çift tıklayarak manuel KJ ekleyin';
      groupDiv.innerText = `${displayOrder}. HABER BULUNAMADI = ${header}\n\nÇift tıklayarak manuel ekleyin\n\n\n\n\n`;
      missingIndices.push(panel3Index);
      groupDiv.addEventListener('dblclick', function () {
        openKJModal(this, displayOrder);
      });
    }

    function updatePanel4() {
      const panel4Content = document.getElementById('panel4Content');
      panel4Content.innerHTML = "";
      const dateStr = new Date().toISOString().slice(0, 10);
      const timeStr = new Date().toTimeString().slice(0, 8);

      const topDiv = document.createElement('div'); topDiv.className = 'group-frame xml-block xml-block-header';
      topDiv.style.color = 'var(--text-primary)'; topDiv.style.fontWeight = 'normal';
      topDiv.contentEditable = 'false';
      topDiv.tabIndex = -1;
      topDiv.style.pointerEvents = 'none';
      const headerXml = `<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bulletin>\n<id>${TEMPLATE_ID}</id>\n<date>${dateStr}</date>\n<type>${TEMPLATE_TYPE}</type>\n<bulletin>${timeStr}</bulletin>\n<items>\n\n\n`;
      topDiv.dataset.rawXml = headerXml;
      topDiv.innerHTML = formatXmlForDisplay(headerXml);
      panel4Content.appendChild(topDiv);

      let actualCount = 0;
      missingIndices = []; // Reset global array
      panel3ResolvedMatches = resolvePanel3Matches();

      panel3Lines.forEach((header, index) => {
        const resolvedMatch = panel3ResolvedMatches[index];
        const matchedGroup = resolvedMatch?.item?.kjBlock || null;
        if (resolvedMatch) {
          const matchMethod = resolvedMatch.exactMatch
            ? 'Tam başlık eşleşmesi'
            : `Benzer başlık eşleşmesi (skor: ${resolvedMatch.score.toFixed(2)})`;
          const reuseNote = resolvedMatch.reused ? ' | tekrarlanan sıralama başlığı' : '';
          console.log(`✓ "${header}" → "${resolvedMatch.text}" | ${matchMethod}${reuseNote}`);
        } else {
          console.log(`⚠ "${header}" → Güvenilir başlık eşleşmesi bulunamadı.`);
        }
        const groupDiv = document.createElement('div');
        groupDiv.className = 'group-frame xml-block xml-block-editable';
        groupDiv.dataset.panel3Index = String(index);
        groupDiv.style.marginTop = '1em';
        groupDiv.contentEditable = true;
        groupDiv.style.fontWeight = 'normal';
        groupDiv.tabIndex = 0;
        groupDiv.spellcheck = false;

        const displayOrder = panel3LineOrders[index] || String(index + 1);
        if (matchedGroup) {
          let xmlGroup = "";
          const validLines = matchedGroup.filter(line => {
            const trimmed = (line || '').trim();
            // Boş satırları, çok kısa satırları ve sadece noktalama içerenleri filtrele
            return trimmed &&
                   trimmed.length > 3 &&
                   /[a-zA-ZçÇğĞıİöÖşŞüÜ]/.test(trimmed);
          });

          validLines.forEach(line => {
            let parts;
            if (line.includes('|')) {
              const [u, l] = line.split('|');
              parts = { upper: (u || '').trim(), lower: (l || '').trim() };
            } else {
              parts = splitKJ(line);
            }
            const upper = parts.upper || line;
            const lower = parts.lower || '';

            // KRİTİK: ALT_KJ boşsa KJ'yi ASLA ekleme!
            // Upper ve Lower KJ'nin ikisinin de anlamlı olduğundan emin ol
            if (upper && upper.trim().length > 3 && /[a-zA-ZçÇğĞıİöÖşŞüÜ]/.test(upper) &&
                lower && lower.trim().length > 3 && /[a-zA-ZçÇğĞıİöÖşŞüÜ]/.test(lower)) {
              xmlGroup += `<news>\n<no>${displayOrder}</no>\n<ÜST_KJ>${escapeXmlText(upper)}</ÜST_KJ>\n<ALT_KJ>${escapeXmlText(lower)}</ALT_KJ>\n</news>\n`;
            }
          });
          if (xmlGroup.trim()) {
            actualCount++; // Sadece geçerli XML varsa sayıyı artır
            const rawXml = xmlGroup + "\n\n\n\n\n";
            groupDiv.dataset.rawXml = rawXml;
            groupDiv.innerHTML = formatXmlForDisplay(rawXml);
            attachXmlEditableHandlers(groupDiv);
          } else {
            markMissingXmlBlock(groupDiv, displayOrder, header, index);
          }
        } else {
          markMissingXmlBlock(groupDiv, displayOrder, header, index);
        }
        panel4Content.appendChild(groupDiv);
      });

      // Eksik haberleri göster ve otomatik scroll
      if (missingIndices.length > 0) {
        // İlk eksik habere scroll yap
        setTimeout(() => {
          const panel4Content = document.getElementById('panel4Content');
          panel4Content.querySelector('.xml-missing-block')?.scrollIntoView({ block: 'center', behavior: 'smooth' });
        }, 300);
      }

      const bottomDiv = document.createElement('div'); bottomDiv.className = 'group-frame xml-block xml-block-footer';
      bottomDiv.style.fontWeight = 'normal';
      bottomDiv.contentEditable = 'false';
      bottomDiv.tabIndex = -1;
      const footerXml = "</items>\n</bulletin>";
      bottomDiv.dataset.rawXml = footerXml;
      bottomDiv.innerHTML = formatXmlForDisplay(footerXml);
      panel4Content.appendChild(bottomDiv);
      document.getElementById('panel4Footer').innerText = `SIRALANAN KAJE SAYISI: ${actualCount}`;
      const footer = document.getElementById('panel4Footer');

      // Raporu güncelle (global missingIndices'e ata)
      window.missingIndices = missingIndices;
      updateReport(panel3Lines.length, actualCount, missingIndices.length, emptyAltKajeIndices.length);

      if (actualCount === panel3Lines.length) {
        showToastNotice("Tüm haberler aktarıldı", '#016B61');
        footer.style.background = '#016B61';
        footer.style.color = '#fff';
      } else {
        const missing = Math.max(0, panel3Lines.length - actualCount);
        showToastNotice(`${missing} haber bulunamadı`, '#ef5350');
        footer.style.background = '#ef5350';
        footer.style.color = '#fff';
      }
      performGlobalSearch();
      scheduleAutomaticVerification();
    }

    // Toggle missing blocks in panel 4
    let showOnlyMissing = false;
    const toggleBtn = document.getElementById('toggleMissingBtn');
    if (toggleBtn) {
      toggleBtn.addEventListener('click', () => {
        showOnlyMissing = !showOnlyMissing;
        const blocks = document.querySelectorAll('#panel4Content .group-frame');
        blocks.forEach((b, idx) => {
          if (idx === 0 || idx === blocks.length - 1) return;
          const isMissing = b.classList.contains('xml-missing-block');
          b.style.display = showOnlyMissing ? (isMissing ? 'block' : 'none') : 'block';
        });
      });
    }

    // Gezinme Fonksiyonlari
    function navigateToNextMissing() {
      if (missingIndices.length === 0) {
        showToastNotice('Eksik kaje bulunamadi', '#4CAF50');
        return;
      }

      currentMissingIndex = (currentMissingIndex + 1) % missingIndices.length;
      const panel3LineIndex = missingIndices[currentMissingIndex];

      document.querySelectorAll('.highlight-missing').forEach(e => e.classList.remove('highlight-missing'));
      const targetItem = document.querySelector(`#panel3Content .ranking-item[data-line-index="${panel3LineIndex}"]`);

      if (targetItem) {
        targetItem.classList.add('highlight-missing');
        targetItem.scrollIntoView({ block: 'center', behavior: 'smooth' });
        const preview = panel3Lines[panel3LineIndex]?.substring(0, 30) || '';
        const displayOrder = panel3LineOrders[panel3LineIndex] || panel3LineIndex + 1;
        showToastNotice(`Eksik kaje ${currentMissingIndex + 1}/${missingIndices.length} (${displayOrder}.): "${preview}"...`, '#f44336');
        console.log(`Eksik kaje bulundu: "${panel3Lines[panel3LineIndex]}" (satir ${panel3LineIndex})`);
      } else {
        console.warn(`Eksik kaje elementi bulunamadi: "${panel3Lines[panel3LineIndex]}"`);
        showToastNotice(`Eksik kaje ${currentMissingIndex + 1}/${missingIndices.length} - Element bulunamadi`, '#f44336');
      }
    }

    function navigateToNextEmpty() {
      if (emptyAltKajeIndices.length === 0) {
        showToastNotice('Boş alt kaje bulunamadı', '#4CAF50');
        return;
      }
      currentEmptyIndex = (currentEmptyIndex + 1) % emptyAltKajeIndices.length;
      const index = emptyAltKajeIndices[currentEmptyIndex];

      // Panel 2'de highlight ve scroll
      const panel2Content = document.getElementById('panel2Content');
      const allWrappers = panel2Content.querySelectorAll('.kj-card');
      if (allWrappers[index]) {
        // Önceki highlight'ları temizle
        document.querySelectorAll('.highlight-empty').forEach(e => e.classList.remove('highlight-empty'));
        allWrappers[index].classList.add('highlight-empty');
        allWrappers[index].scrollIntoView({ block: 'center', behavior: 'smooth' });
        showToastNotice(`Boş alt kaje ${currentEmptyIndex + 1}/${emptyAltKajeIndices.length}`, '#ff9800');
      }
    }

    // Event Listeners
    document.getElementById('haberDosyasiBtn').addEventListener('click', () => { const input = document.createElement('input'); input.type = 'file'; input.accept = '.docx'; input.multiple = true; input.onchange = e => loadPanel1(e.target.files); input.click(); });
    document.getElementById('panel1Placeholder').addEventListener('click', () => { const input = document.createElement('input'); input.type = 'file'; input.accept = '.docx'; input.multiple = true; input.onchange = e => loadPanel1(e.target.files); input.click(); });
    document.getElementById('siralamayiAlBtn').addEventListener('click', () => { const input = document.createElement('input'); input.type = 'file'; input.accept = '.docx'; input.onchange = e => { if (e.target.files[0]) loadPanel3(e.target.files[0]); }; input.click(); });
    document.getElementById('panel3Placeholder').addEventListener('click', () => { const input = document.createElement('input'); input.type = 'file'; input.accept = '.docx'; input.onchange = e => { if (e.target.files[0]) loadPanel3(e.target.files[0]); }; input.click(); });

    // Yenileme butonu
    document.getElementById('refreshBtn').addEventListener('click', () => {
      location.reload();
    });

    // Rapor butonları
    document.getElementById('reportMissing').addEventListener('click', navigateToNextMissing);
    document.getElementById('reportEmpty').addEventListener('click', navigateToNextEmpty);

    // Drag & Drop
    function preventDefaults(e) { e.preventDefault(); e.stopPropagation(); }
    ['dragenter', 'dragover', 'dragleave', 'drop'].forEach(evt => {
      ['panel1Placeholder', 'panel3Placeholder'].forEach(id => {
        const el = document.getElementById(id);
        el.addEventListener(evt, preventDefaults, false);
      });
    });
    function highlight(el) { el.style.borderColor = 'var(--text-primary)'; }
    function unhighlight(el) { el.style.borderColor = 'var(--border-color)'; }
    ['dragenter', 'dragover'].forEach(evt => {
      ['panel1Placeholder', 'panel3Placeholder'].forEach(id => {
        const el = document.getElementById(id);
        el.addEventListener(evt, () => highlight(el), false);
      });
    });
    ['dragleave', 'drop'].forEach(evt => {
      ['panel1Placeholder', 'panel3Placeholder'].forEach(id => {
        const el = document.getElementById(id);
        el.addEventListener(evt, () => unhighlight(el), false);
      });
    });
    document.getElementById('panel1Placeholder').addEventListener('drop', (e) => {
      const dt = e.dataTransfer; const files = dt.files; if (files && files.length) { loadPanel1(files); }
    });
    document.getElementById('panel3Placeholder').addEventListener('drop', (e) => {
      const dt = e.dataTransfer; const files = dt.files; if (files && files[0]) { loadPanel3(files[0]); }
    });

    // Copy & Print & Download
    function copyPanel(id, btn) { navigator.clipboard.writeText(document.getElementById(id).innerText); showTooltip("Metin Kopyalandı", btn); }
    function printPanel(id) {
      const content = document.getElementById(id).innerHTML;
      const printWindow = window.open('', '_blank', 'width=900,height=700');

      if (printWindow) {
        const printContent = `
            <!DOCTYPE html>
            <html lang="tr">
            <head>
                <meta charset="UTF-8">
                <title>REHBER TV - Kaje Sıralama Uygulaması</title>
                <style>
                    body {
                        font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
                        margin: 20px;
                        line-height: 1.6;
                        color: #333;
                        background: #f9f9f9;
                    }
                    .print-header {
                        text-align: right;
                        font-weight: bold;
                        margin-bottom: 20px;
                        border-bottom: 2px solid #667eea;
                        padding-bottom: 10px;
                    }
                    .print-content {
                        background: white;
                        padding: 20px;
                        border-radius: 8px;
                    }
                    .group-frame {
                        padding: 5px;
                        margin-bottom: 10px;
                        background: #fff;
                        white-space: pre-wrap;
                    }
                    .word-wrapper {
                        padding: 5px;
                        margin-bottom: 15px;
                        background: #fff;
                    }
                    @media print {
                        body { margin: 0; background: white; }
                    }
                </style>
            </head>
            <body>
                <div class="print-header">ozcelikcode - ${new Date().toLocaleString('tr-TR')}</div>
                <div class="print-content">${content}</div>
            </body>
            </html>
        `;

        printWindow.document.write(printContent);
        printWindow.document.close();

        printWindow.onload = function () {
          setTimeout(() => {
            printWindow.print();
            setTimeout(() => {
              printWindow.close();
            }, 2000);
          }, 500);
        };
      } else {
        alert('Yazdırma penceresi açılamadı. Lütfen popup engelleyicisini kapatın.');
      }
    }

    function downloadWord(id) {
      const content = document.getElementById(id).innerHTML;
      const wordContent = `
        <!DOCTYPE html>
        <html xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:w="urn:schemas-microsoft-com:office:word" xmlns="http://www.w3.org/TR/REC-html40">
        <head>
            <meta charset="UTF-8">
            <title>REHBER TV - Kaje Sıralama Uygulaması</title>
            <style>
                body {
                    font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
                    margin: 20px;
                    line-height: 1.6;
                    color: #333;
                }
                .header {
                    text-align: right;
                    font-weight: bold;
                    margin-bottom: 20px;
                    border-bottom: 2px solid #667eea;
                    padding-bottom: 10px;
                }
                .content {
                    background: white;
                    padding: 20px;
                }
                .group-frame {
                    padding: 5px;
                    margin-bottom: 10px;
                    white-space: pre-wrap;
                    page-break-inside: avoid;
                }
                .word-wrapper {
                    padding: 5px;
                    margin-bottom: 15px;
                    page-break-inside: avoid;
                }
            </style>
        </head>
        <body>
            <div class="header">ozcelikcode - ${new Date().toLocaleString('tr-TR')}</div>
            <div class="content">${content}</div>
        </body>
        </html>
    `;

      const blob = new Blob([wordContent], { type: 'application/msword' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `Haberler_${new Date().toISOString().slice(0, 10)}.docx`;
      a.style.display = 'none';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      showTooltip("Word Dosyası İndirildi", event.target);
    }

    function copyPanel4Content(btn) {
      const panel4Content = document.getElementById('panel4Content');
      let copyText = [];
      panel4Content.querySelectorAll('.group-frame').forEach(block => {
        const lines = block.innerText.split(/\r?\n\n\n\n/);
        lines.forEach(line => { if (!line.includes('HABER BULUNAMADI')) copyText.push(line); });
        copyText.push('');
      });
      navigator.clipboard.writeText(copyText.join('\n'));
      showTooltip("Metin Kopyalandı", btn);
    }

    function savePanel4Content() {
      const panel4Content = document.getElementById('panel4Content');
      const blocks = Array.from(panel4Content.querySelectorAll('.group-frame'));
      const cleaned = blocks.filter(b => !b.innerText.includes('HABER BULUNAMADI'));
      let parts = [];
      cleaned.forEach((block, i) => {
        const trimmed = block.innerText.replace(/\s+$/, '');
        if (i === 0) {
          parts.push(trimmed, '\n\n\n');
        } else if (i === cleaned.length - 1) {
          parts.push(trimmed);
        } else {
          parts.push(trimmed, '\n\n\n');
        }
      });

      const content = parts.join('');
      const blob = new Blob([content], { type: 'text/xml;charset=utf-8' });
      const url = URL.createObjectURL(blob);

      const fileName = "Haberler.xml";

      const a = document.createElement('a');
      a.href = url;
      a.download = fileName;
      a.style.display = 'none';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);

      showTooltip("XML Dosyası Kaydedildi", event.target);
    }

    document.getElementById('panel1CopyBtn').onclick = function () { copyPanel('panel1Content', this); };
    document.getElementById('panel2CopyBtn').onclick = function () { copyPanel('panel2Content', this); };
    document.getElementById('panel3CopyBtn').onclick = function () { copyPanel('panel3Content', this); };
    document.getElementById('panel4CopyBtn').onclick = function () { copyPanel4Content(this); };
    document.getElementById('panel1PrintBtn').onclick = function () { printPanel('panel1Content'); };
    document.getElementById('panel2PrintBtn').onclick = function () { printPanel('panel2Content'); };
    document.getElementById('panel3PrintBtn').onclick = function () { printPanel('panel3Content'); };
    document.getElementById('panel4PrintBtn').onclick = function () { printPanel('panel4Content'); };
    document.getElementById('panel1DownloadBtn').onclick = function () { downloadWord('panel1Content'); };
    document.getElementById('panel2DownloadBtn').onclick = function () { downloadWord('panel2Content'); };
    document.getElementById('panel3DownloadBtn').onclick = function () { downloadWord('panel3Content'); };
    const exportBtn = document.getElementById('exportBtn');
    if (exportBtn) {
      exportBtn.onclick = function () { savePanel4Content(); };
    }

    function createAutomaticTemplateId() {
      const maxValue = 100000;
      if (window.crypto?.getRandomValues) {
        const value = new Uint32Array(1);
        window.crypto.getRandomValues(value);
        return String(value[0] % maxValue).padStart(5, '0');
      }
      return String(Date.now() % maxValue).padStart(5, '0');
    }

    const TEMPLATE_ID = createAutomaticTemplateId();
    localStorage.removeItem('template_id');
    let TEMPLATE_TYPE = localStorage.getItem('template_type') || 'NEWS';
    let TEMPLATE_TIME_FMT = localStorage.getItem('template_time_fmt') || 'HH:mm:ss';
    document.getElementById('settings').onclick = function () {
      const existing = document.getElementById('settingsMenu');
      if (existing) { existing.remove(); return; }
      const settingsMenu = document.createElement('div');
      settingsMenu.id = 'settingsMenu';
      settingsMenu.style.position = 'absolute';
      settingsMenu.style.top = this.offsetTop + 50 + 'px';
      settingsMenu.style.right = '20px';
      settingsMenu.style.padding = '16px';
      settingsMenu.style.zIndex = 1000;
      settingsMenu.style.width = '220px';
      settingsMenu.style.maxHeight = '320px';
      settingsMenu.style.overflowY = 'auto';

      const tmplLabel = document.createElement('div'); tmplLabel.style.fontSize = '12px'; tmplLabel.style.margin = '4px 0'; tmplLabel.style.color = 'var(--text-primary)'; tmplLabel.innerText = 'Şablon Ayarları'; settingsMenu.appendChild(tmplLabel);
      const typeInput = document.createElement('input'); typeInput.placeholder = 'Type'; typeInput.value = TEMPLATE_TYPE; typeInput.style.width = '100%'; typeInput.style.margin = '4px 0';
      const timeInput = document.createElement('input'); timeInput.placeholder = 'Saat Formatı'; timeInput.value = TEMPLATE_TIME_FMT; timeInput.style.width = '100%'; timeInput.style.margin = '4px 0';
      const saveBtn = document.createElement('button'); saveBtn.innerText = 'Kaydet'; saveBtn.style.display = 'block'; saveBtn.style.width = '100%'; saveBtn.style.margin = '12px 0 0 0';
      saveBtn.onclick = function () {
        TEMPLATE_TYPE = typeInput.value || TEMPLATE_TYPE; localStorage.setItem('template_type', TEMPLATE_TYPE);
        TEMPLATE_TIME_FMT = timeInput.value || TEMPLATE_TIME_FMT; localStorage.setItem('template_time_fmt', TEMPLATE_TIME_FMT);
        if (panel3Lines.length > 0) updatePanel4();
        settingsMenu.remove();
        document.removeEventListener('click', onDocClick, true);
        document.removeEventListener('keydown', onEsc, true);
      };
      settingsMenu.appendChild(typeInput); settingsMenu.appendChild(timeInput); settingsMenu.appendChild(saveBtn);

      const hr3 = document.createElement('hr'); hr3.style.margin = '12px 0'; hr3.style.border = 'none'; hr3.style.borderTop = '1px solid var(--border-color)'; settingsMenu.appendChild(hr3);
      const tips = document.createElement('div'); tips.style.fontSize = '11px'; tips.style.lineHeight = '1.4'; tips.style.color = 'var(--text-secondary)'; tips.innerText = 'Kısayollar:\nCtrl+P Yazdır\nCtrl+S Kaydet\nCtrl+C Kopyala'; settingsMenu.appendChild(tips);
      document.body.appendChild(settingsMenu);

      function onDocClick(e) {
        const menu = document.getElementById('settingsMenu');
        if (!menu) { document.removeEventListener('click', onDocClick, true); return; }
        const settingsBtn = document.getElementById('settings');
        if (menu.contains(e.target) || settingsBtn.contains(e.target)) return;
        menu.remove();
        document.removeEventListener('click', onDocClick, true);
        document.removeEventListener('keydown', onEsc, true);
      }
      function onEsc(e) { if (e.key === 'Escape') { const menu = document.getElementById('settingsMenu'); if (menu) { menu.remove(); } document.removeEventListener('click', onDocClick, true); document.removeEventListener('keydown', onEsc, true); } }
      setTimeout(() => { document.addEventListener('click', onDocClick, true); document.addEventListener('keydown', onEsc, true); }, 0);
    };

    // Global live search. Kartların içeriğini değiştirmez; XML düzenleme düğümleri korunur.
    const globalSearch = document.getElementById('globalSearch');
    const SEARCH_TARGET_SELECTORS = [
      '#panel1Content .panel1-card',
      '#panel2Content .kj-card',
      '#panel3Content .ranking-item',
      '#panel4Content .xml-block-editable'
    ];
    let searchAnimationFrame = 0;

    function normalizeSearchText(value) {
      return (value || '').toLocaleLowerCase('tr-TR').replace(/\s+/g, ' ').trim();
    }

    function performGlobalSearch() {
      if (!globalSearch) return;
      const searchText = normalizeSearchText(globalSearch.value);
      let matchCount = 0;

      document.querySelectorAll(SEARCH_TARGET_SELECTORS.join(',')).forEach(item => {
        const isMatch = !searchText || normalizeSearchText(item.textContent).includes(searchText);
        item.classList.toggle('search-filtered-out', !isMatch);
        item.classList.toggle('search-result', Boolean(searchText) && isMatch);
        if (searchText && isMatch) matchCount++;
      });

      globalSearch.dataset.resultCount = String(matchCount);
      globalSearch.setAttribute('aria-label', searchText
        ? `${matchCount} eşleşme bulundu`
        : 'Tüm panellerde ara');
    }

    function queueGlobalSearch() {
      cancelAnimationFrame(searchAnimationFrame);
      searchAnimationFrame = requestAnimationFrame(performGlobalSearch);
    }

    if (globalSearch) {
      globalSearch.addEventListener('input', queueGlobalSearch);
      globalSearch.addEventListener('search', queueGlobalSearch);
    }

    // Export TXT and CSV
    function exportPanel4AsTxt() {
      const panel4Content = document.getElementById('panel4Content');
      let lines = [];
      panel4Content.querySelectorAll('.group-frame').forEach((block, idx, arr) => {
        if (idx === 0 || idx === arr.length - 1) return;
        const t = block.innerText.trim();
        if (!t.includes('HABER BULUNAMADI')) lines.push(t);
      });
      const blob = new Blob([lines.join('\n\n')], { type: 'text/plain;charset=utf-8' });
      const url = URL.createObjectURL(blob); const a = document.createElement('a'); a.href = url; a.download = 'Haberler.txt'; document.body.appendChild(a); a.click(); document.body.removeChild(a); URL.revokeObjectURL(url);
    }
    function exportPanel4AsCsv() {
      const panel4Content = document.getElementById('panel4Content');
      let rows = ['no,UST_KJ,ALT_KJ']; let no = 1;
      panel4Content.querySelectorAll('.group-frame').forEach((block, idx, arr) => {
        if (idx === 0 || idx === arr.length - 1) return;
        const t = block.innerText.trim();
        if (t.includes('HABER BULUNAMADI')) return;
        const matches = t.match(/<news>[\s\S]*?<no>(.*?)<\/no>[\s\S]*?<ÜST_KJ>([\s\S]*?)<\/ÜST_KJ>[\s\S]*?<ALT_KJ>([\s\S]*?)<\/ALT_KJ>[\s\S]*?<\/news>/g);
        if (matches) {
          matches.forEach(m => {
            const noVal = (m.match(/<no>(.*?)<\/no>/) || [])[1] || no;
            const u = ((m.match(/<ÜST_KJ>([\s\S]*?)<\/ÜST_KJ>/) || [])[1] || '').replace(/\n/g, ' ').replace(/"/g, '""');
            const l = ((m.match(/<ALT_KJ>([\s\S]*?)<\/ALT_KJ>/) || [])[1] || '').replace(/\n/g, ' ').replace(/"/g, '""');
            rows.push(`${noVal},"${u}","${l}"`);
            no++;
          });
        }
      });
      const blob = new Blob([rows.join('\n')], { type: 'text/csv;charset=utf-8' });
      const url = URL.createObjectURL(blob); const a = document.createElement('a'); a.href = url; a.download = 'Haberler.csv'; document.body.appendChild(a); a.click(); document.body.removeChild(a); URL.revokeObjectURL(url);
    }
    const exportTxtBtn = document.getElementById('exportTxtBtn');
    const exportCsvBtn = document.getElementById('exportCsvBtn');

    // AI Check Modal
    const GEMINI_API_KEY = 'AIzaSyACgeRCOAJEVOecaEmXgaRhVDz40gHN_zI';
    const GEMINI_API_URL = 'https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash-exp:generateContent';

    let aiErrors = [];
    let aiAcceptedCount = 0;
    let aiRejectedCount = 0;

    async function openAICheckModal() {
      if (!panel3Lines || panel3Lines.length === 0) {
        showToastNotice("Önce sıralama yapın", '#ef5350');
        return;
      }

      document.getElementById('aiCheckModal').classList.add('active');
      document.getElementById('aiCheckBody').innerHTML = `
    <div class="ai-check-loading">
      <div class="ai-check-spinner"></div>
      Yapay zeka metinleri analiz ediyor...
    </div>
  `;

      aiErrors = [];
      aiAcceptedCount = 0;
      aiRejectedCount = 0;
      updateAIStats();

      // Collect all KJ texts from panel4
      const panel4Content = document.getElementById('panel4Content');
      const blocks = Array.from(panel4Content.querySelectorAll('.group-frame'));

      let allKJTexts = [];
      blocks.forEach((block, idx) => {
        if (idx === 0 || idx === blocks.length - 1) return; // Skip XML header/footer

        const text = block.innerText;
        if (text.includes('HABER BULUNAMADI')) return;

        // Extract news number from XML
        const noMatch = text.match(/<no>(\d+)<\/no>/);
        const newsNo = noMatch ? noMatch[1] : idx;

        // Get title from panel3Lines (sıralama dosyası)
        const newsTitle = panel3Lines && panel3Lines[idx - 1] ? panel3Lines[idx - 1].trim() : 'Başlık bilgisi yok';

        // Extract KJ texts from XML
        const matches = text.matchAll(/<ÜST_KJ>([\s\S]*?)<\/ÜST_KJ>[\s\S]*?<ALT_KJ>([\s\S]*?)<\/ALT_KJ>/g);
        for (const match of matches) {

          const upperKJ = match[1].trim();
          const lowerKJ = match[2].trim();

          if (upperKJ) {
            allKJTexts.push({
              newsNo: newsNo,
              title: newsTitle,
              type: 'ÜST_KJ',
              text: upperKJ,
              blockIndex: idx
            });
          }
          if (lowerKJ) {
            allKJTexts.push({
              newsNo: newsNo,
              title: newsTitle,
              type: 'ALT_KJ',
              text: lowerKJ,
              blockIndex: idx
            });
          }
        }
      });

      if (allKJTexts.length === 0) {
        document.getElementById('aiCheckBody').innerHTML = `
      <div class="ai-no-errors">
        <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z"></path>
        </svg>
        <div class="ai-no-errors-title">Kontrol Edilecek Metin Bulunamadı</div>
        <div class="ai-no-errors-text">Panel 4'te kontrol edilecek KJ metni bulunamadı.</div>
      </div>
    `;
        return;
      }

      // Prepare prompt for Gemini
      const textsForAI = allKJTexts.map((item, idx) =>
        `${idx + 1}. [${item.type}] ${item.text}`
      ).join('\n');

      const prompt = `Sen bir Türkçe YAZIM DENETLEME robotusun. TDK (Türk Dil Kurumu) standartlarına göre çalışıyorsun.

🎯 2 ANA GÖREV:

1️⃣ BÜYÜK HARF DENETİMİ (ÖNCELİKLİ!)
   TÜM KELİMELER BÜYÜK HARFLE YAZILMALI!
   - Küçük harfli kelime gördüğünde → BÜYÜK HARFE ÇEVİR
   - Örnek: "istanbul" → "İSTANBUL"
   - Örnek: "deprem" → "DEPREM"
   - Örnek: "Ankara'da" → "ANKARA'DA"

2️⃣ KELİME İÇİNDE HARF HATASI TESPİTİ
   Sadece EKSİK/FAZLA/YANLIŞ harf varsa raporla:
   - "geldi" → "gldi" (eksik harf)
   - "kahve" → "kave" (eksik harf)
   - "gitti" → "gittii" (fazla harf)
   - "başkan" → "başkam" (yanlış harf)

⚠️ ÖNEMLİ: Eğer bir kelime hem küçük harfli HEM de harf hatası varsa:
   Örnek: "istanbulda kza oldu"
   → "İSTANBUL'DA KAZA OLDU" (hem büyük harf hem harf düzeltmesi)

✗ RAPORLAMA (bunlar zaten doğru):
- "OLDU", "MUTSUZ", "MESLEK" (büyük harfli ve doğru)
- "YIL DÖNÜMÜ" veya "YILDÖNÜMÜ" (ikisi de doğru)
- Dini terimler: "ŞEHİD", "HAFIZ", "KUR'AN"

❌ ASLA YAPMA ❌
- Cümle yapısını değiştirme
- Kelime sıralamasını değiştirme
- Aynı kelimeleri hatalı gösterme
- "Fazla kelime var" deme
- ALT_KJ'lere nokta ekleme
- "YIL DÖNÜMÜ" -> "YILDÖNÜMÜ" değişimi yapma
- "ŞEHİD" -> "ŞEHİT" değişimi yapma
- "İ" -> "I" değişimi yapma
- Kelime veya cümlelerin hepsi zaten doğru ise bana sadece "Metinlerin hepsi doğru" gibi bir mesaj gösterebilirsin.

METINLER:
${textsForAI}

CEVAP FORMATI - SADECE JSON:

Her düzeltme için (büyük harf VEYA harf hatası), tam cümleyi göster:

ÖRNEK 1 - Küçük harf hatası:
Metin: "istanbul'da deprem oldu"
{
  "errors": [
    {
      "index": 5,
      "wrongSentence": "istanbul'da deprem oldu",
      "correctSentence": "İSTANBUL'DA DEPREM OLDU",
      "wrongWord": "istanbul'da deprem oldu",
      "correctWord": "İSTANBUL'DA DEPREM OLDU",
      "errorType": "küçük harf",
      "explanation": "Tüm kelimeler büyük harfe çevrildi"
    }
  ]
}

ÖRNEK 2 - Harf eksik:
Metin: "İSTANBUL'DA BİR KZA OLDU"
{
  "errors": [
    {
      "index": 3,
      "wrongSentence": "İSTANBUL'DA BİR KZA OLDU",
      "correctSentence": "İSTANBUL'DA BİR KAZA OLDU",
      "wrongWord": "KZA",
      "correctWord": "KAZA",
      "errorType": "eksik harf",
      "explanation": "'KAZA' kelimesinde 'A' harfi eksik"
    }
  ]
}

ÖRNEK 3 - Hem küçük harf hem harf hatası:
Metin: "ankara'da kza oldu"
{
  "errors": [
    {
      "index": 8,
      "wrongSentence": "ankara'da kza oldu",
      "correctSentence": "ANKARA'DA KAZA OLDU",
      "wrongWord": "ankara'da kza oldu",
      "correctWord": "ANKARA'DA KAZA OLDU",
      "errorType": "küçük harf + eksik harf",
      "explanation": "Büyük harf + 'KAZA' kelimesinde 'A' harfi eksik"
    }
  ]
}

ÖRNEK 4 - HATA YOK (boş döndür):
Metin: "TÜRKİYE'DE MUHASEBECİLİK, GÜVENLİK GÖREVLİSİ VE KASİYERLİK EN MUTSUZ 3 MESLEK OLDU"
Tüm kelimeler BÜYÜK HARF ve DOĞRU!
{
  "errors": []
}

ÖRNEK 5 - HATA YOK:
Metin: "DEPREM 17. YIL DÖNÜMÜNDE ANILDI"
Büyük harf doğru, "YIL DÖNÜMÜ" doğru!
{
  "errors": []
}

⚠️ KRİTİK KURALLAR ⚠️
1. Küçük harf gördüğünde mutlaka raporla ve düzelt!
2. Harf eksik/fazla/yanlış varsa mutlaka raporla!
3. ALT_KJ sonuna nokta ekleme!
4. Zaten büyük ve doğru yazılmış metinleri raporlama!

Eğer metin zaten BÜYÜK HARF ve DOĞRU ise:
{
  "errors": []
}`;

      try {
        const response = await fetch(`${GEMINI_API_URL}?key=${GEMINI_API_KEY}`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
          },
          body: JSON.stringify({
            contents: [{
              parts: [{
                text: prompt
              }]
            }],
            generationConfig: {
              temperature: 0.1,
              maxOutputTokens: 8192,
            }
          })
        });

        if (!response.ok) {
          throw new Error(`API Error: ${response.status}`);
        }

        const data = await response.json();
        const aiResponse = data.candidates[0].content.parts[0].text;

        // Extract JSON from response - more robust parsing
        let jsonMatch = aiResponse.match(/\{[\s\S]*\}/);
        if (!jsonMatch) {
          throw new Error('Invalid AI response format');
        }

        let jsonStr = jsonMatch[0];

        // Try to fix common JSON issues
        // If JSON is incomplete, try to close it properly
        try {
          // First attempt - parse as is
          var result = JSON.parse(jsonStr);
        } catch (firstError) {
          try {
            // Second attempt - try to fix incomplete arrays
            // Count opening and closing brackets
            const openBrackets = (jsonStr.match(/\[/g) || []).length;
            const closeBrackets = (jsonStr.match(/\]/g) || []).length;
            const openBraces = (jsonStr.match(/\{/g) || []).length;
            const closeBraces = (jsonStr.match(/\}/g) || []).length;

            // Add missing closing brackets
            for (let i = 0; i < openBrackets - closeBrackets; i++) {
              jsonStr += ']';
            }
            for (let i = 0; i < openBraces - closeBraces; i++) {
              jsonStr += '}';
            }

            var result = JSON.parse(jsonStr);
          } catch (secondError) {
            // Third attempt - extract only complete error objects
            const errorPattern = /\{\s*"index"\s*:\s*\d+[\s\S]*?"explanation"\s*:\s*"[^"]*"\s*\}/g;
            const errorMatches = aiResponse.match(errorPattern);

            if (errorMatches && errorMatches.length > 0) {
              var result = {
                errors: errorMatches.map(e => JSON.parse(e))
              };
            } else {
              // If all fails, assume no errors
              var result = { errors: [] };
              console.warn('Could not parse AI response, assuming no errors', secondError);
            }
          }
        }

        if (result.errors && result.errors.length > 0) {
          aiErrors = result.errors.map(error => {
            const originalItem = allKJTexts[error.index - 1];
            return {
              ...error,
              newsNo: originalItem.newsNo,
              title: originalItem.title,
              type: originalItem.type,
              blockIndex: originalItem.blockIndex,
              fullText: originalItem.text,
              accepted: false,
              rejected: false
            };
          });

          displayAIErrors();
        } else {
          // Metinler doğruysa modal'ı kapat ve uyarı göster
          closeAICheckModal();
          showToastNotice("Metinler doğru - Yapay zeka herhangi bir hata bulamadı", '#4caf50');
          return;
        }

        updateAIStats();
      } catch (error) {
        console.error('AI Check Error:', error);
        document.getElementById('aiCheckBody').innerHTML = `
      <div class="ai-no-errors">
        <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" style="stroke: #ef5350;">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"></path>
        </svg>
        <div class="ai-no-errors-title">Hata Oluştu</div>
        <div class="ai-no-errors-text">Yapay zeka kontrolü sırasında bir hata oluştu: ${error.message}</div>
      </div>
    `;
      }
    }

    function displayAIErrors() {
      const body = document.getElementById('aiCheckBody');
      body.innerHTML = '';

      aiErrors.forEach((error, index) => {
        const errorDiv = document.createElement('div');
        errorDiv.className = 'ai-error-item';
        errorDiv.id = `ai-error-${index}`;

        // Highlight wrong word in sentence
        const wrongWordRegex = new RegExp(`(${error.wrongWord.replace(/[.*+?^${}()|[\\]/g, '\$&')})`, 'gi');
        const highlightedWrong = error.wrongSentence.replace(wrongWordRegex, '<span class="ai-highlight-error">$1</span>');
        const highlightedCorrect = error.correctSentence.replace(new RegExp(`(${error.correctWord.replace(/[.*+?^${}()|[\\]/g, '\$&')})`, 'gi'), '<span class="ai-highlight-success">$1</span>');

        errorDiv.innerHTML = `
      <div class="ai-error-header">
        <span class="ai-error-location">Haber #${error.newsNo} - ${error.type}</span>
        <span class="ai-error-type">${error.errorType}</span>
      </div>
      <div class="ai-news-title" style="padding: 0.75rem; background: var(--bg-tertiary); border-left: 3px solid var(--panel4-color); border-radius: 6px; margin-bottom: 0.75rem;">
        <div style="font-size: 0.7rem; color: var(--text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 0.25rem; font-weight: 600;">Haber Başlığı</div>
        <div style="font-size: 0.875rem; font-weight: 600; color: var(--text-primary); line-height: 1.4;">${error.title}</div>
      </div>
      <div class="ai-full-kj" style="padding: 0.75rem; background: rgba(106, 16, 242, 0.05); border: 1px solid rgba(106, 16, 242, 0.2); border-radius: 6px; margin-bottom: 0.75rem;">
        <div style="font-size: 0.7rem; color: var(--text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 0.25rem; font-weight: 600;">Tam KJ Metni (${error.type})</div>
        <div style="font-size: 0.875rem; color: var(--text-primary); line-height: 1.6; font-family: monospace;">${error.fullText}</div>
      </div>
      <div class="ai-error-explanation" style="padding: 0.5rem 0.75rem; background: var(--bg-tertiary); border-radius: 6px; margin-bottom: 0.75rem; font-size: 0.8rem; color: var(--text-secondary);">
        <strong>Tespit Edilen Sorun:</strong> ${error.explanation || 'Yazım hatası tespit edildi'}
      </div>
      <div class="ai-error-comparison">
        <div class="ai-error-text ai-error-wrong" style="flex: 1; min-width: 0;">${highlightedWrong}</div>
        <div class="ai-error-arrow">→</div>
        <div class="ai-error-text ai-error-correct" style="flex: 1; min-width: 0;">${highlightedCorrect}</div>
      </div>
      <div class="ai-error-actions">
        <button class="ai-error-btn ai-error-btn-reject" onclick="rejectAIError(${index})">Reddet</button>
        <button class="ai-error-btn ai-error-btn-accept" onclick="acceptAIError(${index})">Onayla ve Uygula</button>
      </div>
    `;

        body.appendChild(errorDiv);
      });
    }

    function acceptAIError(index) {
      if (aiErrors[index].accepted || aiErrors[index].rejected) return;

      aiErrors[index].accepted = true;
      aiAcceptedCount++;

      const errorDiv = document.getElementById(`ai-error-${index}`);
      errorDiv.style.opacity = '0.6';
      errorDiv.querySelector('.ai-error-btn-accept').disabled = true;
      errorDiv.querySelector('.ai-error-btn-reject').disabled = true;
      errorDiv.style.borderColor = '#016B61';

      // Apply the correction immediately to panel4
      const panel4Content = document.getElementById('panel4Content');
      const blocks = Array.from(panel4Content.querySelectorAll('.group-frame'));
      const error = aiErrors[index];
      const block = blocks[error.blockIndex];

      if (block) {
        let text = block.innerText;
        // Replace the wrong sentence with correct one
        const wrongEscaped = error.wrongSentence.replace(/[.*+?^${}()|[\\]/g, '\$&');
        const regex = new RegExp(wrongEscaped, 'g');
        text = text.replace(regex, error.correctSentence);
        block.innerText = text;
      }

      updateAIStats();
      showToastNotice('Düzeltme uygulandı', '#016B61');
    }

    function rejectAIError(index) {
      if (aiErrors[index].accepted || aiErrors[index].rejected) return;

      aiErrors[index].rejected = true;
      aiRejectedCount++;

      const errorDiv = document.getElementById(`ai-error-${index}`);
      errorDiv.style.opacity = '0.4';
      errorDiv.querySelector('.ai-error-btn-accept').disabled = true;
      errorDiv.querySelector('.ai-error-btn-reject').disabled = true;
      errorDiv.style.borderColor = '#ef5350';

      updateAIStats();
      showToastNotice('Düzeltme reddedildi', '#ef5350');
    }

    function updateAIStats() {
      document.getElementById('aiTotalErrors').innerText = aiErrors.length;
      document.getElementById('aiAcceptedErrors').innerText = aiAcceptedCount;
      document.getElementById('aiRejectedErrors').innerText = aiRejectedCount;
    }

    function applyAllAICorrections() {
      // Get all pending errors (not yet accepted or rejected)
      const pendingErrors = aiErrors.filter(e => !e.accepted && !e.rejected);

      if (pendingErrors.length === 0) {
        showToastNotice('Tüm düzeltmeler zaten işlendi', '#ffa726');
        return;
      }

      // Apply all pending corrections
      const panel4Content = document.getElementById('panel4Content');
      const blocks = Array.from(panel4Content.querySelectorAll('.group-frame'));
      let appliedCount = 0;

      pendingErrors.forEach((error, idx) => {
        const errorIndex = aiErrors.indexOf(error);

        // Mark as accepted
        error.accepted = true;
        aiAcceptedCount++;

        // Update UI for this error
        const errorDiv = document.getElementById(`ai-error-${errorIndex}`);
        if (errorDiv) {
          errorDiv.style.opacity = '0.6';
          errorDiv.querySelector('.ai-error-btn-accept').disabled = true;
          errorDiv.querySelector('.ai-error-btn-reject').disabled = true;
          errorDiv.style.borderColor = '#016B61';
        }

        // Apply the correction
        const block = blocks[error.blockIndex];
        if (block) {
          let text = block.innerText;
          const wrongEscaped = error.wrongSentence.replace(/[.*+?^${}()|[\\]/g, '\$&');
          const regex = new RegExp(wrongEscaped, 'g');
          text = text.replace(regex, error.correctSentence);
          block.innerText = text;
          appliedCount++;
        }
      });

      updateAIStats();
      showToastNotice(`${appliedCount} düzeltme uygulandı!`, '#016B61');
      closeAICheckModal();
    }

    function closeAICheckModal() {
      document.getElementById('aiCheckModal').classList.remove('active');
    }

    // AI Check button event
    const aiCheckBtn = document.getElementById('aiCheckBtn');
    if (aiCheckBtn) {
      aiCheckBtn.addEventListener('click', openAICheckModal);
    }

    // Her çıktı üretiminden sonra çalışan otomatik eşleşme kontrolü.
    let verificationData = [];
    let verificationTimer = 0;

    function setAutoVerifyStatus(state, message) {
      const status = document.getElementById('autoVerifyStatus');
      if (!status) return;
      status.className = `auto-verify-status is-${state}`;
      const text = status.querySelector('.auto-verify-text');
      if (text) text.textContent = message;
    }

    function clearVerifyStatus() {
      document.querySelectorAll('#panel3Content .ranking-item, #panel4Content .xml-block-editable').forEach(item => {
        item.classList.remove('verify-status-success', 'verify-status-warning', 'verify-status-low', 'verify-status-error');
      });
    }

    function scheduleAutomaticVerification() {
      window.clearTimeout(verificationTimer);
      if (!panel3Lines.length) {
        clearVerifyStatus();
        setAutoVerifyStatus('idle', 'Sıralama dosyası bekleniyor');
        return;
      }
      setAutoVerifyStatus('checking', 'Eşleşmeler otomatik kontrol ediliyor…');
      verificationTimer = window.setTimeout(runAutomaticVerification, 90);
    }

    function runAutomaticVerification() {
      verificationData = [];
      let exactCount = 0;
      let missingCount = 0;
      let warningCount = 0;
      let lowCount = 0;
      panel3ResolvedMatches = resolvePanel3Matches();

      panel3Lines.forEach((header, index) => {
        let matchedGroup = null;
        let matchScore = 0;
        let matchMethod = '';
        const resolvedMatch = panel3ResolvedMatches[index];
        const xmlBlock = document.querySelector(`#panel4Content .xml-block-editable[data-panel3-index="${index}"]`);
        const hasManualXml = !resolvedMatch &&
          !xmlBlock?.classList.contains('xml-missing-block') &&
          (xmlBlock?.dataset.rawXml || '').includes('<news>');

        if (resolvedMatch?.item?.kjBlock) {
          const validBlock = resolvedMatch.item.kjBlock.filter(line => line && line.trim());
          if (validBlock.length > 0) {
            matchedGroup = validBlock;
            matchScore = resolvedMatch.score;
            matchMethod = resolvedMatch.reused
              ? 'Tekrarlanan sıralama başlığı'
              : (resolvedMatch.exactMatch ? 'Tam başlık eşleşmesi' : 'Benzer başlık eşleşmesi');
          }
        } else if (hasManualXml) {
          matchedGroup = ['Manuel KJ'];
          matchScore = 1;
          matchMethod = 'Manuel KJ';
        }

        let status = 'error';
        if (matchedGroup) {
          if (matchScore >= 0.95) {
            status = 'success';
            exactCount++;
          } else if (matchScore >= 0.3) {
            status = 'warning';
            warningCount++;
          } else {
            status = 'low';
            lowCount++;
          }
        } else {
          missingCount++;
        }

        verificationData.push({
          index: index + 1,
          header,
          matchedGroup,
          matchScore,
          matchMethod,
          status
        });
      });

      clearVerifyStatus();
      verificationData.forEach(item => {
        const className = `verify-status-${item.status}`;
        document.querySelector(`#panel3Content .ranking-item[data-line-index="${item.index - 1}"]`)?.classList.add(className);
        document.querySelector(`#panel4Content .xml-block-editable[data-panel3-index="${item.index - 1}"]`)?.classList.add(className);
      });

      if (missingCount > 0) {
        setAutoVerifyStatus('error', `${missingCount} hata · ${panel3Lines.length - missingCount} eşleşme`);
        showToastNotice(`Otomatik kontrolde ${missingCount} eşleşme hatası bulundu`, '#dc4655');
      } else if (warningCount + lowCount > 0) {
        setAutoVerifyStatus('warning', `${exactCount} tam · ${warningCount + lowCount} gözden geçirilmeli`);
      } else {
        setAutoVerifyStatus('success', `Kontrol tamamlandı · ${exactCount}/${panel3Lines.length} eşleşme`);
      }
    }
