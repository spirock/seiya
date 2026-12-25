"""Archive/staging tests with synthetic binary headers, never executed as code."""
import hashlib
import importlib.util
import io
import json
import plistlib
import subprocess
import sys
import tarfile
import tempfile
import re
import shutil
import struct
import unittest
from pathlib import Path
from unittest import mock


SCRIPT = Path(__file__).resolve().parents[1] / 'packaging/build.py'
spec = importlib.util.spec_from_file_location('rust_packaging', SCRIPT)
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)


def binaries(root, mac=False, arch='amd64'):
    root.mkdir()
    for name in ('seiya-desktop', 'seiya-server'):
        header = bytearray(64)
        if mac:
            header[:4] = b'\xcf\xfa\xed\xfe'
            header[4:8] = {'amd64': 0x01000007, 'arm64': 0x0100000C}[arch].to_bytes(4, 'little')
            header[12:16] = (2).to_bytes(4, 'little')
        else:
            header[:7] = b'\x7fELF\x02\x01\x01'
            header[16:18] = (3).to_bytes(2, 'little')
            header[18:20] = {'amd64': 62, 'arm64': 183}[arch].to_bytes(2, 'little')
        (root / name).write_bytes(header + b'synthetic archive fixture, not executable code')
        (root / name).chmod(0o755)
    (root / 'not-selected.gguf').write_bytes(b'not a real model')
    return root


def members(deb):
    raw = deb.read_bytes()
    assert raw[:8] == b'!<arch>\n'
    offset, result = 8, {}
    while offset < len(raw):
        header = raw[offset:offset + 60]
        size = int(header[48:58])
        result[header[:16].decode().strip().rstrip('/')] = raw[offset + 60:offset + 60 + size]
        offset += 60 + size + size % 2
    return result


class RustPackagingTests(unittest.TestCase):
    def test_rust_package_version_matches_workspace_without_changing_legacy(self):
        workspace = (build.ROOT.parent / 'Cargo.toml').read_text()
        package = workspace.split('[workspace.package]', 1)[1].split('[', 1)[0]
        version = re.search(r'^version = "([^"]+)"$', package, re.MULTILINE)
        self.assertIsNotNone(version)
        self.assertEqual(build.RUST_VERSION, version.group(1))
        self.assertEqual(build.VERSION, '0.1.0')

    def test_approved_icon_manifest_and_multiresolution_containers(self):
        folder = build.ROOT / 'packaging/icons'
        manifest = json.loads((folder / 'manifest.json').read_text())
        source = build.ROOT.parent / manifest['source']
        self.assertEqual(hashlib.sha256(source.read_bytes()).hexdigest(), manifest['source_sha256'])
        for size in build.ICON_SIZES:
            png = build.icon_asset(f'seiya-{size}.png')
            self.assertEqual(png[:8], b'\x89PNG\r\n\x1a\n')
            self.assertEqual(struct.unpack('>II', png[16:24]), (size, size))
        ico = build.icon_asset('seiya.ico')
        self.assertEqual(struct.unpack('<HHH', ico[:6]), (0, 1, 7))
        offset = 6 + 7 * 16
        for index, size in enumerate((16, 24, 32, 48, 64, 128, 256)):
            w, h, colors, reserved, planes, bits, length, start = struct.unpack_from('<BBBBHHII', ico, 6 + index * 16)
            self.assertEqual((w, h, colors, reserved, planes, bits, start), (size % 256, size % 256, 0, 0, 1, 32, offset))
            self.assertEqual(ico[start:start + length], build.icon_asset(f'seiya-{size}.png'))
            offset += length
        self.assertEqual(offset, len(ico))
        icns = build.icon_asset('seiya.icns')
        self.assertEqual(icns[:4], b'icns')
        self.assertEqual(struct.unpack('>I', icns[4:8])[0], len(icns))
        offset = 8
        for kind, size in [(b'icp4', 16), (b'icp5', 32), (b'icp6', 64), (b'ic07', 128), (b'ic08', 256), (b'ic09', 512), (b'ic10', 1024)]:
            self.assertEqual(icns[offset:offset + 4], kind)
            length = struct.unpack('>I', icns[offset + 4:offset + 8])[0]
            self.assertEqual(icns[offset + 8:offset + length], build.icon_asset(f'seiya-{size}.png'))
            offset += length
        self.assertEqual(offset, len(icns))
        with self.assertRaises(SystemExit): build.icon_asset('../seiya.ico')

    def test_icons_are_registered_hashed_and_tampering_is_rejected(self):
        for mac in (False, True):
            with self.subTest(mac=mac), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp); source = binaries(root / 'bin', mac=mac)
                stage = root / 'stage'; build.rust_stage(stage, source, mac, 'amd64', '2.39')
                mapping = build.rust_icons(mac)
                for dest, name in mapping.items():
                    self.assertEqual((stage / dest).read_bytes(), build.icon_asset(name))
                if mac:
                    plist = plistlib.loads((stage / 'Applications/Seiya Desktop.app/Contents/Info.plist').read_bytes())
                    self.assertEqual(plist['CFBundleName'], 'Seiya')
                    self.assertEqual(plist['CFBundleIconFile'], 'seiya.icns')
                else:
                    self.assertIn('Icon=seiya\n', (stage / 'usr/share/applications/seiya-rust.desktop').read_text())
                target = stage / next(iter(mapping)); target.write_bytes(b'tampered icon')
                with self.assertRaises(SystemExit): build.verify_rust_stage(stage, mac, 'amd64')

    def test_rust_dmg_contains_app_and_applications_link_not_nested_installer(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);source=binaries(root/'bin',mac=True,arch='arm64');output=root/'test.dmg'
            def command(argv,**kwargs):
                if argv[0]=='/usr/bin/xattr':return
                self.assertEqual(argv[:2],['hdiutil','create'])
                folder=Path(argv[argv.index('-srcfolder')+1])
                self.assertEqual({p.name for p in folder.iterdir()},{'Seiya Desktop.app','Applications','README.md','SHA256SUMS'})
                self.assertTrue((folder/'Applications').is_symlink());self.assertEqual((folder/'Applications').readlink(),Path('/Applications'))
                self.assertEqual((folder/'Seiya Desktop.app/Contents/MacOS/seiya-desktop').read_bytes(),(source/'seiya-desktop').read_bytes())
                self.assertFalse(any(p.suffix=='.pkg' for p in folder.rglob('*')))
                for line in (folder/'SHA256SUMS').read_text().splitlines():
                    digest,name=line.split('  ',1);self.assertFalse((folder/name).is_symlink());self.assertEqual(hashlib.sha256((folder/name).read_bytes()).hexdigest(),digest)
                self.assertIn('Drag Seiya Desktop.app',(folder/'README.md').read_text())
                shutil.copytree(folder,root/'mounted-fixture',symlinks=True)
                output.write_bytes(b'synthetic dmg')
            with mock.patch.object(build.shutil,'which',return_value='/usr/bin/hdiutil'),mock.patch.object(build.subprocess,'run',side_effect=command):
                build.rust_dmg(output,source,'arm64',revision='b'*40)
            self.assertTrue(output.is_file())
            inspected=subprocess.run([sys.executable,str(SCRIPT.parent/'inspect_dmg.py'),str(root/'mounted-fixture'),'--arch','arm64','--revision','b'*40],capture_output=True,text=True)
            self.assertEqual(inspected.returncode,0,inspected.stderr)
            (root/'mounted-fixture/foreign.pkg').write_bytes(b'not allowed')
            inspected=subprocess.run([sys.executable,str(SCRIPT.parent/'inspect_dmg.py'),str(root/'mounted-fixture'),'--arch','arm64'],capture_output=True,text=True)
            self.assertNotEqual(inspected.returncode,0)
    def test_debian_arch_payload_hashes_no_python_or_install_hooks(self):
        for arch in ('amd64', 'arm64'):
            with self.subTest(arch=arch), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                source = binaries(root / 'bin', arch=arch)
                output = root / 'test.deb'
                build.rust_deb(output, source, arch, '2.39')
                parts = members(output)
                with tarfile.open(fileobj=io.BytesIO(parts['control.tar.gz'])) as archive:
                    self.assertEqual(archive.getnames(), ['./control'])
                    control = archive.extractfile('./control').read().decode()
                    self.assertIn('Package: seiya-rust-experimental\n', control)
                    self.assertIn(f'Architecture: {arch}\n', control)
                    self.assertIn('Depends: libc6 (>= 2.39), libgcc-s1\n', control)
                    self.assertNotIn('Depends: python', control)
                with tarfile.open(fileobj=io.BytesIO(parts['data.tar.gz'])) as archive:
                    names = archive.getnames()
                    for directory in (
                        './usr',
                        './usr/lib',
                        './usr/lib/seiya-rust',
                        './usr/lib/seiya-rust/bin',
                        './usr/share',
                        './usr/share/doc/seiya-rust-experimental',
                    ):
                        self.assertEqual(archive.getmember(directory).type, tarfile.DIRTYPE)
                    self.assertNotIn('./usr/bin/seiya', names)
                    self.assertFalse(any(n.endswith(('.py', '.gguf', '.pem', '.der')) for n in names))
                    info = json.load(archive.extractfile('./usr/share/doc/seiya-rust-experimental/BUILD-INFO.json'))
                    for name in ('seiya-desktop', 'seiya-server'):
                        member = archive.getmember('./usr/lib/seiya-rust/bin/' + name)
                        self.assertEqual(member.mode, 0o755)
                        payload = archive.extractfile(member).read()
                        self.assertEqual(payload, (source / name).read_bytes())
                        self.assertEqual(hashlib.sha256(payload).hexdigest(), info['binaries'][name])
                    wrapper = archive.extractfile('./usr/bin/seiya-rust').read().decode()
                    self.assertIn('exec "/usr/lib/seiya-rust/bin/seiya-desktop" "$@"', wrapper)
                    self.assertEqual(info['arch'], arch)

    def test_mac_bundle_keeps_legacy_separate_and_uses_explicit_native_launcher(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin', mac=True, arch='arm64')
            stage = root / 'stage'
            build.rust_stage(stage, source, True, 'arm64')
            app = stage / 'Applications/Seiya Desktop.app/Contents'
            plist = plistlib.loads((app / 'Info.plist').read_bytes())
            self.assertEqual(plist['CFBundleIdentifier'], 'local.seiya.rust.experimental')
            self.assertFalse((stage / 'Applications/Seiya.app').exists())
            self.assertFalse((stage / 'usr/local/bin/seiya').exists())
            launcher = (app / 'Resources/Seiya.command').read_text()
            self.assertIn('"$HERE/../MacOS/seiya-desktop" --launch', launcher)
            self.assertIn('"$HERE/seiya-desktop" --launch', (app / 'MacOS/Seiya').read_text())
            self.assertNotIn('--serve', launcher)
            self.assertNotIn('python', launcher.lower())
            self.assertFalse(any(p.suffix in ('.py', '.gguf', '.der') for p in stage.rglob('*')))
            self.assertEqual((app / 'MacOS/seiya-desktop').read_bytes(), (source / 'seiya-desktop').read_bytes())
            self.assertTrue((app / 'Resources/desktop.example.json').is_file())
            self.assertTrue((app / 'Resources/local-models.example.json').is_file())
            self.assertTrue((app / 'Resources/LOCAL_MODELS.md').is_file())
            self.assertTrue((app / 'Resources/BACKENDS_LOCALES.md').is_file())
            for name in ('IMAGENES_DESDE_CHAT.md','RESIDENCIA_NATIVA.md','PRUEBA_INSTALADOR.md','CHAT_TEXTO.md','desktop-chat-images.example.json','local-models-images.example.json'):
                self.assertTrue((app / 'Resources' / name).is_file(), name)
            self.assertTrue(json.loads((app / 'Resources/desktop-chat-images.example.json').read_text())['chat_images'])

    def test_wrong_os_arch_symlinks_and_nonexecutables_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin')
            file = source / 'seiya-desktop'
            for mac, arch in [(True, 'amd64'), (False, 'arm64'), (False, 'all')]:
                with self.assertRaises(SystemExit): build.rust_binary(file, mac, arch)
            file.chmod(0o644)
            with self.assertRaises(SystemExit): build.rust_binary(file, False, 'amd64')
            file.chmod(0o755)
            link = root / 'link'; link.symlink_to(file)
            with self.assertRaises(SystemExit): build.rust_binary(link, False, 'amd64')
            file.write_bytes(b'#!/bin/sh\nexit 99\n')
            with self.assertRaises(SystemExit): build.rust_binary(file, False, 'amd64')

    def test_pkg_stages_only_and_never_invokes_installer(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin', mac=True)
            calls = []
            def run(command, **kwargs):
                calls.append(command)
                self.assertNotIn('installer', command)
                if command[0] == 'pkgbuild':
                    staged = Path(command[command.index('--root') + 1])
                    self.assertTrue((staged / 'Applications/Seiya Desktop.app/Contents/MacOS/seiya-desktop').is_file())
                    self.assertEqual(command[command.index('--identifier') + 1], 'local.seiya.rust.experimental')
                    self.assertNotIn('--scripts', command)
            with mock.patch.object(build.shutil, 'which', return_value='/usr/bin/pkgbuild'), mock.patch.object(build.subprocess, 'run', side_effect=run):
                build.rust_pkg(root / 'test.pkg', source, 'amd64')
            self.assertEqual([c[0] for c in calls], ['/usr/bin/xattr', 'pkgbuild'])

    def test_cli_requires_explicit_inputs_and_only_hashes_new_outputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin')
            out = root / 'out'; out.mkdir()
            (out / 'old.pkg').write_bytes(b'untouched')
            command = [sys.executable, str(SCRIPT), 'deb', '--output', str(out)]
            result = subprocess.run(command, capture_output=True)
            self.assertEqual(result.returncode, 2)
            result = subprocess.run(command + ['--bin-dir', str(source), '--arch', 'amd64', '--libc-min', '2.39'], capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            sums = (out / 'SHA256SUMS').read_text()
            self.assertIn('seiya-rust-experimental_0.1.2_amd64.deb', sums)
            self.assertNotIn('old.pkg', sums)
            self.assertEqual((out / 'old.pkg').read_bytes(), b'untouched')

    def test_abi_and_revision_are_explicit_not_guessed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin')
            for minimum in (None, '0', '2.39\nDepends: injected'):
                with self.assertRaises(SystemExit): build.rust_deb(root / 'test.deb', source, 'amd64', minimum)
            with self.assertRaises(SystemExit): build.rust_stage(root / 'stage', source, False, 'amd64', revision='HEAD')

    def test_inspector_detects_unexpected_files_and_binary_tampering(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = binaries(root / 'bin')
            stage = root / 'stage'
            build.rust_stage(stage, source, False, 'amd64', '2.39')
            build.verify_rust_stage(stage, False, 'amd64')
            unexpected = stage / 'extra.py'; unexpected.write_text('not executed')
            with self.assertRaises(SystemExit): build.verify_rust_stage(stage, False, 'amd64')
            unexpected.unlink()
            with (stage / 'usr/lib/seiya-rust/bin/seiya-desktop').open('ab') as file:
                file.write(b'tampered')
            with self.assertRaises(SystemExit): build.verify_rust_stage(stage, False, 'amd64')
