"""Synthetic image runtime validation; no binary is executed."""
import hashlib
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

PACKAGING = Path(__file__).resolve().parents[1] / 'packaging'
sys.path.insert(0, str(PACKAGING))
spec = importlib.util.spec_from_file_location('image_runtime', PACKAGING / 'image_runtime.py')
runtime = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runtime)
sys.modules['image_runtime'] = runtime
import build


class ImageRuntimePackagingTests(unittest.TestCase):
    def test_rejects_different_hash_and_accepts_matching_synthetic_arm64(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'sd-cli'
            header = bytearray(256)
            header[:4] = b'\xcf\xfa\xed\xfe'
            header[4:8] = (0x0100000c).to_bytes(4, 'little')
            header[12:16] = (2).to_bytes(4, 'little')
            path.write_bytes(header)
            path.chmod(0o755)
            with self.assertRaises(SystemExit):
                runtime.validate_runtime(path, '0' * 64)
            digest = hashlib.sha256(header).hexdigest()
            self.assertEqual(runtime.validate_runtime(path, digest), digest)
            path.write_bytes(b'not a Mach-O' + b'\0' * 244)
            with self.assertRaises(SystemExit):
                runtime.validate_runtime(path, digest)

    def test_rejects_symlink(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / 'source'
            source.write_bytes(b'\0' * 256)
            link = root / 'sd-cli'
            link.symlink_to(source)
            with self.assertRaises(SystemExit):
                runtime.validate_runtime(link, '0' * 64)

    def test_runtime_is_staged_and_tampering_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binaries = root / 'bin'
            binaries.mkdir()
            header = bytearray(256)
            header[:4] = b'\xcf\xfa\xed\xfe'
            header[4:8] = (0x0100000c).to_bytes(4, 'little')
            header[12:16] = (2).to_bytes(4, 'little')
            for name in ('seiya-desktop', 'seiya-server', 'sd-cli'):
                path = binaries / name
                path.write_bytes(header)
                path.chmod(0o755)
            digest = hashlib.sha256(header).hexdigest()
            stage = root / 'stage'
            with mock.patch.object(build, 'compiled_runtime_identity', return_value=digest):
                build.rust_stage(stage, binaries, True, 'arm64',
                                 image_runtime=binaries / 'sd-cli',
                                 image_runtime_sha256=digest)
            with mock.patch.object(build, 'compiled_runtime_identity', return_value='0' * 64):
                with self.assertRaises(SystemExit):
                    build.rust_stage(root / 'stage-bad', binaries, True, 'arm64',
                                     image_runtime=binaries / 'sd-cli',
                                     image_runtime_sha256=digest)
            build.verify_rust_stage(stage, True, 'arm64')
            notices = stage / 'Applications/Seiya Desktop.app/Contents/Resources/sdcpp'
            for name in runtime.NOTICES:
                notice = notices / name
                self.assertTrue(notice.is_file())
                self.assertEqual(
                    notice.read_bytes(),
                    (Path(runtime.__file__).resolve().parents[2]
                     / 'docs/licenses/image-runtime' / name).read_bytes())
            packaged = notices / 'build/bin/sd-cli'
            self.assertEqual(packaged.read_bytes(), header)
            packaged.write_bytes(b'\0' * 256)
            with self.assertRaises(SystemExit):
                build.verify_rust_stage(stage, True, 'arm64')


if __name__ == '__main__':
    unittest.main()
