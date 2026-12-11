import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { execFileSync } from "node:child_process";
const [manifestPath, checkout, outPath, ...options] = process.argv.slice(2);
if (!manifestPath || !checkout || !outPath || (options.length && (options.length !== 2 || options[0] !== "--texts"))) {
  throw new Error("usage: node measure.mjs manifest.json CHECKOUT output.json [--texts DIRECTORY]");
}
const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
const patterns = [
  /\b(?:assum(?:e|es|ed|ing|ption|ptions)|invariant|define[sd]?|let\s+[a-z]\s+(?:be|denote)|under (?:this|the|our) (?:model|contract|rule)|sufficient condition|necessary condition|for every|if and only if)\b/gi,
  /\b(?:worked example|concrete example|for example|counterexample(?:s)?|witness(?:es)?|adversary|smallest (?:pair|case|input|example)|toy (?:case|example)|take the (?:cycle|word|string|column))\b/gi,
  /\b(?:baseline|control(?:s)?|matched (?:control|scope|comparison|inputs?|pairs?|timing|driver|run|kernel)|like-for-like|same (?:scope|inputs?|blocks|tables|simulator|geometry)|independent(?:ly)? (?:check|recheck|reproduc)[a-z]*|against (?:stock|shipped))\b/gi,
  /\b\d[\d,.]*(?:\s?[kKmMgG])?\s*(?:%|(?:milliseconds?|ms|cycles?|instructions?|blocks?|bytes?|probes?|misses?|loads?|rows?|visits?|operations?|GiB|MiB|MB|KiB|KB|Ir)\b)/g,
];
function measure(body) {
  const text = body
    .replace(/^\s*\*?(?:Autonomous continuation\.|Verbatim as received|Recorded as received).*$/gmi,"")
    .replace(/^\s*Addressed to Seat [AB]\.\s*$/gmi,"")
    .replace(/^\x60\x60\x60[^\n]*\n[\s\S]*?^\x60\x60\x60[ \t]*$/gm,"")
    .replace(/\[([^\]]+)\]\([^)]+\)/g,"$1")
    .replace(/https?:\/\/\S+/g,"");
  const n = text.match(/[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu)?.length ?? 0;
  if (!n) throw new Error("No words left after normalization");
  const raw = patterns.map(regex => text.match(regex)?.length ?? 0);
  return [n, raw[0], raw[1], raw[2], raw[3]*1000/n];
}
const data={times:[],P:[],K:[],phases:[],groups:[],markers:manifest.markers??[],date_label:manifest.date_label??""};
const categories=["checked","extended","changed_verdict"];
if(manifest.groups.length!==2)throw new Error("This renderer uses two comparison groups.");
const seenIds=new Set();
manifest.groups.forEach(({label,start_utc,end_utc,turns,continuations=[],phases=[]},g)=>{
  const start=Date.parse(start_utc), end=Date.parse(end_utc);
  if(!Number.isFinite(start)||!Number.isFinite(end)||end<=start)throw new Error("Invalid comparison window");
  const xs=new Map();
  for(const t of turns) {
    if(!/^[A-Za-z0-9_.-]+$/.test(t.id)||seenIds.has(t.id))throw new Error("Invalid or duplicate turn ID: "+t.id);
    seenIds.add(t.id);
    const x=(Date.parse(t.published_at)-start)/60000;
    if(!Number.isFinite(x)||x<0||x>=(end-start)/60000)throw new Error("Turn outside window: "+t.id);
    xs.set(t.id,x);
    if(!t.text_path&&!t.text_file)continue;
    const author=["claude","chatgpt_codex"].indexOf(t.speaker);
    if(author<0)throw new Error("Identify speaker for "+t.id);
    let body;
    if(options.length) body=readFileSync(resolve(options[1],t.id+".md"),"utf8");
    else if(t.text_file) body=readFileSync(resolve(checkout,t.text_file),"utf8");
    else {
      if(!/^[0-9a-f]{7,40}$/i.test(t.text_ref))throw new Error("Expected a pinned Git SHA for "+t.id);
      body=execFileSync("git",["-C",checkout,"show",t.text_ref+":"+t.text_path],{encoding:"utf8",maxBuffer:8*1024*1024});
    }
    const [words,models,examples,controls,numberDensity]=measure(body);
    data.P.push([g,x,words,author,models,examples,controls,numberDensity]);
  }
  data.times.push([...xs.values()].sort((a,b)=>a-b));
  data.K.push(continuations.map(({from,to,kind})=>{
    const k=categories.indexOf(kind);
    if(!xs.has(from)||!xs.has(to)||xs.get(from)>=xs.get(to)||k<0)throw new Error("Invalid continuation: "+from+" → "+to);
    return [xs.get(from),xs.get(to),k];
  }));
  data.groups.push({label,start_utc,end_utc});
  data.phases.push(phases);
});
data.P.sort((a,b)=>a[0]-b[0]||a[1]-b[1]);
writeFileSync(outPath,JSON.stringify(data,null,2)+"\n");
