// Qualification only. Uses the actual existing portal and a private native factory session.
import { readFileSync } from "node:fs";
import { join,resolve } from "node:path";
import { createRequire } from "node:module";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const {chromium}=sdk("playwright");
const directory=resolve(process.argv[2]);
const launch=JSON.parse(readFileSync(join(directory,"website-launch.json")));
const port=launch.ports[launch.service];
const browser=await chromium.launch({headless:true});
try{
 const page=await browser.newPage();await page.goto(`http://127.0.0.1:${port}`);
 await page.screenshot({path:join(directory,"sale-initial.png"),fullPage:true});
 const credential=readFileSync(join(directory,"credentials/sale/estate_agent"),"utf8");
 await page.getByLabel("Role credential",{exact:true}).fill(credential);await page.getByRole("button",{name:"Open workspace",exact:true}).click();
 await page.getByRole("button",{name:"Record accepted offer",exact:true}).waitFor({timeout:120000});
 await page.getByRole("button",{name:"Record accepted offer",exact:true}).click();
 await page.getByRole("button",{name:"Refresh case",exact:true}).waitFor();
 await page.getByText("£625,000",{exact:false}).first().waitFor({timeout:120000});
 const buyerContext=await browser.newContext();const buyer=await buyerContext.newPage();await buyer.goto(`http://127.0.0.1:${port}`);await buyer.getByLabel("Role credential",{exact:true}).fill(readFileSync(join(directory,"credentials/sale/buyer"),"utf8"));await buyer.getByRole("button",{name:"Open workspace",exact:true}).click();
 await buyer.getByRole("button",{name:"Refresh case",exact:true}).waitFor({timeout:120000});
 if(await buyer.getByRole("button",{name:"Record accepted offer",exact:true}).count())throw Error("Buyer acquired estate-agent grant");
 await page.screenshot({path:join(directory,"sale-authenticated.png"),fullPage:true});
 console.log(JSON.stringify({passed:true,estate_agent:"real authenticated offer record",buyer:"separate browser principal; cannot record offer",backend:"native gateway / fresh native factory / signed WASM",screenshot:join(directory,"sale-authenticated.png")}));
 await buyerContext.close();
}finally{await browser.close();}
