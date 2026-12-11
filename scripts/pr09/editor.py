"""Writer UNO integration. Run with the Python interpreter shipped with LibreOffice."""
import hashlib
import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
import zipfile

import uno
from com.sun.star.beans import PropertyValue
from com.sun.star.connection import NoConnectException


def prop(name, value):
    p = PropertyValue()
    p.Name = name
    p.Value = value
    return p


def fixture(office, out, document_text=None):
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as temporary:
        work = Path(temporary)
        pipe = "fastgentic" + secrets.token_hex(12)
        endpoint = "pipe,name=" + pipe + ";urp;"
        process = subprocess.Popen(
            [
                office,
                "--headless",
                "--nologo",
                "--nodefault",
                "--norestore",
                "-env:UserInstallation=" + (work / "profile").as_uri(),
                "--accept=" + endpoint + "StarOffice.ComponentContext",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            context = uno.getComponentContext()
            resolver = context.ServiceManager.createInstanceWithContext(
                "com.sun.star.bridge.UnoUrlResolver", context
            )
            for _ in range(150):
                if process.poll() is not None:
                    raise RuntimeError("Writer exited")
                try:
                    remote = resolver.resolve(
                        "uno:" + endpoint + "StarOffice.ComponentContext"
                    )
                    break
                except NoConnectException:
                    time.sleep(0.2)
            else:
                raise TimeoutError("Writer UNO bridge")
            configuration = remote.ServiceManager.createInstanceWithContext(
                "com.sun.star.configuration.ConfigurationProvider", remote
            )
            profile = configuration.createInstanceWithArguments(
                "com.sun.star.configuration.ConfigurationUpdateAccess",
                (prop("nodepath", "/org.openoffice.UserProfile/Data"),),
            )
            profile.setPropertyValue("givenname", "Synthetic")
            profile.setPropertyValue("sn", "Reviewer")
            profile.commitChanges()
            desktop = remote.ServiceManager.createInstanceWithContext(
                "com.sun.star.frame.Desktop", remote
            )
            load = (
                prop("Hidden", True),
                prop("MacroExecutionMode", 0),
                prop("UpdateDocMode", 0),
            )
            save = (prop("FilterName", "Office Open XML Text"), prop("Overwrite", True))
            first = work / "original.docx"
            second = work / "reviewed.docx"
            doc = desktop.loadComponentFromURL(
                "private:factory/swriter", "_blank", 0, load
            )
            doc.Text.String = (
                document_text or "Synthetic conveyancing exercise. Inspection period: ten working days."
            )
            doc.storeAsURL(first.as_uri(), save)
            doc.close(True)
            doc = desktop.loadComponentFromURL(first.as_uri(), "_blank", 0, load)
            doc.RecordChanges = True
            search = doc.createSearchDescriptor()
            search.SearchString = "ten working days"
            found = doc.findFirst(search)
            assert found is not None
            found.String = "fifteen working days"
            doc.storeAsURL(second.as_uri(), save)
            doc.close(True)
            doc = desktop.loadComponentFromURL(second.as_uri(), "_blank", 0, load)
            edits = doc.getRedlines()
            count = edits.Count
            assert count >= 2, count
            doc.close(True)
            ns = {"w": "http://schemas.openxmlformats.org/wordprocessingml/2006/main"}
            with zipfile.ZipFile(second) as z:
                xml = ET.fromstring(z.read("word/document.xml"))
            ins = "".join(n.text or "" for n in xml.findall(".//w:ins//w:t", ns))
            deleted = "".join(
                n.text or "" for n in xml.findall(".//w:del//w:delText", ns)
            )
            assert "fifteen working days" in ins and "ten working days" in deleted, (
                ins,
                deleted,
            )
            for f in (first, second):
                (out / f.name).write_bytes(f.read_bytes())
            report = {
                "editor": subprocess.check_output(
                    [office, "--version"], text=True, timeout=10
                ).strip(),
                "original": hashlib.sha256(first.read_bytes()).hexdigest(),
                "reviewed": hashlib.sha256(second.read_bytes()).hexdigest(),
                "reopened_changes": count,
                "inserted": ins,
                "deleted": deleted,
            }
            (out / "editor.json").write_text(json.dumps(report, indent=2) + "\n")
            print(json.dumps(report))
        finally:
            process.terminate()
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)


if __name__ == "__main__":
    fixture(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3] if len(sys.argv) > 3 else None)
