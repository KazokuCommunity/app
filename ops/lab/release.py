"""Latihan F1 pada katalog lokal kosong. Jalankan dari root setelah login CLI."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
import uuid

api = "http://127.0.0.1:8080/api/v1"
web = "http://localhost:5173/api/v1/public"
target = "linux-x86_64"
version = "0.0.1-lab." + uuid.uuid4().hex[:12]


def cli(*args):
    raw = subprocess.check_output([os.getenv("ZOKU_CLI", "zoku"), *args], timeout=30)
    return json.loads(raw)


def catalog():
    with urllib.request.urlopen(web + "/launcher-releases?channel=stable", timeout=5) as response:
        return json.load(response)["data"]


def validate(expected):
    job = cli("release", "validate", release)["job_id"]
    for _ in range(30):
        state = cli("job", "show", job)["state"]
        if state in ("failed", "done"):
            assert state == expected, state
            print("Validasi", state)
            return
        time.sleep(0.5)
    raise TimeoutError(job)


def rejected(url, code):
    try:
        urllib.request.urlopen(url, timeout=5).close()
    except urllib.error.HTTPError as exc:
        assert exc.code == code, exc.code
        return
    raise AssertionError(url)


if os.getenv("ZOKU_ENV") != "local" or not __debug__:
    raise SystemExit("Khusus lab lokal dengan pemeriksaan Python aktif")
if catalog():
    raise SystemExit("Katalog harus kosong. Rilis yang sudah ada tidak akan diubah.")
rejected(api + "/staff/channels/" + target + "-stable", 401)
flags = ["--target", target, "--version", version]
key = str(uuid.uuid4())
create = ["release", "create", *flags, "--notes", "Contoh F1, bukan installer.", "--key", key]
release = cli(*create)["id"]
assert cli(*create)["id"] == release
print("Draf", release)
with tempfile.TemporaryDirectory() as directory:
    file = Path(directory) / "fixture.txt"
    if os.getenv("ZOKU_LAB_ARTIFACT"):
        file = Path(os.environ["ZOKU_LAB_ARTIFACT"]).resolve(strict=True)
    else:
        file.write_text("Kazoku F1 " + version)
    upload = ["release", "upload", release, *flags, "--file", str(file)]
    cli(*upload, "--signature", base64.b64encode(bytes(64)).decode())
    validate("failed")
    assert catalog() == []
    artifact = cli(*upload)["artifact_id"]
    validate("done")
    cli("release", "promote", release, "--target", target)
    try:
        [item] = catalog()
        assert item["artifact_id"] == artifact and item["experimental"]
        url = web + "/downloads/" + artifact
        with urllib.request.urlopen(url, timeout=10) as response:
            content = response.read()
        assert content == file.read_bytes()
        assert hashlib.sha256(content).hexdigest() == item["sha256"]
        print("Unduhan dan SHA-256 cocok", len(content), "byte")
    finally:
        cli("release", "withdraw", release, "--reason", "Latihan F1 selesai")
    assert catalog() == []
    rejected(url, 410)
    print("Katalog kosong, tautan ditarik HTTP 410")
