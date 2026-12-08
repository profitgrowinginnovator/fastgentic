"""Exercise an installed React Native starter against its loopback signed backend."""
import argparse
import os
import re
import subprocess
import time
from pathlib import Path
from xml.etree import ElementTree

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--adb", default="adb")
parser.add_argument("--token-file", type=Path, required=True)
parser.add_argument("--evidence", type=Path, required=True)
args = parser.parse_args()
args.evidence.mkdir(parents=True, exist_ok=True)
token = args.token_file.read_text().strip()
if not re.fullmatch("[a-f0-9]{48}", token):
    raise ValueError("expected the local demo's ephemeral token")


def adb(*cmd, stdin=None):
    return subprocess.run([args.adb, *cmd], input=stdin, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, timeout=30, check=True).stdout


def tree():
    adb("shell", "uiautomator", "dump", "/sdcard/fastgentic-session.xml")
    try:
        return ElementTree.fromstring(adb("shell", "cat", "/sdcard/fastgentic-session.xml")).findall(".//node")
    finally:
        adb("shell", "rm", "-f", "/sdcard/fastgentic-session.xml")


def wait(label, predicate):
    end = time.monotonic() + 150
    while time.monotonic() < end:
        nodes = tree()
        result = predicate(nodes)
        if result:
            return result
        time.sleep(1)
    raise TimeoutError(label)


def tap(label):
    def match(nodes):
        return [n for n in nodes if label.casefold() in
                (n.get("content-desc", "").casefold(), n.get("text", "").casefold())]
    node = wait(label, match)[0]
    x, y, xx, yy = map(int, re.findall(r"\d+", node.attrib["bounds"]))
    adb("shell", "input", "tap", str((x + xx) // 2), str((y + yy) // 2))


def answers(nodes):
    return [n for n in nodes if n.get("class") == "android.widget.TextView"
            and "field-tech" in n.get("text", "")]


def capture(name):
    (args.evidence / (name + ".png")).write_bytes(adb("exec-out", "screencap", "-p"))


adb("reverse", "tcp:49414", "tcp:49414")
adb("shell", "am", "force-stop", "com.helloworld")
adb("shell", "am", "start", "-W", "-n", "com.helloworld/.MainActivity")
tap("Read topology record")
wait("credential required", lambda nodes: any(n.get("text") == "Request failed" for n in nodes))
print("Workspace rejected an invocation without a credential", flush=True)
tap("Local access token")
# Supply the ephemeral value via stdin so it does not appear in the process list.
adb("shell", stdin=("input text " + token + "\ninput keyevent 4\n").encode())
tap("Read topology record")
wait("signed topology result", answers)
tap("Ask about this node")
wait("assistant and workspace results", lambda nodes: len(answers(nodes)) == 2)
capture("authenticated")
print("Workspace and assistant rendered the signed topology result", flush=True)
adb("shell", "input", "keyevent", "KEYCODE_HOME")
adb("shell", "am", "start", "-W", "-n", "com.helloworld/.MainActivity")
wait("foreground", lambda nodes: len(answers(nodes)) == 2)
print("Both results remained visible after background and foreground", flush=True)
tap("Share execution reference")
wait("native share sheet", lambda nodes: any(n.get("package") in
     ("com.android.intentresolver", "android") and ("chooser" in n.get("resource-id", "")
     or "share" in n.get("resource-id", "")) for n in nodes))
capture("share-sheet")
adb("shell", "input", "keyevent", "KEYCODE_BACK")
wait("return from share sheet", lambda nodes: len(answers(nodes)) == 2)
print("Android displayed its share sheet and returned to the authenticated workspace", flush=True)
# Interrupt only the starter's loopback tunnel. Metro remains available in debug builds.
adb("reverse", "--remove", "tcp:49414")
try:
    tap("Read topology record")
    wait("backend unreachable", lambda nodes: any(n.get("text") == "Request failed" for n in nodes))
finally:
    adb("reverse", "tcp:49414", "tcp:49414")
tap("Read topology record")
wait("workspace recovered", lambda nodes: len(answers(nodes)) == 2 and
     all(n.get("text") != "Request failed" for n in nodes))
print("The workspace reported the interrupted connection and recovered after reconnect", flush=True)

adb("shell", "am", "force-stop", "com.helloworld")
adb("shell", "am", "start", "-W", "-n", "com.helloworld/.MainActivity")
tap("Restore previous execution")
wait("restore requires authentication", lambda nodes: any(n.get("text") == "Request failed" for n in nodes))
tap("Local access token")
adb("shell", stdin=("input text " + token + "\ninput keyevent 4\n").encode())
tap("Restore previous execution")
wait("signed execution snapshot", answers)
capture("restored-snapshot")
print("After process death, a protected execution bookmark restored the server snapshot after reauthentication", flush=True)

# Exercise the actual system permission controller and the photo picker.
def system_button(resource):
    nodes = wait(resource, lambda nodes: [n for n in nodes if n.get("resource-id", "").endswith("/" + resource)])
    bounds = list(map(int, re.findall(r"\d+", nodes[0].get("bounds", ""))))
    x, y, xx, yy = bounds
    adb("shell", "input", "tap", str((x + xx) // 2), str((y + yy) // 2))


tap("Photograph a document")
wait("system camera permission", lambda nodes: any(n.get("package", "").endswith("permissioncontroller") for n in nodes))
capture("android-camera-permission")
system_button("permission_deny_button")
wait("camera denied", lambda nodes: any(n.get("text") == "Camera permission denied" for n in nodes))
tap("Choose document photo")
wait("system photo picker", lambda nodes: any("photopicker" in n.get("resource-id", "").lower()
     or "providers.media" in n.get("package", "") for n in nodes))
adb("shell", "input", "keyevent", "KEYCODE_BACK")
wait("picker cancellation", lambda nodes: any(n.get("text") == "Selection cancelled" for n in nodes))
tap("Choose document photo")
system_button("icon_thumbnail")
wait("selected document preview", lambda nodes: any(n.get("text") == "Document preview ready" for n in nodes))
capture("android-document-preview")
print("System camera permission denied, picker cancelled, then synthetic photo selected for preview", flush=True)
