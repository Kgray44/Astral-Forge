"""Source inventory consistency, independent of binary distribution review."""
import json
import unittest

from audit import HERE, ROOT, npm_inputs


class Inventory(unittest.TestCase):
    def test_checked_in_declarations(self):
        packages = json.loads((ROOT / "package-lock.json").read_text(encoding="utf8"))
        inventory = json.loads((HERE / "licenses.json").read_text(encoding="utf8"))
        covered = {tuple(row[:4]): row[4] for row in inventory["packages"]}
        keys = list(npm_inputs(packages["packages"], covered))
        self.assertTrue(keys)
        self.assertEqual(len(keys), len(packages["packages"]) - 1)

    def test_nested_packages_and_license_only_change(self):
        path = "node_modules/a/node_modules/@b/c"
        package = dict(version="1", integrity="test", license="MIT")
        key = ("npm", "@b/c", "1", "test")
        covered = {key: "MIT"}
        self.assertEqual(list(npm_inputs({"": {}, path: package}, covered)), [key])
        for row in (dict(package, license="ISC"), dict(package, integrity="other"),
                    dict(package, version="2"), dict(version="1", integrity="test")):
            with self.assertRaises(ValueError):
                list(npm_inputs({path: row}, covered))
