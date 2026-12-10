"""029: 04 Şubat haber dosyasından sentetik DSF.docx üretir.

DSF = VTR'siz haber; biçim haber dosyasıyla aynıdır. Üç haber özgün paragraf XML'iyle
kopyalanır, `VTR` satırları atılır:
- DSÖ'DEN KANSER RAPORU ve SUÇA KARIŞAN ÇOCUKLAR!: yalnız VTR satırı yok.
- İSPANYA'DA SOSYAL MEDYA YASAĞI: kısa başlıklı varyant. Başlık "İSPANYA" (≤ 15
  karakter, başlık sayılmaz), spot yok ve ilk KJ alıntı KJ'si (üstü başlıktan farklı).

Çalıştırma (depo kökünden): python3 crates/kaje-core/tests/fixtures/dsf/make_dsf.py
"""

import re
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[5]
SAMPLES = ROOT / "samples" / "word"
OUT = Path(__file__).resolve().parent / "DSF.docx"
PARAGRAPH = re.compile(r"<w:p(?: [^>]*)?(?:/>|>.*?</w:p>)", re.S)
TEXT = re.compile(r"<w:t[^>]*>([^<]*)</w:t>")


def text(xml):
    return "".join(TEXT.findall(xml)).strip()


def source():
    for path in SAMPLES.iterdir():
        if path.name.startswith("04 ") and path.name.endswith("UBAT 2026.docx"):
            return path
    raise SystemExit("04 Şubat örneği bulunamadı")


def stories(paragraphs):
    found, current = [], []
    for paragraph in paragraphs:
        if "***" in text(paragraph):
            found.append(current)
            current = [paragraph]
        else:
            current.append(paragraph)
    found.append(current)
    return {text(story[1]): story for story in found if len(story) > 1}


def without_vtr(story):
    return [p for p in story if not re.match(r"VTR\b", text(p), re.I)]


def short_variant(story):
    separator, headline, _spot, *rest = without_vtr(story)
    short = headline.replace(text(headline), "İSPANYA")
    kjs = [p for p in rest if text(p).startswith("KJ")]
    quote = next(p for p in kjs if text(p).startswith('KJ: "'))
    body = [p for p in rest if p is not quote]
    first_kj = body.index(next(p for p in body if text(p).startswith("KJ")))
    return [separator, short, *body[:first_kj], quote, *body[first_kj:]]


def main():
    path = source()
    with ZipFile(path) as archive:
        parts = {name: archive.read(name) for name in archive.namelist()}
    document = parts["word/document.xml"].decode()
    start = document.index("<w:body>") + len("<w:body>")
    end = document.index("<w:sectPr")
    by_headline = stories(PARAGRAPH.findall(document[start:end]))
    chosen = [
        *without_vtr(by_headline["DSÖ'DEN KANSER RAPORU"]),
        *without_vtr(by_headline["SUÇA KARIŞAN ÇOCUKLAR!"]),
        *short_variant(by_headline["İSPANYA'DA SOSYAL MEDYA YASAĞI"]),
    ]
    parts["word/document.xml"] = (
        document[:start] + "".join(chosen) + document[end:]
    ).encode()
    with ZipFile(OUT, "w", ZIP_DEFLATED) as archive:
        for name in sorted(parts):
            info = ZipInfo(name, date_time=(2026, 2, 4, 0, 0, 0))
            info.compress_type = ZIP_DEFLATED
            archive.writestr(info, parts[name])
    print(f"{OUT.name}: {len(chosen)} paragraf")


if __name__ == "__main__":
    main()
