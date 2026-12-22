"""Tests for debug-only Android launch, stale builds and reverse cleanup."""
import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import android_reload as launch
from android_capabilities import AndroidError


class ReloadTests(unittest.TestCase):
    adb = ["adb", "-s", "selected"]

    def test_reverse_lifetime(self):
        for failure in (None, KeyboardInterrupt, RuntimeError):
            with patch.object(launch, "query", return_value="37001") as query, patch.object(
                launch.subprocess, "call", return_value=0
            ) as call:
                try:
                    with launch.reverse(self.adb, 31234) as port:
                        self.assertEqual(port, "37001")
                        if failure:
                            raise failure()
                except (KeyboardInterrupt, RuntimeError):
                    self.assertIsNotNone(failure)
                query.assert_called_once_with(self.adb, "reverse", "tcp:0", "tcp:31234")
                call.assert_called_once_with([*self.adb, "reverse", "--remove", "tcp:37001"])

    def test_unallocated_reverse_never_removed(self):
        with patch.object(launch, "query", return_value=""), patch.object(
            launch.subprocess, "call"
        ) as call, self.assertRaises(AndroidError):
            with launch.reverse(self.adb, 31234):
                self.fail()
        call.assert_not_called()

    def test_matching_apk_skips_install_and_mismatch_rechecks(self):
        with TemporaryDirectory() as directory:
            apk = Path(directory) / "app.apk"
            apk.write_bytes(b"demo")
            expected = hashlib.sha256(b"demo").hexdigest()
            with patch.object(launch, "installed_build", side_effect=[
                expected, "old", expected, "old", "still old", None, None
            ]), patch.object(launch.subprocess, "call", return_value=0) as call:
                self.assertEqual(launch.ensure_build(self.adb, "app", apk), expected)
                call.assert_not_called()
                self.assertEqual(launch.ensure_build(self.adb, "app", apk), expected)
                call.assert_called_once_with([*self.adb, "install", "-r", apk])
                with self.assertRaisesRegex(AndroidError, "out of date"):
                    launch.ensure_build(self.adb, "app", apk)
                with self.assertRaisesRegex(AndroidError, "cannot verify"):
                    launch.ensure_build(self.adb, "app", apk)


if __name__ == "__main__":
    unittest.main()
