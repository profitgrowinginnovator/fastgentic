import React from "react";
import {FastgenticProvider, FastgenticAssistant} from "@fastgentic/react-native";

export default function NetworkScreen({endpoint,getAccessToken,newRunId}) {
  return <FastgenticProvider endpoint={endpoint} getAccessToken={getAccessToken}>
    <FastgenticAssistant label="Look up edge-a" request={()=>({threadId:"network",runId:newRunId(),text:"edge-a"})}/>
  </FastgenticProvider>;
}
