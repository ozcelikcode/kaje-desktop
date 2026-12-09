"""Build a portable ZIP using the PDFium release pinned in release.yml."""

import argparse
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path, PurePosixPath
from shutil import copyfileobj
from tarfile import open as open_tar
from tempfile import TemporaryDirectory
from urllib.request import urlopen
from zipfile import ZIP_DEFLATED, ZipFile


MAX_DOWNLOAD_BYTES = 8 * 1024 * 1024
LICENSES = PurePosixPath("licenses")


def add_pdfium(package):
    with urlopen(os.environ["PDFIUM_URL"], timeout=60) as response:
        archive = response.read(MAX_DOWNLOAD_BYTES + 1)
    if len(archive) > MAX_DOWNLOAD_BYTES:
        raise ValueError("PDFium arşivi boyut sınırını aşıyor.")
    digest = sha256(archive).hexdigest()
    if digest != os.environ["PDFIUM_SHA256"]:
        raise ValueError(f"PDFium SHA-256 uyuşmuyor: {digest}")
    print(f"PDFium SHA-256: {digest}")

    with open_tar(fileobj=BytesIO(archive), mode="r:gz") as pdfium:
        members = {
            pdfium.getmember("bin/pdfium.dll"): "pdfium.dll",
            pdfium.getmember("LICENSE"): "licenses/pdfium-LICENSE.txt",
        }
        for member in pdfium.getmembers():
            path = PurePosixPath(member.name)
            if path.parent == LICENSES and member.isfile():
                members[member] = (LICENSES / "pdfium" / path.name).as_posix()

        for member, name in members.items():
            if not member.isfile():
                raise ValueError(f"PDFium arşivinde normal dosya bekleniyor: {member.name}")
            with pdfium.extractfile(member) as source, package.open(name, mode="w") as destination:
                copyfileobj(source, destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("notices", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent) as staging:
        pending = Path(staging) / args.output.name
        with ZipFile(pending, "w", compression=ZIP_DEFLATED) as package:
            package.write(args.exe, "kaje-desktop.exe")
            package.write(args.notices, "THIRD_PARTY_LICENSES.html")
            package.write(Path(__file__).with_name("BENIOKU.txt"), "BENIOKU.txt")
            licenses = Path(__file__).resolve().parent.parent / "licenses"
            for name in ("slint-Royalty-free-2.0.md", "inter-OFL.txt"):
                package.write(licenses / name, (LICENSES / name).as_posix())
            add_pdfium(package)
        pending.replace(args.output)
    print(args.output)


if __name__ == "__main__":
    main()
