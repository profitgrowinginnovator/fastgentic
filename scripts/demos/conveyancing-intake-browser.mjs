// Real synthetic participants in independent browser contexts; no mocked gateway/WASM.
import {readFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {createRequire} from "node:module";
import {workspaces} from "../../examples/house-buying/portal/visitor.mjs";
import {checkVisitorIntake} from "../../examples/house-buying/portal/visitor-intake-check.mjs";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const session=resolve(process.argv[2]),launch=JSON.parse(readFileSync(join(session,"website-launch.json")));
const urls=workspaces.map(({folder,label})=>[label,`http://127.0.0.1:${launch.ports[folder==="sale"?launch.service:folder]}`]);
const browser=await sdk("playwright").chromium.launch({headless:true});
try{
 await checkVisitorIntake(browser,urls,join(session,"workspace"),"--intake");
 console.log(JSON.stringify({passed:true,participants:5,client_signatures:"two independent browser-signed instructions delivered by the real bounded handoff carrier",gift:"real upload and qualified firm claim; cross-firm seller denied"}));
}finally{await browser.close();}
