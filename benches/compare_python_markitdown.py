"""Reproducible helper to benchmark Python `markitdown` on a synthetic mixed corpus.

Install once with:
    pip install markitdown

Run from the repository root:
    python benches/compare_python_markitdown.py
"""

from __future__ import annotations

import os
import tempfile
import time
import tracemalloc
import zipfile
from pathlib import Path


def make_sample_html(idx: int) -> bytes:
    return (
        f"<!doctype html><html><body><h1>DevBox Quarterly Report {idx}</h1>"
        f"<p>Converted in <strong>Python markitdown</strong>.</p>"
        f"<ul><li>HTML parsing</li><li>Batch execution</li></ul></body></html>"
    ).encode("utf-8")


def make_sample_docx(idx: int) -> bytes:
    buf = tempfile.SpooledTemporaryFile()
    xml = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
        f"<w:body><w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Architecture Spec {idx}</w:t></w:r></w:p>"
        "<w:p><w:r><w:t>Paragraph body for comparison benchmark.</w:t></w:r></w:p></w:body></w:document>"
    )
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr(
            "[Content_Types].xml",
            '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="xml" ContentType="application/xml"/></Types>',
        )
        zf.writestr("word/document.xml", xml)
    buf.seek(0)
    return buf.read()


def main() -> None:
    try:
        from markitdown import MarkItDown
    except ImportError:
        print("Python package 'markitdown' is not installed. Install with: pip install markitdown")
        return

    md = MarkItDown()
    for count in (1, 50, 200):
        with tempfile.TemporaryDirectory() as tmp:
            files: list[Path] = []
            for i in range(count):
                if i % 2 == 0:
                    p = Path(tmp) / f"report_{i:03d}.html"
                    p.write_bytes(make_sample_html(i))
                else:
                    p = Path(tmp) / f"spec_{i:03d}.docx"
                    p.write_bytes(make_sample_docx(i))
                files.append(p)

            tracemalloc.start()
            t0 = time.perf_counter()
            ok = 0
            for path in files:
                res = md.convert(str(path))
                if res and res.text_content:
                    ok += 1
            elapsed_ms = (time.perf_counter() - t0) * 1000.0
            _, peak_bytes = tracemalloc.get_traced_memory()
            tracemalloc.stop()
            print(
                f"python_markitdown count={count} ok={ok}/{count} "
                f"elapsed_ms={elapsed_ms:.2f} peak_traced_kib={peak_bytes / 1024:.1f} pid={os.getpid()}"
            )


if __name__ == "__main__":
    main()
