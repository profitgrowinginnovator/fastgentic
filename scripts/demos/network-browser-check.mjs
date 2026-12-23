// Qualification tooling only: the website itself uses the native SDK service.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { createRequire } from "node:module";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const {chromium}=sdk("playwright");
const session=resolve(process.argv[2]);
const launch=JSON.parse(readFileSync(join(session,"launch.json")));
const token=readFileSync(join(session,"credentials/website/operator"),"utf8");
const browser=await chromium.launch({headless:true,executablePath:process.env.GITHUB_ACTIONS ? undefined : process.env.CHROMIUM_PATH});
try{
 const page=await browser.newPage();
 await page.goto(`http://127.0.0.1:${launch.ports.website}`);
 await page.getByLabel("Local access token").fill(token);
 await page.getByRole("button",{name:"Read topology record",exact:true}).click();
 await page.getByText("field-tech",{exact:true}).first().waitFor();
 assert.equal(await page.getByText("edge-a",{exact:true}).count()>0,true);
 const denied=await page.request.post(`http://127.0.0.1:${launch.ports.website}/session`,{data:{protocol:1,components:[]},headers:{Authorization:"Bearer wrong"}});
 assert.equal(denied.status(),401);
 const screenshot=join(session,"network-desk.png");await page.screenshot({path:screenshot,fullPage:true});
 console.log(JSON.stringify({passed:true,backend:"real signed WASM/native host",topology:"edge-a / field-tech",unauthorized:401,screenshot}));
}finally{await browser.close();}
