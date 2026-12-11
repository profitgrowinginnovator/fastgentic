import React, { useEffect, useRef, useState } from "react";
import { Button, Image, PermissionsAndroid, Platform, Text, useColorScheme, View } from "react-native";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import * as Keychain from "react-native-keychain";
import { fetch as nativeFetch } from "react-native-nitro-fetch";
import { useFastgentic } from "@fastgentic/react-native";
import { launchCamera, launchImageLibrary } from "react-native-image-picker";
import NativeApp from "./NativeApp";

const transport = (url, init) => nativeFetch(String(url), { ...init, stream: true });
// Customer shells supply their own OAuth token callback. This starter exchanges
// the local operator credential only with the loopback qualification backend.
function accessTokenProvider(credential) {
  let token;
  let renewAt = 0;
  return async () => {
    if (!credential) return "";
    if (Date.now() < renewAt) return token;
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 10000);
    try {
      const started = Date.now();
      const response = await nativeFetch("http://127.0.0.1:49414/local-access-token", {
        method: "POST", headers: { Authorization: "Bearer " + credential, "Content-Type": "application/json" },
        body: "{}", signal: controller.signal, redirect: "error",
      });
      if (!response.ok) throw new Error("Local sign-in failed");
      const result = await response.json();
      if (typeof result.access_token !== "string" || !Number.isSafeInteger(result.expires_in) ||
          result.expires_in < 2 || result.expires_in > 300) throw new Error("Invalid session");
      token = result.access_token;
      renewAt = started + (result.expires_in - 1) * 1000;
      return token;
    } finally {
      clearTimeout(timer);
    }
  };
}

// The local demo authenticates a single network desk operator.
const service = "org.fastgentic.demo.loopback.network.noc.execution";

function DocumentCapture({ execution }) {
  const client = useFastgentic();
  const active = useRef(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [photo, setPhoto] = useState();
  useEffect(() => () => active.current?.abort(), [client, execution]);

  async function select(camera) {
    if (active.current) return;
    const request = new AbortController();
    active.current = request;
    setBusy(true);
    setPhoto(undefined);
    setMessage("");
    try {
      // Check the current actor's access to this execution before opening a device UI.
      await client.snapshot(execution, request.signal);
      if (request.signal.aborted) return;
      if (camera && Platform.OS === "android") {
        const granted = await PermissionsAndroid.request(PermissionsAndroid.PERMISSIONS.CAMERA);
        if (request.signal.aborted) return;
        if (granted !== PermissionsAndroid.RESULTS.GRANTED) {
          setMessage("Camera permission denied");
          return;
        }
      }
      const options = { mediaType: "photo", maxWidth: 1200, maxHeight: 1200, saveToPhotos: false };
      const result = await (camera ? launchCamera(options) : launchImageLibrary(options));
      if (request.signal.aborted) return;
      if (result.didCancel) setMessage("Selection cancelled");
      else if (result.errorCode === "camera_unavailable") setMessage("Camera unavailable on this device");
      else if (result.errorCode === "permission") setMessage("Camera permission denied");
      else if (result.errorCode || !/^(file|content):\/\//.test(result.assets?.[0]?.uri ?? "")) {
        setMessage("Could not open photo");
      } else {
        setPhoto(result.assets[0]);
      }
    } catch {
      if (!request.signal.aborted) setMessage("Document preview unavailable");
    } finally {
      if (!request.signal.aborted) setBusy(false);
      active.current = null;
    }
  }
  return <View>
    <Button title="Photograph a document" disabled={busy} onPress={() => void select(true)} />
    <Button title="Choose document photo" disabled={busy} onPress={() => void select(false)} />
    <Text accessibilityLiveRegion="polite">{message}</Text>
    {photo && <View accessible accessibilityRole="image" testID="selected-document-preview"
      accessibilityLabel={photo.width && photo.height
        ? `Selected document preview, ${photo.width} by ${photo.height} pixels`
        : "Selected document preview"}>
      <Image accessible={false} source={{ uri: photo.uri }} style={{ width: 160, height: 160 }}
        onLoad={() => setMessage("Document preview ready")}
        onError={() => setMessage("Could not open photo")} />
    </View>}
  </View>;
}

export default function App() {
  const navigationColor = useColorScheme() === "dark" ? "#77baff" : "#215a91";
  const [ready, setReady] = useState(false);
  const [bookmark, setBookmark] = useState();
  const [storageError, setStorageError] = useState(false);

  useEffect(() => {
    let mounted = true;
    Keychain.getGenericPassword({ service })
      .then(record => { if (mounted && record) setBookmark(record.password); })
      .catch(() => { if (mounted) setStorageError(true); })
      .finally(() => { if (mounted) setReady(true); });
    return () => { mounted = false; };
  }, []);

  async function remember({ execution }) {
    try {
      const saved = await Keychain.setGenericPassword("execution", execution, {
        service, accessible: Keychain.ACCESSIBLE.WHEN_UNLOCKED_THIS_DEVICE_ONLY,
      });
      if (!saved) {
        setStorageError(true);
        return;
      }
      setBookmark(execution);
      setStorageError(false);
    } catch {
      setStorageError(true);
    }
  }

  if (!ready) return <Text>Loading workspace</Text>;
  return <SafeAreaProvider>
    <SafeAreaView style={{ flex: 1 }}>
      {storageError && <Text accessibilityRole="alert">Execution bookmark unavailable</Text>}
      <NativeApp navigationColor={navigationColor} DocumentCapture={DocumentCapture} accessTokenProvider={accessTokenProvider} fetch={transport} previousExecution={bookmark} rememberExecution={remember} />
    </SafeAreaView>
  </SafeAreaProvider>;
}
