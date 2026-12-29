"""Offline checks for the bootstrap's revision and workspace safeguards."""
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import setup


class BootstrapTests(unittest.TestCase):
    def test_missing_local_source(self):
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(SystemExit):
            setup.checkout("gazm", Path(tmp)/"missing", setup.TAG, True)

    def test_lockfile_generated_only_on_first_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            gazm = folder/"gazm-next"
            gazm.mkdir()
            (folder/"crates").mkdir()
            def fake_run(*args, **kw):
                if args[:2] == ("cargo", "generate-lockfile"):
                    (gazm/"Cargo.lock").touch()
                return "gazm 0.13.0"
            with patch.object(setup, "ROOT", folder/"gazm-reverse"), patch.object(
                    setup.sys, "argv", ["setup.py", "--local"]), patch.object(
                    setup, "run", side_effect=fake_run) as runner:
                setup.main()
                setup.main()
                self.assertEqual(sum(c.args[:2] == ("cargo", "generate-lockfile")
                                     for c in runner.call_args_list), 1)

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
