import React, { useEffect, useState } from "react";
import { Text, View } from "react-native";
import * as Keychain from "react-native-keychain";
import { fetch as nativeFetch } from "react-native-nitro-fetch";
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

export default function App() {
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
  return <View style={{ flex: 1 }}>
    {storageError && <Text accessibilityRole="alert">Execution bookmark unavailable</Text>}
    <NativeApp accessTokenProvider={accessTokenProvider} fetch={transport} previousExecution={bookmark} rememberExecution={remember} />
  </View>;
}
