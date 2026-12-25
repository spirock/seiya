"""Frontend is retained verbatim; backend work must not replace or edit its assets."""
import hashlib
import json
import unittest
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class FrozenFrontendTests(unittest.TestCase):
    def test_frontend_assets_keep_their_approved_bytes(self):
        manifest = json.loads((ROOT / 'contracts/frontend/frozen/v1.json').read_text())
        self.assertEqual(manifest['version'], 1)
        for name, digest in manifest['assets'].items():
            with self.subTest(asset=name):
                self.assertEqual(hashlib.sha256((ROOT / name).read_bytes()).hexdigest(), digest)

    def test_image_download_id_identifies_only_the_button(self):
        class Ids(HTMLParser):
            def __init__(self):
                super().__init__()
                self.matches = []

            def handle_starttag(self, tag, attrs):
                if dict(attrs).get('id') == 'setupImageDownload':
                    self.matches.append(tag)

        parser = Ids()
        parser.feed((ROOT / 'crates/seiya-server/src/desktop_setup.html').read_text())
        self.assertEqual(parser.matches, ['button'])
