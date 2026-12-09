// Golden harness — legacy kaje.js'i DEĞİŞTİRMEDEN Node + jsdom içinde çalıştırır
// ve DOCX'ler için ara/son çıktıları deterministik JSON olarak yazar.
//
// Kullanım (repo kökünden):
//   cd tools/golden-harness && npm ci      # yalnız ilk kez
//   node tools/golden-harness/run.mjs
//   python3 tools/fixtures/make_fixtures.py
//   node tools/golden-harness/run.mjs --fixtures
//
// Girdi : samples/word/*.docx (adlar glob/desen ile bulunur; bozuk karakterler sabit kodlanmaz)
//         legacy/web/kaje.html + legacy/web/assets/kaje.js (salt okunur; yalnız okunur)
// Çıktı : crates/kaje-core/tests/golden/<ascii-ad>.json  (her örnek için)
//         crates/kaje-core/tests/golden/text_cases.json  (metin yardımcıları, plan.md görev 1.1)
// --fixtures, tests/fixtures içindeki .haber[-N].docx ve .siralama.docx dosyalarını
// senaryo adına göre eşler ve yalnız tests/golden/fixtures/*.json yazar.
// Çıkış kodu: herhangi bir örnekte hata olursa 1 (hata JSON'un `error` alanına yazılır), yoksa 0.
//
// Sahte/sabit ortam (plan.md "Golden test stratejisi" adım 2–5):
// - TZ=Europe/Istanbul, Date = 2026-02-04T12:32:00+03:00 (argümansız `new Date()` / `Date.now()`).
// - crypto.getRandomValues sabit değer doldurur; XML <id> yine de JSON'da maskelenir.
// - fetch / XMLHttpRequest / WebSocket / EventSource sahtedir: çağrılırsa kaydedilir ve hata atar.
//   Gemini kodu tanımlanır ama hiç çağrılmaz. Çağrı sayısı JSON'da `harness.network_calls`.
// - CDN script'leri yüklenmez: mammoth = npm paketi (Node sürümü `arrayBuffer` yerine `buffer`
//   ister; sarmalayıcı yalnız bunu çevirir), pdfjsLib = boş nesne, lucide = yok.
// - jsdom innerText uygulamaz → HTMLElement.prototype.innerText = textContent (ayrık öğede
//   tarayıcı davranışıyla aynı; port-notes §1).
// - kaje.js vm.Script ile klasik script olarak çalıştırılır (window.eval değil): üst düzey `let`
//   globalleri (panel1Headlines vb.) ancak böyle sonraki okumalarda görünür kalır.
// - Her örnek ayrı, temiz bir jsdom penceresinde çalışır.
//
// Çoklu dosya fixture'ında legacy paralel yükleyicisinin bitiş sırası kontrollü
// olarak ters çevrilir. d5_selection_order, dönüşümleri seçim sırasına alır.

process.env.TZ = 'Europe/Istanbul';

import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import vm from 'node:vm';
import { JSDOM, VirtualConsole } from 'jsdom';
import mammoth from 'mammoth';

const require = createRequire(import.meta.url);
const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '..', '..');
const LEGACY_HTML = join(ROOT, 'legacy/web/kaje.html');
const LEGACY_JS = join(ROOT, 'legacy/web/assets/kaje.js');
const SAMPLES_DIR = join(ROOT, 'samples/word');
const OUT_DIR = join(ROOT, 'crates/kaje-core/tests/golden');
const FIXTURES_DIR = join(ROOT, 'crates/kaje-core/tests/fixtures');

const FIXED_NOW_ISO = '2026-02-04T12:32:00+03:00';
const FIXED_NOW_MS = Date.parse(FIXED_NOW_ISO);
const FIXED_RANDOM_U32 = 0x2a2a2a2a;
const VERIFY_TIMEOUT_MS = 5000;

// Örnek tanımları. Desenler dosya adının bozulmamış (ASCII) kısımlarına dayanır;
// her desen tam olarak bir dosyaya uymalıdır.
const SAMPLES = [
  { slug: '04-subat-haber', news: /^04 .+UBAT 2026\.docx$/u },
  { slug: '04-subat-siralama-esleme', news: /^04 .+UBAT 2026\.docx$/u, ranking: /^04-SUBAT-SIRALAMA\.docx$/u },
  { slug: '05-subat-haber', news: /^05 .+UBAT 2026\.docx$/u },
  { slug: 'dunya-ajandasi-kjler', news: /^D.+NYA AJANDASI KJ'LER\.docx$/u },
  { slug: 'hafta-basi-13-07-2026', news: /^HAFTA BA.+I 13\.07\.2026\.docx$/u },
  { slug: 'rehberde-gundem-03-07-2026', news: /^REHBER'DE G.+NDEM 03\.07\.2026\.docx$/u },
  { slug: 'rehberde-gundem-17-07-2026', news: /^REHBER'DE G.+NDEM 17\.07\.2026\.docx$/u },
];

class HarnessError extends Error {
  constructor(code, message) {
    super(message);
    this.name = 'HarnessError';
    this.code = code;
  }
}

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

// Anahtarları sıralı, 2 boşluk girintili, LF ile biten JSON.
function stableStringify(value) {
  const sortKeys = (v) => {
    if (Array.isArray(v)) return v.map(sortKeys);
    if (v && typeof v === 'object') {
      const out = {};
      for (const k of Object.keys(v).sort()) out[k] = sortKeys(v[k]);
      return out;
    }
    return v;
  };
  return JSON.stringify(sortKeys(value), null, 2) + '\n';
}

// Cross-realm değerleri (window nesneleri) düz Node değerine çevirir.
const plain = (v) => (v === undefined ? null : JSON.parse(JSON.stringify(v)));

function resolveSampleFiles() {
  const docx = readdirSync(SAMPLES_DIR).filter((n) => n.toLowerCase().endsWith('.docx')).sort();
  const find = (re) => {
    const hits = docx.filter((n) => re.test(n.normalize('NFC')));
    if (hits.length !== 1) {
      throw new HarnessError('sample-not-found', `desen ${re} için ${hits.length} dosya bulundu (1 bekleniyordu)`);
    }
    return hits[0];
  };
  const used = new Set();
  const resolved = SAMPLES.map((s) => {
    const news = find(s.news);
    used.add(news);
    const ranking = s.ranking ? find(s.ranking) : null;
    if (ranking) used.add(ranking);
    return { ...s, newsFile: news, rankingFile: ranking };
  });
  const unused = docx.filter((n) => !used.has(n));
  if (unused.length) {
    throw new HarnessError('sample-unmapped', `eşlenmemiş örnek DOCX: ${unused.join(', ')}`);
  }
  return resolved;
}

function resolveFixtures() {
  const fixtures = new Map();
  for (const name of readdirSync(FIXTURES_DIR).filter((name) => name.endsWith('.docx')).sort()) {
    const match = /^([a-z0-9-]+)\.(haber(?:-[1-9])?|siralama)\.docx$/u.exec(name);
    if (!match) throw new HarnessError('fixture-name', `geçersiz fixture adı: ${name}`);
    const [, slug, role] = match;
    if (!fixtures.has(slug)) fixtures.set(slug, { slug, newsFiles: [], rankingFile: null });
    const fixture = fixtures.get(slug);
    if (role === 'siralama') fixture.rankingFile = name;
    else fixture.newsFiles.push(name);
  }
  for (const fixture of fixtures.values()) {
    if (!fixture.newsFiles.length) {
      throw new HarnessError('fixture-news', `haber DOCX'i eksik: ${fixture.slug}`);
    }
  }
  if (!fixtures.size) throw new HarnessError('fixture-empty', 'fixture DOCX bulunamadı');
  return [...fixtures.values()];
}

const VERSIONS = {
  jsdom: require('jsdom/package.json').version,
  mammoth: require('mammoth/package.json').version,
};

function createLegacyWindow() {
  const events = { errors: [], warnings: [], networkCalls: [], conversions: [] };
  const virtualConsole = new VirtualConsole();
  const fmt = (args) => args.map((a) => (typeof a === 'string' ? a : String(a?.stack || a))).join(' ');
  virtualConsole.on('error', (...args) => events.errors.push(fmt(args)));
  virtualConsole.on('warn', (...args) => events.warnings.push(args));
  virtualConsole.on('jsdomError', (err) => events.errors.push(`jsdomError(${err.type}): ${err.message}`));

  const html = readFileSync(LEGACY_HTML, 'utf8');
  const dom = new JSDOM(html, {
    url: 'http://localhost/kaje.html',
    runScripts: 'outside-only',
    pretendToBeVisual: true,
    virtualConsole,
  });
  const { window } = dom;
  const ctx = dom.getInternalVMContext();

  // Sabit saat (pencere realm'inde).
  vm.runInContext(
    `(() => {
      const RealDate = Date;
      const FIXED = ${FIXED_NOW_MS};
      class FixedDate extends RealDate {
        constructor(...args) { super(...(args.length ? args : [FIXED])); }
        static now() { return FIXED; }
      }
      globalThis.Date = FixedDate;
    })();`,
    ctx,
  );

  Object.defineProperty(window, 'crypto', {
    configurable: true,
    value: {
      getRandomValues(arr) {
        arr.fill(FIXED_RANDOM_U32);
        return arr;
      },
    },
  });

  const blockNetwork = (kind) =>
    function () {
      events.networkCalls.push({ kind, args: Array.from(arguments, (a) => String(a)) });
      throw new window.Error(`golden-harness: ağ erişimi kapalı (${kind})`);
    };
  window.fetch = blockNetwork('fetch');
  window.XMLHttpRequest = blockNetwork('XMLHttpRequest');
  window.WebSocket = blockNetwork('WebSocket');
  window.EventSource = blockNetwork('EventSource');

  Object.defineProperty(window.HTMLElement.prototype, 'innerText', {
    configurable: true,
    get() { return this.textContent; },
    set(v) { this.textContent = v; },
  });
  window.Element.prototype.scrollIntoView = function () {};

  const clipboardWrites = [];
  Object.defineProperty(window.navigator, 'clipboard', {
    configurable: true,
    value: { writeText: async (t) => { clipboardWrites.push(String(t)); } },
  });

  window.mammoth = {
    convertToHtml: async (input) => {
      if (!input || !input.arrayBuffer) {
        throw new HarnessError('mammoth-input', 'mammoth sahtesi yalnız {arrayBuffer} girdisini destekler');
      }
      const result = await mammoth.convertToHtml({ buffer: Buffer.from(input.arrayBuffer) });
      events.conversions.push(result.value);
      return { value: result.value, messages: result.messages };
    },
  };
  window.pdfjsLib = { GlobalWorkerOptions: {} };

  new vm.Script(readFileSync(LEGACY_JS, 'utf8'), { filename: 'legacy/web/assets/kaje.js' }).runInContext(ctx);

  return { dom, window, ctx, events, g: (expr) => vm.runInContext(expr, ctx) };
}

// Örnek golden'larında kayıtlı NFD adları, dosya sisteminden bağımsız üret.
const goldenFileName = (fileName) => fileName.normalize('NFD');

function makeFile(directory, fileName) {
  const bytes = readFileSync(join(directory, fileName));
  const ab = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  return { name: goldenFileName(fileName), size: bytes.byteLength, arrayBuffer: async () => ab.slice(0) };
}

function mammothLines(window, html) {
  const div = window.document.createElement('div');
  div.innerHTML = html;
  return Array.from(div.querySelectorAll('p, li, h1, h2, h3, h4, h5, h6'), (node) => ({
    tag: node.tagName.toLowerCase(),
    text: node.textContent,
    has_strong: Boolean(node.querySelector('strong, b')),
  }));
}

const EMPTY_KJ_RE = /^⚠️ Boş KJ tespit edildi: "([\s\S]*)" - "([\s\S]*)"$/u;

function emptyKjWarnings(warnings, source) {
  return warnings
    .filter((args) => typeof args[0] === 'string' && EMPTY_KJ_RE.test(args[0]))
    .map((args) => {
      const [, headline, kjText] = args[0].match(EMPTY_KJ_RE);
      return { headline, kjText, source };
    });
}

function parseXmlHeader(raw) {
  const pick = (tag, re) => {
    const m = raw.match(re);
    if (!m) throw new HarnessError('xml-header', `XML başlığında <${tag}> bulunamadı`);
    return m[1];
  };
  return {
    id: pick('id', /<id>([^<]*)<\/id>/) && '<masked>',
    date: pick('date', /<date>([^<]*)<\/date>/),
    type: pick('type', /<type>([^<]*)<\/type>/),
    bulletin: pick('bulletin', /<bulletin>([^<\n]+)<\/bulletin>/),
  };
}

const NEWS_RE = /<news>\n<no>([^<]*)<\/no>\n<ÜST_KJ>([^<]*)<\/ÜST_KJ>\n<ALT_KJ>([^<]*)<\/ALT_KJ>\n<\/news>\n/gu;

function readXml(window) {
  const doc = window.document;
  const header = doc.querySelector('#panel4Content .xml-block-header');
  const footer = doc.querySelector('#panel4Content .xml-block-footer');
  if (!header || !footer) throw new HarnessError('xml-missing', 'Panel4 XML başlık/kapanış bloğu yok');
  const items = [];
  for (const block of doc.querySelectorAll('#panel4Content .xml-block-editable')) {
    const raw = block.dataset.rawXml;
    if (!raw) continue; // eksik blok (HABER BULUNAMADI) — kopyalama çıktısına girmez
    const row = Number(block.dataset.panel3Index);
    const matches = [...raw.matchAll(NEWS_RE)];
    const consumed = matches.reduce((n, m) => n + m[0].length, 0);
    if (raw.slice(consumed).replace(/\n/g, '') !== '') {
      throw new HarnessError('xml-parse', `satır ${row} XML bloğu beklenen biçimde değil`);
    }
    for (const m of matches) items.push({ row, no: m[1], 'üst': m[2], alt: m[3] });
  }
  return { header: parseXmlHeader(header.dataset.rawXml), footer: footer.dataset.rawXml, items };
}

async function waitFor(predicate, what) {
  const start = Date.now();
  while (!predicate()) {
    if (Date.now() - start > VERIFY_TIMEOUT_MS) throw new HarnessError('timeout', `${what} zaman aşımı`);
    await new Promise((r) => setTimeout(r, 20));
  }
}

async function loadNews(legacy, directory, names, selectionOrder) {
  const { window, g, events } = legacy;
  const completionOrder = selectionOrder ? names : [...names].reverse();
  const warningStarts = [];
  const files = names.map((name) => {
    const file = makeFile(directory, name);
    const read = file.arrayBuffer;
    const index = completionOrder.indexOf(name);
    file.arrayBuffer = async () => {
      // Bir önceki dosya dönüştürülmeden bu dosyanın baytlarını mammoth'a verme.
      if (index > 0) await waitFor(() => events.conversions.length >= index, name);
      warningStarts[index] = events.warnings.length;
      return read();
    };
    return file;
  });
  await g('loadPanel1')(files);
  if (events.conversions.length !== files.length) {
    throw new HarnessError('panel1', 'haber dosyaları mammoth ile dönüştürülmedi');
  }
  return {
    lines: names.flatMap((name) => mammothLines(window, events.conversions[completionOrder.indexOf(name)])),
    warnings: completionOrder.flatMap((name, index) => emptyKjWarnings(
      events.warnings.slice(warningStarts[index], warningStarts[index + 1]), goldenFileName(name))),
  };
}

async function runSample(sample, directory, selectionOrder = false) {
  const legacy = createLegacyWindow();
  const { window, g, events } = legacy;
  const newsFiles = sample.newsFiles ?? [sample.newsFile];
  const newsFile = newsFiles[0];
  try {
    const news = await loadNews(legacy, directory, newsFiles, selectionOrder);

    const out = {
      source_file: goldenFileName(sample.rankingFile ?? newsFile),
      news_file: goldenFileName(newsFile),
      ranking_file: sample.rankingFile ? goldenFileName(sample.rankingFile) : null,
      mode: sample.rankingFile ? 'full' : 'extract',
      mammoth_lines: news.lines,
      blocks: plain(g('panel1Headlines')).map(({ headline, matchHeadline, kjBlock, source }) => ({
        headline, matchHeadline, kjBlock, source,
      })),
      empty_kj_warnings: news.warnings,
      empty_alt_indices: plain(g('emptyAltKajeIndices')),
      panel3: null,
      matches: null,
      verification: null,
      xml: null,
      missing_indices: null,
      error: null,
    };
    if (sample.newsFiles) out.news_files = newsFiles;

    if (sample.rankingFile) {
      await g('loadPanel3')(makeFile(directory, sample.rankingFile));
      if (events.conversions.length !== newsFiles.length + 1) {
        throw new HarnessError('panel3', 'sıralama dosyası mammoth ile dönüştürülmedi');
      }
      const rankingHtml = events.conversions[newsFiles.length];
      await waitFor(
        () => g('verificationData').length === g('panel3Lines').length &&
          !window.document.getElementById('autoVerifyStatus')?.className.includes('is-checking'),
        'otomatik doğrulama',
      );
      out.ranking_mammoth_lines = mammothLines(window, rankingHtml);
      out.panel3 = {
        raw_lines: plain(g('extractPanel3LinesFromHtml')(rankingHtml)),
        news_lines: plain(g('panel3Lines')),
        orders: plain(g('panel3LineOrders')),
        display_rows: plain(g('panel3DisplayRows')),
      };
      out.matches = plain(g('panel3ResolvedMatches')).map((m) =>
        m && { itemIndex: m.itemIndex, score: m.score, exactMatch: m.exactMatch, reused: m.reused, text: m.text });
      const status = window.document.getElementById('autoVerifyStatus');
      out.verification = {
        state: status?.className ?? null,
        text: status?.querySelector('.auto-verify-text')?.textContent ?? null,
        rows: plain(g('verificationData')).map(({ index, header, matchScore, matchMethod, status: s }) => ({
          index, header, matchScore, matchMethod, status: s,
        })),
      };
      out.xml = readXml(window);
      out.missing_indices = plain(g('missingIndices'));
    }

    if (events.errors.length) {
      throw new HarnessError('legacy-error', `legacy kod hata bildirdi: ${events.errors.join(' | ')}`);
    }
    out.harness = harnessMeta(events);
    return { out, lines: out.mammoth_lines.concat(out.ranking_mammoth_lines ?? []) };
  } catch (err) {
    return {
      out: {
        source_file: goldenFileName(sample.rankingFile ?? newsFile),
        error: { name: err.name, code: err.code ?? null, message: err.message },
        harness: harnessMeta(events),
      },
      lines: [],
      failed: true,
    };
  } finally {
    window.close();
  }
}

async function runFixture(fixture) {
  const legacy = await runSample(fixture, FIXTURES_DIR);
  if (legacy.failed || fixture.newsFiles.length === 1) return legacy;
  const d5 = await runSample(fixture, FIXTURES_DIR, true);
  if (d5.failed) return d5;
  const { blocks, empty_kj_warnings, empty_alt_indices, matches, verification, xml } = d5.out;
  legacy.out.d5_selection_order = { blocks, empty_kj_warnings, empty_alt_indices, matches, verification, xml };
  legacy.out.harness.network_calls += d5.out.harness.network_calls;
  return legacy;
}

let HASHES;
function harnessMeta(events) {
  return {
    kaje_js_sha256: HASHES.js,
    kaje_html_sha256: HASHES.html,
    jsdom: VERSIONS.jsdom,
    mammoth: VERSIONS.mammoth,
    fixed_now: FIXED_NOW_ISO,
    tz: process.env.TZ,
    network_calls: events.networkCalls.length,
  };
}

function textCases(lines) {
  const { window, g } = createLegacyWindow();
  try {
    const seen = new Set();
    const cases = [];
    for (const { text } of lines) {
      const input = text.trim();
      if (!input || seen.has(input)) continue;
      seen.add(input);
      cases.push({
        input,
        normalizeText: g('normalizeText')(input),
        tokenizeForMatch: plain(g('tokenizeForMatch')(input)),
        splitKJ: plain(g('splitKJ')(input)),
      });
    }
    return cases;
  } finally {
    window.close();
  }
}

async function main() {
  const args = process.argv.slice(2);
  const fixtures = args.length === 1 && args[0] === '--fixtures';
  if (args.length && !fixtures) throw new HarnessError('arguments', 'kullanım: run.mjs [--fixtures]');
  HASHES = { js: sha256(LEGACY_JS), html: sha256(LEGACY_HTML) };
  const output = fixtures ? join(OUT_DIR, 'fixtures') : OUT_DIR;
  mkdirSync(output, { recursive: true });
  const samples = fixtures ? resolveFixtures() : resolveSampleFiles();
  let failed = 0;
  let totalNetwork = 0;
  const allLines = [];
  for (const sample of samples) {
    const res = fixtures ? await runFixture(sample) : await runSample(sample, SAMPLES_DIR);
    writeFileSync(join(output, `${sample.slug}.json`), stableStringify(res.out));
    totalNetwork += res.out.harness.network_calls;
    if (res.failed) {
      failed++;
      console.error(`HATA ${sample.slug}: ${res.out.error.message}`);
    } else {
      allLines.push(...res.lines);
      const extra = res.out.xml ? `, xml.items=${res.out.xml.items.length}, eksik=${res.out.missing_indices.length}` : '';
      console.log(`ok ${sample.slug}: bloklar=${res.out.blocks.length}${extra}`);
    }
  }
  if (!fixtures) {
    const cases = textCases(allLines);
    writeFileSync(join(OUT_DIR, 'text_cases.json'), stableStringify({ cases }));
    console.log(`ok text_cases: ${cases.length} girdi`);
  }
  console.log(`ağ çağrısı (fetch/XHR/WebSocket/EventSource sahtesi): ${totalNetwork}`);
  if (sha256(LEGACY_JS) !== HASHES.js || sha256(LEGACY_HTML) !== HASHES.html) {
    console.error('HATA: legacy dosyaları çalışma sırasında değişti');
    failed++;
  }
  if (failed) process.exitCode = 1;
}

main().catch((err) => {
  console.error(`HATA: ${err.stack || err}`);
  process.exitCode = 1;
});
