// Publisher-only notices. Never copy package configuration, credentials or caches.
import {readFileSync,readdirSync,existsSync,writeFileSync,mkdirSync} from "node:fs";
import {join} from "node:path";
import {fileURLToPath} from "node:url";
export function npmNotices(output){
 const root=fileURLToPath(new URL("../../",import.meta.url)),seen=new Set(),parts=[];
 function packages(directory){
  for(const entry of readdirSync(directory,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))){
   if(entry.isSymbolicLink() || !entry.isDirectory() || entry.name.startsWith("."))continue;
   const path=join(directory,entry.name);
   if(entry.name.startsWith("@")){packages(path);continue;}
   const manifest=join(path,"package.json");if(!existsSync(manifest))continue;
   const spec=JSON.parse(readFileSync(manifest)),id=`${spec.name}@${spec.version}`;
   if(!seen.has(id)){
    seen.add(id);if(seen.size>4096)throw Error("Notice dependency count exceeds budget");
    const texts=readdirSync(path,{withFileTypes:true}).filter(e=>e.isFile() && /^(?:licen[cs]e|copying|notice)(?:[.-].*)?$/i.test(e.name)).sort((a,b)=>a.name.localeCompare(b.name)).map(e=>e.name+"\n"+readFileSync(join(path,e.name),"utf8"));
    parts.push(`${id}\nDeclared licence: ${JSON.stringify(spec.license??"See upstream package")}\n${texts.join("\n\n")}\n`);
   }
   if(existsSync(join(path,"node_modules")))packages(join(path,"node_modules"));
  }
 }
 const selected = JSON.parse(readFileSync(join(root,"scripts/demos/catalog.json"))).demos.filter(entry => !process.env.FASTGENTIC_ONLY_DEMO || entry.id === process.env.FASTGENTIC_ONLY_DEMO);
 const webchatOnly = selected.length > 0 && selected.every(entry => entry.builder.script === "scripts/demos/webchat.mjs");
 for(const directory of webchatOnly ? ["sdk"] : ["sdk","examples/federation","examples/travel/mcp"])packages(join(root,directory,"node_modules"));
 const text="NPM workspace and build dependency notices (includes unused build tools).\n\n"+parts.join("\n---\n\n");
 if(Buffer.byteLength(text)>32*1024*1024)throw Error("Dependency notices exceed byte budget");
 mkdirSync(join(output,"notices"),{recursive:true});writeFileSync(join(output,"notices/npm-NOTICES.txt"),text);
}
