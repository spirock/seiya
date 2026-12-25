"""Build the pinned macOS arm64 tools worker and its bundled search executable."""
import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

SOURCE = Path(__file__).resolve().parent


def build(output):
    output = output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='seiya-tools-build-') as tmp:
        stage = Path(tmp)
        for name in ('package.json', 'package-lock.json', 'main.ts', 'compile.ts'):
            shutil.copyfile(SOURCE / name, stage / name)
        subprocess.run(['npm', 'ci', '--no-audit', '--no-fund'], cwd=stage, check=True)
        subprocess.run([stage / 'node_modules/.bin/bun', 'compile.ts', output / 'seiya-tools'],
                       cwd=stage, check=True)
        rg = stage / 'node_modules/@vscode/ripgrep-darwin-arm64'
        shutil.copyfile(rg / 'bin/rg', output / 'rg')
        (output / 'rg').chmod(0o755)
        licenses = ['Seiya Tools: OpenCode SDK 2.4.5, Bun 1.4.5, and ripgrep.']
        licenses.append((SOURCE / 'UPSTREAM-LICENSES.txt').read_text())
        packages = json.loads((stage / 'package-lock.json').read_text())['packages']
        for path, metadata in sorted(packages.items()):
            if not path or not (stage / path).is_dir():
                continue
            package = stage / path
            for file in sorted(package.iterdir()):
                if file.is_file() and file.name.lower().startswith(('license', 'licence', 'copying', 'notice')):
                    licenses.append(f'\n--- {path} {metadata["version"]} / {file.name} ---\n'
                                    + file.read_text(errors='replace'))
        (output / 'LICENSES.txt').write_text('\n'.join(licenses))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path, required=True)
    build(parser.parse_args().output)
