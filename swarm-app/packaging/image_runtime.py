"""Validate the explicitly selected macOS image runtime before packaging.

No downloads, installation or execution. A local checksum is an identity pin,
not proof that an arbitrary binary came from the stated upstream source.
"""
import hashlib
from pathlib import Path

NOTICES = (
    'LICENSE-stable-diffusion-cpp.txt',
    'LICENSE-ggml.txt',
    'LICENSE-darts-clone.txt',
    'LICENSE-oniguruma.txt',
    'LICENSE-utf8proc.txt',
    'LICENSE-zip.txt',
    'LICENSE-json-header.txt',
    'LICENSE-httplib-header.txt',
    'LICENSE-stb-header.txt',
)


def stage_notices(target):
    """Copy the reviewed license texts next to the bundled runtime."""
    source = Path(__file__).resolve().parents[2] / 'docs/licenses/image-runtime'
    target = Path(target)
    for name in NOTICES:
        notice = source / name
        if not notice.is_file():
            raise SystemExit(f'Missing image runtime notice: {name}')
        (target / name).write_bytes(notice.read_bytes())


def validate_runtime(path, expected_sha256):
    """Reject anything except the explicitly approved macOS ARM64 runtime."""
    if (len(expected_sha256) != 64
            or any(ch not in '0123456789abcdef' for ch in expected_sha256)):
        raise SystemExit('An explicit lowercase runtime SHA256 is required.')
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise SystemExit('A regular image runtime is required.')
    meta = path.stat()
    if not 64 <= meta.st_size <= 100 * 1024 * 1024 or not meta.st_mode & 0o111:
        raise SystemExit('A bounded executable image runtime is required.')
    digest = hashlib.sha256()
    with path.open('rb') as source:
        header = source.read(64)
        if (header[:4] != b'\xcf\xfa\xed\xfe'
                or int.from_bytes(header[4:8], 'little') != 0x0100000c
                or int.from_bytes(header[12:16], 'little') != 2):
            raise SystemExit('An ARM64 macOS image runtime is required.')
        digest.update(header)
        for chunk in iter(lambda: source.read(1024 * 1024), b''):
            digest.update(chunk)
    if digest.hexdigest() != expected_sha256:
        raise SystemExit('Image runtime does not match the approved SHA256.')
    return digest.hexdigest()
