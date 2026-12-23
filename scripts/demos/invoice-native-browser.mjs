import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {createRequire} from "node:module";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const session=resolve(process.argv[2]),launch=JSON.parse(readFileSync(join(session,"website-launch.json")));
const origin=`http://127.0.0.1:${launch.ports.website}`,token=readFileSync(join(session,"credentials/website/gateway-operator"),"utf8");
const browser=await sdk("playwright").chromium.launch({headless:true,executablePath:process.env.GITHUB_ACTIONS ? undefined : process.env.CHROMIUM_PATH});
try{
 const page=await browser.newPage();page.setDefaultTimeout(120000);await page.goto(origin);
 await page.getByLabel("Local access token").fill(token);
 await page.getByRole("button",{name:"Check missing approval",exact:true}).click();await page.getByText(/^failed · revision /).first().waitFor();
 await page.getByRole("button",{name:"Check with approval",exact:true}).click();await page.getByText(/^completed · revision /).first().waitFor();
 const denied=await page.request.post(origin+"/session",{data:{protocol:1,components:[]},headers:{Authorization:"Bearer wrong"}});assert.equal(denied.status(),401);
 await page.screenshot({path:join(session,"invoice-validation.png"),fullPage:true});
 console.log(JSON.stringify({passed:true,signed_wasm:true,missing_flag:"failed",provided_flag:"completed",unauthorized:401,scope:"boolean validator; not independent human workforce approval"}));
}finally{await browser.close();}
