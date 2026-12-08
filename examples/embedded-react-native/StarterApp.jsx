import React, { useEffect, useState } from "react";
import { Text, View } from "react-native";
import * as Keychain from "react-native-keychain";
import { fetch as nativeFetch } from "react-native-nitro-fetch";
import NativeApp from "./NativeApp";

const transport = (url, init) => nativeFetch(String(url), { ...init, stream: true });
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
    <NativeApp fetch={transport} previousExecution={bookmark} rememberExecution={remember} />
  </View>;
}
