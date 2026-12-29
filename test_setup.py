"""Offline checks for the bootstrap's revision and workspace safeguards."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import setup


class BootstrapTests(unittest.TestCase):
    def test_release(self):
        for body, expected in [("crates@`" + "a"*40 + "`", "a"*40), ("", setup.TESTED_CRATES)]:
            with patch.object(setup, "run", return_value=json.dumps(
                    dict(tag_name=setup.TAG, body=body))):
                self.assertEqual(setup.release(), expected)

    def test_stop_before_download(self):
        for data in [dict(tag_name="v0.12.2"), dict(tag_name=setup.TAG, draft=True)]:
            with patch.object(setup, "run", return_value=json.dumps(data)), self.assertRaises(SystemExit):
                setup.release()
        with patch.object(setup, "run", side_effect=subprocess.CalledProcessError(1, "gh")), self.assertRaises(SystemExit):
            setup.release()

    def test_non_git_directory_is_preserved(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d/"mine").write_text("original")
            with self.assertRaises(SystemExit):
                setup.checkout("gazm", d, setup.TAG, False)
            self.assertEqual((d/"mine").read_text(), "original")

    def test_tag_checkout_and_local_edits(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp)/"origin"
            dest = Path(tmp)/"gazm-next"
            subprocess.run(["git","init","-q",source],check=True)
            (source/"file").write_text("original")
            setup.run("git","add","file",cwd=source)
            setup.run("git","-c","user.name=Test","-c","user.email=test@example.org",
                      "commit","-qm","fixture",cwd=source)
            setup.run("git","tag",setup.TAG,cwd=source)
            run = setup.run
            def clone(*args, **kw):
                if args[0]=="gh":
                    return run("git","clone","--quiet","--no-checkout",source,args[4])
                return run(*args, **kw)
            with patch.object(setup,"run",side_effect=clone):
                setup.checkout("gazm", dest, setup.TAG, False)
                setup.checkout("gazm", dest, setup.TAG, False)
                (dest/"file").write_text("mine")
                with self.assertRaises(SystemExit):
                    setup.checkout("gazm", dest, setup.TAG, False)
                self.assertEqual((dest/"file").read_text(),"mine")


if __name__ == "__main__":
    unittest.main()
