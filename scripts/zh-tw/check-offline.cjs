const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const source=path.resolve(__dirname,'../..'),output=process.argv[2],override=null,{JSDOM}=require(path.join(source,'node_modules/jsdom'));
const results=[];
const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
function visible(document){const out=[],w=document.createTreeWalker(document.body,4);for(let n=w.nextNode();n;n=w.nextNode())if(!n.parentElement?.closest('script,style'))out.push(n.textContent);return out.join('\n');}
async function run(name,language){
 const documentFile=path.join(source,'docs',name); let html=fs.readFileSync(documentFile,'utf8');
 const data={records:[{id:1,absolute_time:new Date().toISOString(),character_name:'后台任务',scene_name:'账号设置',tz:false,timer_seconds:12,drops:[]}],observations:[],strategies:[]};
 if(name==='stats.html')html=html.replaceAll('{{STATS_DATA}}',JSON.stringify(data)).replaceAll('{{STATS_PREFERENCES}}','null').replaceAll('{{STATS_API_PORT}}','43123').replaceAll('{{STATS_API_TOKEN}}','literal-token').replaceAll('{{STATS_THEME}}','light').replaceAll('{{UI_LANGUAGE}}',language);
 const dom=new JSDOM(html,{url:`https://offline-test.invalid/${name}?lang=${language}`,runScripts:'outside-only',pretendToBeVisual:true});const w=dom.window,errors=[];
 w.addEventListener('error',e=>errors.push(String(e.error||e.message)));w.HTMLElement.prototype.scrollIntoView=()=>{};
 w.fetch=async()=>({ok:true,status:200,json:async()=>structuredClone(data),text:async()=>'',headers:{get:()=>null}});
 w.HTMLCanvasElement.prototype.getContext=function(){const canvas=this;return new Proxy({canvas,measureText:s=>({width:String(s).length*8}),createLinearGradient:()=>({addColorStop(){}})},{get:(o,k)=>k in o?o[k]:()=>{}})};
 const result={document:name,language,checks:{},errors};
 try{
  for(const s of [...w.document.querySelectorAll('script')]){const src=s.getAttribute('src');w.eval(src?fs.readFileSync(override&&src==='zh-tw-offline.js'?override:path.resolve(path.dirname(documentFile),src),'utf8'):s.textContent);}
  await wait(60);result.checks.language=w.document.documentElement.lang===language;
  result.title=w.document.title;result.checks.title=language!=='zh-TW'||!/[与声纹数]/.test(w.document.title);
  const fixture=w.document.createElement('section');fixture.innerHTML='<strong data-i18n-skip>账号设置</strong><input value="D:\\用户设置\\简体文件.json"><button>账号设置</button>';w.document.body.append(fixture);await wait(40);
  result.checks.privateText=fixture.querySelector('strong').textContent==='账号设置';result.checks.privateInput=fixture.querySelector('input').value==='D:\\用户设置\\简体文件.json';result.checks.lateButton=fixture.querySelector('button').textContent===(language==='zh-TW'?'帳號設定':'账号设置');
  if(name==='user-guide.html'){let steps=0;for(const route of ['multi','audio','room','all']){w.location.hash=`guide-${route}`;w.dispatchEvent(new w.HashChangeEvent('hashchange'));const buttons=[...w.document.querySelectorAll('[data-step]')];assert(buttons.length);for(const b of buttons){b.click();assert(w.document.querySelector('#stepTitle'));for(const g of [...w.document.querySelectorAll('[data-gallery-key]')])g.click();steps++;}}await wait(40);result.routeCount=4;result.stepCount=steps;result.checks.routes=steps===27;}
  fixture.remove();
  if(name==='stats.html'){const text=visible(w.document);result.unsafeDataElements=[...w.document.querySelectorAll('body *')].filter(e=>e.children.length===0&&!e.closest('script,style')&&/背景工作|帳號設定/.test(e.textContent)).map(e=>e.outerHTML.slice(0,250));result.convertedDataTextNodes=[];{const walk=w.document.createTreeWalker(w.document.body,4);for(let n=walk.nextNode();n;n=walk.nextNode())if(!n.parentElement?.closest('script,style')&&/背景工作|帳號設定/.test(n.textContent))result.convertedDataTextNodes.push(n.parentElement.outerHTML.slice(0,600));}result.statsRawNamesVisible=text.includes('后台任务')||text.includes('账号设置');result.checks.statsPrivateNames=language!=='zh-TW'||(!text.includes('背景工作')&&!text.includes('帳號設定\n'));}
  result.checks.noRuntimeError=errors.length===0;result.passed=Object.values(result.checks).every(Boolean);
 }catch(error){result.passed=false;result.exception=String(error.stack||error);}finally{w.close();results.push(result);}
}
(async()=>{for(const language of ['zh-CN','zh-TW','en-US'])for(const name of ['user-guide.html','stats.html'])await run(name,language);if(output)fs.writeFileSync(output,JSON.stringify({engine:'jsdom; local files only; canvas drawing mocked',results},null,2));for(const r of results)console.log(JSON.stringify(r));process.exitCode=results.every(r=>r.passed)?0:1;})().catch(e=>{console.error(e);process.exitCode=1});
