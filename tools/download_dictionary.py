"""Download and build standalone MiniTranslation word packs with Python 3.9+."""

import argparse
import csv
import hashlib
import http.client
import re
import shutil
import struct
import tempfile
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path


DEFAULT_DIR = Path(__file__).resolve().parents[1] / "dist" / "dictionaries"
ECDICT = "https://raw.githubusercontent.com/skywind3000/ECDICT/master/"
CEDICT = "https://raw.githubusercontent.com/rhcarvalho/cedict/main/"
SOURCES = {
    "ecdict.csv": ECDICT + "ecdict.csv",
    "cedict.txt": CEDICT + "cedict_1_0_ts_utf-8_mdbg.txt",
    "ECDICT-License.txt": ECDICT + "LICENSE",
    "CC-BY-SA-4.0.txt": "https://creativecommons.org/licenses/by-sa/4.0/legalcode.txt",
}
NORMALIZE = str.maketrans(
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ‘’‐‑", "abcdefghijklmnopqrstuvwxyz''--"
)
GLOSSES = re.compile(r"\\n|\r\n?|\n")
CEDICT_LINE = re.compile(r"^(\S+) (\S+) \[(.*?)\] /(.+)/$")


def download(url, path):
    print(f"Downloading {path.name} ...", flush=True)
    # Only append when the server confirms the precise byte interval. An
    # ignored Range or a changed resource returns 200 and restarts the file.
    total = None
    validator = None
    for attempt in range(5):
        try:
            start = path.stat().st_size if path.exists() and validator else 0
            headers = {"User-Agent": "MiniTranslation-Dictionary/1", "Accept-Encoding": "identity"}
            if start:
                headers["Range"] = f"bytes={start}-"
                headers["If-Range"] = validator
            request = urllib.request.Request(url, headers=headers)
            with urllib.request.urlopen(request, timeout=90) as response:
                tag = response.headers.get("ETag", "")
                token = tag if tag.startswith('"') else response.headers.get("Last-Modified")
                if response.status == 206 and start:
                    span = re.fullmatch(r"bytes (\d+)-(\d+)/(\d+)", response.headers.get("Content-Range", ""))
                    if (not span or int(span[1]) != start or token != validator
                            or (total is not None and int(span[3]) != total)
                            or int(span[2]) != int(span[3]) - 1):
                        validator = None
                        raise OSError("Invalid or changed partial response")
                    total = int(span[3])
                elif response.status == 200:
                    start = 0
                    length = response.headers.get("Content-Length")
                    total = int(length) if length else None
                    validator = token
                else:
                    raise OSError(f"Unexpected HTTP status {response.status}")
                with path.open("ab" if start else "wb") as out:
                    while chunk := response.read(128 * 1024):
                        out.write(chunk)
                        if out.tell() > 128 * 1024 * 1024:
                            raise ValueError(f"{url} exceeds 128 MiB")
                if total is not None and path.stat().st_size != total:
                    raise OSError(f"Incomplete download of {path.name}")
            return
        except (OSError, http.client.HTTPException) as exc:
            if attempt == 4:
                raise
            if getattr(exc, "code", None) == 416:
                validator = None
            print(f"Retrying {path.name} ({exc})", flush=True)
            time.sleep(2 ** attempt)


def clean(s):
    return " ".join(s.replace("\0", " ").split())


def add(entries, key, senses):
    word = clean(key).translate(NORMALIZE).encode("utf-8")
    if not word:
        return
    # Store one compact byte string per key instead of a list of Python strings.
    record = entries.get(word, b"")
    seen = set(record.split(b"\t")) if record else set()
    for sense in senses:
        if len(seen) >= 16:
            break
        value = clean(sense).encode("utf-8")
        if not value or value in seen:
            continue
        if len(word) + len(record) + len(value) + 2 > 65536:
            continue
        seen.add(value)
        record += (b"\t" if record else b"") + value
    if record:
        entries[word] = record


def english(path):
    entries = {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.reader(stream)
        header = next(reader)
        word = header.index("word")
        translation = header.index("translation")
        for row in reader:
            if len(row) > max(word, translation) and row[translation]:
                add(entries, row[word], GLOSSES.split(row[translation]))
    return entries


def chinese(path):
    entries = {}
    names = []
    notes = []
    with path.open(encoding="utf-8-sig") as stream:
        for line in stream:
            if line.startswith("#"):
                continue
            match = CEDICT_LINE.match(line.strip())
            if not match:
                continue
            traditional, simplified, pinyin, gloss = match.groups()
            # Put ordinary meanings before surnames, cross-references and classifiers.
            senses, extra = [], []
            for part in gloss.split("/"):
                secondary = part.startswith(("CL:", "surname ", "variant of ", "see ", "also written "))
                (extra if secondary else senses).append(part)
            for key in dict.fromkeys((simplified, traditional)):
                # CC-CEDICT uses capitalized pinyin for proper names.
                if pinyin[:1].isupper():
                    names.append((key, senses))
                else:
                    add(entries, key, senses)
                if extra:
                    notes.append((key, extra))
    for key, senses in names:
        add(entries, key, senses)
    for key, extra in notes:
        add(entries, key, extra)
    return entries


def write_pack(path, entries):
    # MTD1: u32le count, count+1 absolute u32le offsets and sorted UTF-8
    # records. Each record consists of a key and one or more tab-delimited senses.
    count = len(entries)
    offsets = bytearray(4 * (count + 1))
    with path.open("wb") as out:
        out.write(struct.pack("<4sI", b"MTD1", count))
        out.seek(len(offsets), 1)
        for index, word in enumerate(sorted(entries)):
            struct.pack_into("<I", offsets, 4 * index, out.tell())
            out.write(word + b"\t" + entries[word])
        size = out.tell()
        struct.pack_into("<I", offsets, 4 * count, size)
        out.seek(8)
        out.write(offsets)
    print(f"{path.name}: {count:,} keys, {size:,} bytes", flush=True)


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        while chunk := stream.read(256 * 1024):
            sha.update(chunk)
    return sha.hexdigest()


def build(source_dir, output):
    output.mkdir(parents=True, exist_ok=True)
    # The final rename must stay on the same volume as the output directory.
    with tempfile.TemporaryDirectory(dir=output) as temp:
        stage = Path(temp)
        for name in ("ECDICT-License.txt", "CC-BY-SA-4.0.txt"):
            shutil.copyfile(source_dir / name, stage / name)
        if "MIT License" not in (stage / "ECDICT-License.txt").read_text(encoding="utf-8"):
            raise ValueError("Unexpected ECDICT license, please review the upstream project")
        if "Attribution-ShareAlike 4.0" not in (stage / "CC-BY-SA-4.0.txt").read_text(encoding="utf-8"):
            raise ValueError("Unexpected CC BY-SA license document")
        for name, parser, pack in [
            ("ecdict.csv", english, "en-zh.mtd"),
            ("cedict.txt", chinese, "zh-en.mtd"),
        ]:
            print(f"Building {pack} ...", flush=True)
            entries = parser(source_dir / name)
            if len(entries) < 50_000:
                raise ValueError(f"Unexpectedly few entries in {name}, not replacing installed packs")
            write_pack(stage / pack, entries)
            del entries
        notices = f"""MiniTranslation offline dictionary packs
Generated {datetime.now(timezone.utc).date()} UTC

en-zh.mtd
ECDICT by skywind3000 and contributors
https://github.com/skywind3000/ECDICT
MIT license included in ECDICT-License.txt.
This edition extracts the headwords and Chinese translations, normalizes
keys, splits definition lines, removes duplicates and adds a binary index.
{SOURCES['ecdict.csv']}
SHA-256 {digest(source_dir / 'ecdict.csv')}

zh-en.mtd
CC-CEDICT by the CC-CEDICT community, published by MDBG
https://www.mdbg.net/chinese/dictionary?page=cc-cedict
Referenced work CEDICT, copyright (C) 1997, 1998 Paul Andrew Denisowski.
This edition indexes simplified and traditional headwords, omits phonetics,
splits and deduplicates glosses and moves some reference notes to the end.
Both the original dictionary and this adaptation are licensed under
Creative Commons Attribution-ShareAlike 4.0 International.
https://creativecommons.org/licenses/by-sa/4.0/
Full license included in CC-BY-SA-4.0.txt.
Mirror maintained by https://github.com/rhcarvalho/cedict
{SOURCES['cedict.txt']}
SHA-256 {digest(source_dir / 'cedict.txt')}

Both packs are limited to 16 senses and 65536 bytes per record.
Keep this attribution and the respective license with each distributed pack.
"""
        (stage / "SOURCES.txt").write_text(notices, encoding="utf-8")
        for name in ("ECDICT-License.txt", "CC-BY-SA-4.0.txt", "SOURCES.txt", "en-zh.mtd", "zh-en.mtd"):
            (stage / name).replace(output / name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=DEFAULT_DIR, help="destination directory")
    parser.add_argument("--source-dir", type=Path, help="reuse local inputs: " + ", ".join(SOURCES))
    args = parser.parse_args()
    if args.source_dir:
        build(args.source_dir, args.output)
    else:
        with tempfile.TemporaryDirectory() as temp:
            for name, url in SOURCES.items():
                download(url, Path(temp) / name)
            build(Path(temp), args.output)
    print("Installed", args.output.resolve())


if __name__ == "__main__":
    main()
