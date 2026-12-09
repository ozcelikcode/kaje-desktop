"""Önce bu üreteci, ardından node tools/golden-harness/run.mjs --fixtures çalıştır."""

from pathlib import Path
from xml.sax.saxutils import escape
from zipfile import ZIP_STORED, ZipFile, ZipInfo


ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates" / "kaje-core" / "tests" / "fixtures"
WORD_NS = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
PART_NS = "http://schemas.openxmlformats.org/package/2006"
REL_NS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
CONTENT_TYPE = "application/vnd.openxmlformats-officedocument.wordprocessingml"
TIMESTAMP = (2026, 2, 4, 0, 0, 0)
NUM_PR = '<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>'
NUMBERING = (
    f'<w:numbering xmlns:w="{WORD_NS}">'
    '<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0">'
    '<w:start w:val="7"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/>'
    '</w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/>'
    '</w:num></w:numbering>'
)


def paragraph(*lines, bold=False, numbered=False):
    properties = NUM_PR if numbered else ""
    emphasis = "<w:rPr><w:b/></w:rPr>" if bold else ""
    run_text = "<w:br/>".join(
        f'<w:t xml:space="preserve">{escape(line)}</w:t>' for line in lines
    )
    return f"<w:p>{properties}<w:r>{emphasis}{run_text}</w:r></w:p>"


def block(headline, *kj_lines):
    return [paragraph("***"), paragraph(headline), *map(paragraph, kj_lines)]


def write_docx(name, paragraphs, *, numbered=False):
    content_types = (
        f'<Types xmlns="{PART_NS}/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        f'<Override PartName="/word/document.xml" ContentType="{CONTENT_TYPE}.document.main+xml"/>'
    )
    if numbered:
        content_types += (
            f'<Override PartName="/word/numbering.xml" ContentType="{CONTENT_TYPE}.numbering+xml"/>'
        )
    parts = {
        "[Content_Types].xml": content_types + "</Types>",
        "_rels/.rels": (
            f'<Relationships xmlns="{PART_NS}/relationships">'
            f'<Relationship Id="rId1" Type="{REL_NS}/officeDocument" Target="word/document.xml"/>'
            "</Relationships>"
        ),
        "word/document.xml": (
            f'<w:document xmlns:w="{WORD_NS}"><w:body>'
            f'{"".join(paragraphs)}</w:body></w:document>'
        ),
    }
    if numbered:
        parts["word/_rels/document.xml.rels"] = (
            f'<Relationships xmlns="{PART_NS}/relationships">'
            f'<Relationship Id="rId1" Type="{REL_NS}/numbering" Target="numbering.xml"/>'
            "</Relationships>"
        )
        parts["word/numbering.xml"] = NUMBERING

    with ZipFile(OUT / name, "w") as archive:
        for part, xml in parts.items():
            entry = ZipInfo(part, TIMESTAMP)
            entry.compress_type = ZIP_STORED
            entry.create_system = 0
            archive.writestr(entry, xml.encode("utf-8"))


def scenario(slug, news, ranking=None, *, numbered=False):
    write_docx(f"{slug}.haber.docx", news)
    if ranking is not None:
        write_docx(f"{slug}.siralama.docx", ranking, numbered=numbered)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    headline = "ŞEHİRDE YENİ ULAŞIM PLANI"
    follow_up = "KIYIDA FIRTINA ÖNLEMİ ALINDI"
    pair = "KJ: ULAŞIM PLANI - YENİ GÜZERGÂH"
    other_pair = "KJ: FIRTINA ÖNLEMİ - BALIKÇILARA UYARI"

    scenario(
        "eksik-ayrac",
        [
            *block(headline, pair),
            paragraph(follow_up, bold=True),
            paragraph(other_pair),
        ],
    )
    scenario(
        "ayrac-satirinda-metin",
        [
            *block(headline, pair),
            paragraph(f"{follow_up} *** KJ: BU SATIR - TÜMÜYLE ATILIR"),
            paragraph("LİMANDA YENİ DÜZENLEME BAŞLADI"),
            paragraph(other_pair),
        ],
    )
    scenario(
        "kj-onekleri",
        block(
            headline,
            pair,
            "Kj : BİLET SATIŞI - YENİ NOKTALAR",
            "kj AKŞAM SEFERİ - EK ARAÇLAR",
            "KJmetin - ALINMAYACAK SATIR",
        ),
    )
    scenario(
        "bos-kj",
        block(
            headline,
            pair,
            "KJ: ASCII TİRE -",
            "KJ: ORTA TİRE –",
            "KJ: UZUN TİRE —",
            "KJ: DİKEY ÇİZGİ |",
            "KJ: AYRAÇSIZ ALT BAŞLIK",
        ),
        [paragraph(headline)],
    )
    scenario("bes-karakter", block(headline, "KJ: Ş", "KJ: ŞĞÜÖÇ", pair))
    scenario(
        "alti-yirmi-karakter",
        block(headline, "KJ: ŞĞÜÖÇİ", "KJ: GÖLÜ-ŞEHRİ", "KJ: ABCDEFGHIJKLMNOPQRST"),
    )
    scenario(
        "blok-ici-tekrar",
        [
            *block(
                headline,
                "KJ: AYNI HABER - SON DURUM",
                "Kj : ayni  haber - son durum",
                "kj aynı haber - son durum",
            ),
            *block(follow_up, "KJ: AYNI HABER - SON DURUM"),
        ],
    )
    scenario(
        "basliksiz-blok",
        [
            paragraph("***"),
            paragraph("Kısa"),
            paragraph("KJ: DEVRALINAN HABER - İLK ALT SATIR"),
            *block(headline, "KJ: devralinan haber - İlk alt satir", pair),
            paragraph("***"),
            paragraph("KJ: SONDA KALAN HABER - BAŞLIKSIZ ALT SATIR"),
        ],
    )
    scenario(
        "siralama-numaralari",
        [
            *block(headline, pair),
            *block(follow_up, other_pair),
            *block("LİMANDA YENİ DÜZENLEME BAŞLADI", "KJ: LİMANDA DÜZENLEME - YENİ KURALLAR"),
            *block("KÖY YOLUNDA ONARIM TAMAMLANDI", "KJ: KÖY YOLU - ULAŞIMA AÇILDI"),
        ],
        [
            paragraph(f"1. {headline}"),
            paragraph(f"1- {follow_up}"),
            paragraph("5."),
            paragraph("1) LİMANDA YENİ DÜZENLEME BAŞLADI"),
            paragraph("KÖY YOLUNDA ONARIM TAMAMLANDI", numbered=True),
            "<w:p/>",
        ],
        numbered=True,
    )
    scenario(
        "tekrar-baslik",
        block(headline, pair),
        [paragraph(f"1. {headline}"), paragraph("2. şehirde yeni ulaşım planı")],
    )
    scenario(
        "esit-skor",
        [
            *block("İSTANBUL YAĞMUR ALARMI BAŞLADI", "KJ: İSTANBUL YAĞMUR - ULAŞIM UYARISI"),
            *block("ANKARA YAĞMUR ALARMI BAŞLADI", "KJ: ANKARA YAĞMUR - TRAFİK UYARISI"),
        ],
        [paragraph("YAĞMUR UYARISI")],
    )
    write_docx("coklu-dosya.haber-1.docx", block(headline, "KJ: ORTAK BAŞLIK - İLK DOSYA"))
    write_docx("coklu-dosya.haber-2.docx", block(follow_up, "KJ: ORTAK BAŞLIK - İKİNCİ DOSYA"))
    write_docx("coklu-dosya.siralama.docx", [paragraph("ORTAK BAŞLIK")])
    scenario(
        "satir-ici-kesme",
        [
            paragraph("***"),
            paragraph("ŞEHİRDE YENİ", "ULAŞIM PLANI", bold=True),
            paragraph("İ ı I i Ş Ğ Ü Ö Ç"),
            paragraph(pair),
        ],
        [paragraph("ŞEHİRDE YENİULAŞIM PLANI")],
    )
    scenario(
        "tablo-ici-kj",
        [
            paragraph("***"),
            paragraph(headline),
            '<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2400"/></w:tblGrid>'
            f"<w:tr><w:tc>{paragraph(pair)}</w:tc></w:tr></w:tbl>",
        ],
    )
    scenario("bos-belge", ["<w:p/>"])
    scenario("nel-paragrafi", [paragraph("\u0085"), *block(headline, pair)])
    scenario(
        "nfd-baslik",
        block("S\u0327EHI\u0307RDE YENİ ULAŞIM PLANI", "KJ: O\u0308NLEM - ULAŞIMDA DEĞİŞİKLİK"),
        [paragraph(headline)],
    )
    mixing_scenarios()


def story(title, spot, *body, bold_title=True, vtr=True):
    """D20: başlık, spot, VTR ve gövdeden oluşan haber metni (KJ'siz)."""
    lines = [paragraph(title, bold=bold_title), paragraph(spot, bold=True)]
    if vtr:
        lines.append(paragraph("VTR", bold=True))
    return lines + [paragraph(line) for line in body]


ULASIM = story(
    "ŞEHİRDE YENİ ULAŞIM PLANI",
    "BÜYÜKŞEHİR BELEDİYESİ YENİ ULAŞIM PLANINI AÇIKLADI… OTOBÜS GÜZERGÂHLARI DEĞİŞİYOR.",
    "BELEDİYE, OTOBÜS GÜZERGÂHLARININ YENİDEN DÜZENLENDİĞİNİ BİLDİRDİ.",
    "YENİ PLANLA AKTARMA NOKTALARI ARTIRILACAK VE SEFER SIKLIĞI YÜKSELECEK.",
)
FIRTINA = story(
    "KIYIDA FIRTINA ÖNLEMİ ALINDI",
    "METEOROLOJİ KUVVETLİ FIRTINA UYARISI YAPTI… LİMANLARDA ÖNLEM ALINDI.",
    "KARADENİZ KIYISINDA BALIKÇILAR TEKNELERİNİ LİMANA ÇEKTİ.",
    "VALİLİK, FIRTINA NEDENİYLE BALIKÇILARIN DENİZE AÇILMAMASI UYARISINDA BULUNDU.",
)
DEPREM = story(
    "DOĞUDA DEPREM TATBİKATI YAPILDI",
    "AFAD EKİPLERİ OKULLARDA DEPREM TATBİKATI DÜZENLEDİ… ÖĞRENCİLER TAHLİYE EDİLDİ.",
    "TATBİKATTA ÖĞRENCİLER BAHÇEDEKİ TOPLANMA ALANINA TAHLİYE EDİLDİ.",
    "AFAD GÖREVLİLERİ ÖĞRENCİLERE DEPREM ÇANTASI HAZIRLAMAYI ANLATTI.",
)
KJ_ULASIM = "KJ: ULAŞIM PLANI - OTOBÜS GÜZERGÂHLARI YENİDEN DÜZENLENDİ"
KJ_FIRTINA = "KJ: FIRTINA ÖNLEMİ - BALIKÇILARA DENİZE AÇILMAMA UYARISI"
KJ_DEPREM = "KJ: DEPREM TATBİKATI - ÖĞRENCİLER TOPLANMA ALANINA TAHLİYE EDİLDİ"


MIXING_OUT = OUT / "karisma"


def mixing_scenarios():
    """D20 (görev 016) karışma senaryoları; mevcut dosyalara dokunmaz.

    Legacy golden'ı olmadıkları için `fixtures/karisma/` alt klasörüne taşınırlar
    (`fixtures_golden.rs` yalnız üst klasördeki her DOCX için golden bekler).
    """
    _mixing_scenarios()
    MIXING_OUT.mkdir(parents=True, exist_ok=True)
    for path in OUT.glob("karisma-*.docx"):
        path.replace(MIXING_OUT / path.name)


def _mixing_scenarios():
    links = [paragraph("https://ornek.com/haber/1"), paragraph("https://ornek.com/haber/2")]
    # Açık karışma: ikinci haberin kalın başlığı, spotu ve VTR'si var; KJ'ler sonda toplu.
    scenario(
        "karisma-acik",
        [paragraph("***"), *ULASIM, *FIRTINA, paragraph(KJ_ULASIM), paragraph(KJ_FIRTINA)],
    )
    # Belirsiz: yalnız bağlantı satırlarından sonra başlık/spot/VTR'siz yeni metin.
    scenario(
        "karisma-belirsiz",
        [
            paragraph("***"),
            *ULASIM,
            *links,
            paragraph("KARADENİZ KIYISINDA BALIKÇILAR TEKNELERİNİ LİMANA ÇEKTİ."),
            paragraph("VALİLİK, FIRTINA NEDENİYLE BALIKÇILARIN DENİZE AÇILMAMASI UYARISINDA BULUNDU."),
            paragraph(KJ_ULASIM),
            paragraph(KJ_FIRTINA),
        ],
    )
    # Aynı konunun devamı: bağlantılardan sonra aynı haberin ikinci bölümü; üç KJ de aynı habere ait.
    scenario(
        "karisma-devam",
        [
            paragraph("***"),
            *ULASIM,
            paragraph("METRO HATTININ İKİNCİ AŞAMASI DA PLANA EKLENDİ."),
            *links,
            paragraph("ULAŞIM PLANINDA METRO HATTI UZATILACAK"),
            paragraph("BELEDİYE, METRO HATTININ İKİNCİ AŞAMASININ YIL SONUNDA BAŞLAYACAĞINI AÇIKLADI."),
            paragraph(KJ_ULASIM),
            paragraph("KJ: ULAŞIM PLANI - METRO HATTI İKİNCİ AŞAMAYLA UZATILACAK"),
            paragraph("KJ: METRO HATTI - İKİNCİ AŞAMA YIL SONUNDA BAŞLIYOR"),
        ],
    )
    # İkinci haberin başlığı kalın değil; gövde küçük harfli, VTR ve bağlantı yok.
    scenario(
        "karisma-kalin-degil",
        [
            paragraph("***"),
            paragraph("ŞEHİRDE YENİ ULAŞIM PLANI", bold=True),
            paragraph("Büyükşehir belediyesi yeni ulaşım planını açıkladı."),
            paragraph("Belediye, otobüs güzergâhlarının yeniden düzenlendiğini bildirdi."),
            paragraph("KIYIDA FIRTINA ÖNLEMİ ALINDI"),
            paragraph("Karadeniz kıyısında balıkçılar teknelerini limana çekti."),
            paragraph("Valilik, fırtına nedeniyle balıkçıların denize açılmaması uyarısında bulundu."),
            paragraph(KJ_ULASIM),
            paragraph(KJ_FIRTINA),
        ],
    )
    # Üç haber tek blokta.
    scenario(
        "karisma-uclu",
        [
            paragraph("***"),
            *ULASIM,
            *FIRTINA,
            *DEPREM,
            paragraph(KJ_ULASIM),
            paragraph(KJ_FIRTINA),
            paragraph(KJ_DEPREM),
        ],
    )


if __name__ == "__main__":
    main()
