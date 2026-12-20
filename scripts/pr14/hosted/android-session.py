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
parser.add_argument("--catalogue-token-file", type=Path, required=True)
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
    raise TimeoutError(f"{label}; packages={sorted({n.get('package', '') for n in nodes})}; "
                       f"request_failed={any(n.get('text') == 'Request failed' for n in nodes)}; "
                       f"bookmark_error={any(n.get('text') == 'Execution bookmark unavailable' for n in nodes)}")


def controls(nodes, label):
    return [n for n in nodes if n.get("enabled") == "true" and n.get("clickable") == "true" and
            label.casefold() in (n.get("content-desc", "").casefold(), n.get("text", "").casefold())]


def tap(label):
    node = wait(label, lambda nodes: controls(nodes, label))[0]
    x, y, xx, yy = map(int, re.findall(r"-?\d+", node.attrib["bounds"]))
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
adb("shell", "am", "start", "-W", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.HOME")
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
     controls(nodes, "Read topology record") and all(n.get("text") != "Request failed" for n in nodes))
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
picker_packages = set()
for action in ("android.provider.action.PICK_IMAGES", "android.intent.action.OPEN_DOCUMENT", "android.intent.action.GET_CONTENT"):
    resolved = adb("shell", "cmd", "package", "resolve-activity", "--brief", "-a", action, "-t", "'image/*'").decode()
    for package in re.findall(r"^([a-zA-Z0-9_.]+)/", resolved, re.MULTILINE):
        if package not in ("android", "com.helloworld"):
            picker_packages.add(package)


def picker_nodes(nodes):
    return [n for n in nodes if n.get("package") in picker_packages or
            n.get("package", "").endswith((".photopicker", ".documentsui")) or
            "providers.media" in n.get("package", "")]


def pick_sample(nodes):
    for n in picker_nodes(nodes):
        label = " ".join([n.get("content-desc", ""), n.get("text", "")]).casefold()
        resource = n.get("resource-id", "").split("/")[-1]
        if ("fastgentic-document" in label or resource == "icon_thumbnail" or
                label.startswith(("photo taken ", "photo, "))):
            return n.get("bounds")
    return None


tap("Choose document photo")
try:
    wait("system photo picker", picker_nodes)
    capture("android-system-picker")
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("picker cancellation", lambda nodes: any(n.get("text") == "Selection cancelled" for n in nodes))
    tap("Choose document photo")
    bounds = wait("seeded synthetic document photo", pick_sample)
    x, y, xx, yy = map(int, re.findall(r"\d+", bounds))
    adb("shell", "input", "tap", str((x + xx) // 2), str((y + yy) // 2))
    wait("selected document preview", lambda nodes: any(n.get("text") == "Document preview ready" for n in nodes))
except TimeoutError:
    nodes = tree()
    print("System packages and view identifiers at timeout:",
          sorted({(n.get("package", ""), n.get("resource-id", "")) for n in nodes}), flush=True)
    capture("android-picker-timeout")
    raise
capture("android-document-preview")
print("System camera permission denied, picker cancelled, then synthetic photo selected for preview", flush=True)

# The host navigation stays visible while the workspace scrolls.
tap("Onboarding desk")
wait("onboarding screen", lambda nodes: any(n.get("text") == "Customer onboarding" for n in nodes))
tap("Record consent")
tap("Record onboarding")
wait("signed onboarding accepted consent", lambda nodes: any(
    "awaiting_identity_check" in n.get("text", "") for n in nodes))
capture("android-onboarding")
print("Native host navigation opened the shared signed onboarding flow and recorded consent", flush=True)

tap("Test catalogue")
wait("shared catalogue details", lambda nodes: any(n.get("text") == "Review details" for n in nodes))
assert not controls(tree(), "Sign fixture")
tap("Confirm fixture")
wait("scoped fixture action", lambda nodes: any(n.get("text") == "Fixture action received" for n in nodes))
tap("Open secure workspace")
wait("secure workspace fallback", lambda nodes: any(n.get("text") == "Workspace fallback requested" for n in nodes))
capture("android-catalogue")
print("Native catalogue rendered a nested fixture, exposed its direct action and sent signing to the workspace fallback", flush=True)

catalogue_token = args.catalogue_token_file.read_text().strip()
if not re.fullmatch("[a-f0-9]{64}", catalogue_token):
    raise ValueError("expected the signed catalogue's ephemeral token")
adb("reverse", "tcp:49415", "tcp:49415")
tap("Return to starter")
tap("Test signed handoff")
tap("Signed catalogue credential")
# Wait for native focus before injecting text. Keep the keyboard open until
# React Native has accepted the complete input and enabled the action.
wait("signed credential focus", lambda nodes: any(
    n.get("class") == "android.widget.EditText" and n.get("focused") == "true"
    and n.get("package") == "com.helloworld" for n in nodes))
adb("shell", stdin=("input text " + catalogue_token + "\n").encode())
wait("signed credential accepted", lambda nodes: controls(nodes, "Open signed handoff"))
# Back would leave the app on an emulator with a hardware keyboard.
if b"mInputShown=true" in adb("shell", "dumpsys", "input_method"):
    adb("shell", "input", "keyevent", "KEYCODE_BACK")


def signed_state(label, predicate):
    def check(nodes):
        messages = [n.get("text", "") for n in nodes]
        failure = next((m for m in messages if m.startswith("Could not open signed handoff") or
                        m in ("Could not resume signed handoff", "The workspace connection was interrupted.",
                              "Unsupported presentation.", "No presentation is available for this execution.") or
                        m.startswith("Action could not be confirmed.")), None)
        if failure:
            raise RuntimeError(failure)
        return predicate(nodes)
    return wait(label, check)


try:
    tap("Open signed handoff")
    signed_state("signed invocation receipt", lambda nodes: any(
        n.get("text") == "Signed handoff opened" for n in nodes))
    display = adb("shell", "wm", "size").decode()
    width, height = map(int, re.findall(r"(\d+)x(\d+)", display)[-1])
    for _ in range(5):
        if controls(tree(), "Acknowledge handoff"):
            break
        adb("shell", "input", "swipe", str(width // 2), str(height * 3 // 4),
            str(width // 2), str(height // 3), "300")
    tap("Acknowledge handoff")
    signed_state("offer redeemed", lambda nodes: all("acknowledge handoff" not in (
        n.get("text", "").casefold(), n.get("content-desc", "").casefold()) for n in nodes))
    tap("Resume signed handoff")
    signed_state("signed handoff completed", lambda nodes: any(
        n.get("text") == "Signed handoff completed" for n in nodes))
    signed_state("durable decision", lambda nodes: any(n.get("text") == "approve" for n in nodes))
except (TimeoutError, RuntimeError):
    capture("android-signed-catalogue-failure")
    raise
capture("android-signed-catalogue")
print("Native SDK redeemed the signed handoff and rendered the committed decision", flush=True)
