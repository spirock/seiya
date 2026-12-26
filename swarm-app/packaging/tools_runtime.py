"""Verify the bundled Seiya Tools runtime without executing it."""
import hashlib
import re
import shutil

FILES = ('seiya-tools', 'rg', 'LICENSES.txt')


def verify(directory, hashes, check_binary):
    if not isinstance(hashes, dict) or set(hashes) != set(FILES):
        raise SystemExit('Invalid Seiya Tools manifest.')
    for name in FILES:
        path = directory / name
        if (not path.is_file() or path.is_symlink()
                or not re.fullmatch(r'[0-9a-f]{64}', hashes[name])
                or hashlib.sha256(path.read_bytes()).hexdigest() != hashes[name]):
            raise SystemExit(f'Seiya Tools hash mismatch: {name}')
        if name != 'LICENSES.txt':
            check_binary(path, True, 'arm64')


def stage(source, destination, check_binary):
    destination.mkdir(parents=True)
    hashes = {}
    for name in FILES:
        original = source / name
        if not original.is_file() or original.is_symlink():
            raise SystemExit(f'Missing regular Seiya Tools file: {name}')
        target = destination / name
        shutil.copyfile(original, target)
        target.chmod(0o644 if name == 'LICENSES.txt' else 0o755)
        hashes[name] = hashlib.sha256(target.read_bytes()).hexdigest()
    verify(destination, hashes, check_binary)
    return hashes
