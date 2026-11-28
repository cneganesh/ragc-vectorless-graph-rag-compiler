"""Run the mixed-source snapshot experiment through the Rust CLI and Python adapter."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from ragc_snapshot import Snapshot


def write_pdf(path):
    # One ordinary indirect content stream per page, using a standard font.
    pages = [
        ["Service architecture"],
        ["Billing depends on Ledger.", "Billing depends on Archive.", "Billing does not depend on Shadow."],
    ]
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [4 0 R 6 0 R] /Count 2 >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ]
    for page, lines in enumerate(pages):
        stream_id = 5 + page * 2
        objects.append((
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            f"/Resources << /Font << /F1 3 0 R >> >> /Contents {stream_id} 0 R >>"
        ).encode())
        stream = "\n".join(
            f"BT /F1 12 Tf 40 {740 - line * 18} Td ({text}) Tj ET"
            for line, text in enumerate(lines)
        ).encode()
        objects.append(f"<< /Length {len(stream)} >>\nstream\n".encode() + stream + b"\nendstream")
    pdf = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for number, obj in enumerate(objects, 1):
        offsets.append(len(pdf))
        pdf.extend(f"{number} 0 obj\n".encode() + obj + b"\nendobj\n")
    xref = len(pdf)
    pdf.extend(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    for offset in offsets[1:]:
        pdf.extend(f"{offset:010} 00000 n \n".encode())
    pdf.extend(f"trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    path.write_bytes(pdf)


def prepare(folder):
    files = {
        "owners-old.txt": "Ledger is owned by Blue.\n",
        "owners-new.txt": "Current owner directory\nLedger is owned by Green.\n",
        "owners-private.txt": "Ledger is owned by Security.\n",
        "archive.csv": "service,relation,value\nArchive,owner,Records\n",
        "disagreement.csv": "service,relation,value\nLedger,owner,Red\n",
        "hidden.txt": "Billing depends on Private.\nPrivate is owned by Hidden.\n",
    }
    for name, content in files.items():
        (folder / name).write_text(content, encoding="utf-8", newline="\n")
    write_pdf(folder / "architecture.pdf")

    rows = [
        ("architecture", "v1", "architecture.pdf", 0, 70, ["staff", "security"]),
        ("owner-directory", "v1", "owners-old.txt", 0, 70, ["staff"]),
        ("owner-directory", "v2", "owners-new.txt", 20, 70, ["staff"]),
        ("owner-directory", "v3", "owners-private.txt", 35, 45, ["security"]),
        ("archive", "v1", "archive.csv", 0, 70, ["staff", "security"]),
        ("disagreement", "v1", "disagreement.csv", 25, 35, ["staff"]),
        ("hidden", "v1", "hidden.txt", 0, 70, ["security"]),
    ]
    manifest = folder / "sources.json"
    keys = ("source", "version", "file", "effective_at", "expires_at", "audience")
    manifest.write_text(json.dumps([dict(zip(keys, row, strict=True)) for row in rows]), encoding="utf-8")
    return manifest


def check(binary, folder):
    manifest = prepare(folder)
    artifact = folder / "team.ragc"
    compile_args = [str(binary), "snapshot", "compile", "--manifest", str(manifest), "--out", str(artifact)]
    result = subprocess.run(compile_args, check=True, capture_output=True, text=True, timeout=30)
    report = json.loads(result.stdout)
    assert report == {
        "sources": 7, "facts": 9, "pdf_pages": 2,
        "textless_pdf_pages": 0, "unrecognized_lines": 3,
    }, report
    snapshot = Snapshot(artifact, binary=binary)
    for service, as_of, groups, status, pairs, missing in [
        ("Billing", 10, ("staff",), "verified", [("Archive", "Records"), ("Ledger", "Blue")], []),
        ("Billing", 20, ("staff",), "verified", [("Archive", "Records"), ("Ledger", "Green")], []),
        ("Billing", 25, ("staff",), "conflicting",
         [("Archive", "Records"), ("Ledger", "Green"), ("Ledger", "Red")], []),
        ("Billing", 35, ("staff",), "unverified", [("Archive", "Records")], ["Ledger"]),
        ("Billing", 35, ("security",), "verified",
         [("Archive", "Records"), ("Ledger", "Security"), ("Private", "Hidden")], []),
        ("Billing", 45, ("staff",), "unverified", [("Archive", "Records")], ["Ledger"]),
        ("Billing", 20, (), "unverified", [], []),
        ("Unknown", 20, ("staff",), "unverified", [], []),
    ]:
        response = snapshot.dependency_owners(service, as_of=as_of, groups=groups)
        assert response["status"] == status, response
        assert response["missing_owners"] == missing, response
        assert [(proof["dependency"], proof["owner"]) for proof in response["proofs"]] == pairs, response

    current = snapshot.dependency_owners("Billing", as_of=20, groups=("staff",))
    archive, ledger = current["proofs"]
    assert archive["evidence"][1]["line"] == 2
    assert archive["evidence"][1]["excerpt"] == "Archive,owner,Records"
    pdf_citation, text_citation = ledger["evidence"]
    assert pdf_citation["file"] == "architecture.pdf" and pdf_citation["page"] == 2
    assert pdf_citation["excerpt"] == "Billing depends on Ledger."
    assert pdf_citation["sha256"] == hashlib.sha256((folder / "architecture.pdf").read_bytes()).hexdigest()
    assert text_citation["file"] == "owners-new.txt" and text_citation["line"] == 2
    assert text_citation["version"] == "v2"
    assert "Private" not in json.dumps(current)

    original = artifact.read_bytes()
    assert original.startswith(b"SQLite format 3\0")
    repeat = subprocess.run(compile_args, capture_output=True, text=True, timeout=30)
    assert repeat.returncode and artifact.read_bytes() == original, repeat.stderr
    (folder / "architecture.pdf").write_bytes(b"invalid PDF")
    failed = folder / "failed.ragc"
    error = subprocess.run([*compile_args[:-1], str(failed)], capture_output=True, text=True, timeout=30)
    assert error.returncode and not failed.exists(), error.stderr
    assert snapshot.dependency_owners("Billing", as_of=20, groups=("staff",)) == current
    print("Mixed-source snapshot: 8/8 labeled queries, PDF/text/CSV citations verified")
    print("Immutable output, malformed input rejection, and source-independent querying verified")
    print(json.dumps(current, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="ragc-snapshot-") as temporary:
        try:
            check(args.binary.resolve(), Path(temporary))
        except subprocess.CalledProcessError as error:
            raise SystemExit(error.stderr or str(error)) from None


if __name__ == "__main__":
    main()
