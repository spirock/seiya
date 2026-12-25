"""C4 synthetic decision probe. No Seiya profile, browser files or production DB."""

import json
import sqlite3
import tempfile
import unittest
from pathlib import Path


def import_copy(db, namespace, rows):
    with db:
        db.executemany(
            """INSERT INTO draft(namespace, id, text) VALUES (?, ?, ?)
               ON CONFLICT(namespace, id) DO NOTHING""",
            ((namespace, row["id"], row["text"]) for row in rows),
        )


class Prototype(unittest.TestCase):
    def test_scoped_repeated_import_and_rollback_preserve_source(self):
        with tempfile.TemporaryDirectory(prefix="seiya-synthetic-sqlite-") as directory:
            path = Path(directory)
            source = path / "synthetic-browser.json"
            source_bytes = b'[{"id":"one","text":"fixture only"}]'
            source.write_bytes(source_bytes)
            database = path / "prototype.sqlite"
            with sqlite3.connect(database) as db:
                db.execute(
                    """CREATE TABLE draft(
                       namespace TEXT NOT NULL, id TEXT NOT NULL, text TEXT NOT NULL,
                       PRIMARY KEY(namespace, id))"""
                )
                db.execute("PRAGMA user_version=1")
                rows = json.loads(source.read_bytes())
                import_copy(db, "profile-a:desktop", rows)
                import_copy(db, "profile-a:desktop", rows)
                import_copy(db, "profile-b:desktop", rows)
                self.assertEqual(db.execute("SELECT COUNT(*) FROM draft").fetchone()[0], 2)
                # Inject an invalid write midway: the earlier row must roll back.
                with self.assertRaises(sqlite3.IntegrityError):
                    import_copy(db, "profile-a:desktop", [
                        {"id": "second", "text": "never committed"},
                        {"id": "third", "text": None},
                    ])
                self.assertEqual(db.execute("SELECT COUNT(*) FROM draft").fetchone()[0], 2)
                with sqlite3.connect(path / "backup.sqlite") as backup:
                    db.backup(backup)
                    self.assertEqual(backup.execute("SELECT COUNT(*) FROM draft").fetchone()[0], 2)
            with sqlite3.connect(database) as reopened:
                self.assertEqual(reopened.execute("PRAGMA user_version").fetchone()[0], 1)
                self.assertEqual(reopened.execute("SELECT COUNT(*) FROM draft").fetchone()[0], 2)
            # An earlier version would still see exactly its original source.
            self.assertEqual(source.read_bytes(), source_bytes)


if __name__ == "__main__":
    unittest.main()
