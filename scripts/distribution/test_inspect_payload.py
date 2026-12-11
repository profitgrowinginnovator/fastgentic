"""Regression tests for the build-side artifact gate."""
import gzip
import io
import json
import tarfile
import unittest
from inspect_payload import image, member


def tar(files):
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w") as archive:
        for name, data in files.items():
            header = tarfile.TarInfo(name)
            header.size = len(data)
            archive.addfile(header, io.BytesIO(data))
    return output.getvalue()


class Gate(unittest.TestCase):
    def test_renamed_python(self):
        for data in [b"#!/usr/bin/env python3\n", b"import os\n", b"ELF\0Py_InitializeFromConfig\0"]:
            with self.subTest(data=data), self.assertRaises(ValueError):
                member("bin/tool", data)

    def test_nested_source(self):
        with self.assertRaises(ValueError):
            member("resources", gzip.compress(tar({"entry": b"def run():\n    return 1\n"})))

    def test_renamed_bytecode(self):
        with self.assertRaises(ValueError):
            member("cache-entry", (3495).to_bytes(2, "little") + b"\r\n" + b"\0" * 18)

    def test_regular_data(self):
        member("notices.txt.gz", gzip.compress(b"Python Software Foundation\n"))

    def test_hidden_lower_layer(self):
        manifest = [{"Config": "config", "Layers": ["lower", "upper"]}]
        fixture = tar({"manifest.json": json.dumps(manifest).encode(), "config": b'{"config":{}}',
                       "lower": tar({"usr/bin/tool": b"#!/usr/bin/python3\n"}),
                       "upper": tar({"usr/bin/.wh.tool": b""})})
        with tarfile.open(fileobj=io.BytesIO(fixture)) as archive, self.assertRaises(ValueError):
            image(archive)


if __name__ == "__main__":
    unittest.main()
