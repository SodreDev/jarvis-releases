import {lancar,CDP,sleep} from './cdp.mjs';
const B='http://127.0.0.1:18765';
const {proc,ws,ver}=await lancar(9397,process.cwd()+'/ext',process.cwd()+'/perfil1');
console.log('navegador:',ver);
const c=new CDP(ws); await c.open();
const out=(t,o)=>console.log('\n== '+t+'\n'+(typeof o==='string'?o:JSON.stringify(o,null,1)));
try{
await sleep(1500);
let {targetInfos}=await c.send('Target.getTargets');
const sw=targetInfos.find(t=>t.type==='service_worker'&&t.url.includes('bg.js'));
out('SW da extensão',{type:sw?.type,url:sw?.url});
const {sessionId:sws}=await c.send('Target.attachToTarget',{targetId:sw.targetId,flatten:true});
const ev=async(expr,s=sws)=>{const r=await c.send('Runtime.evaluate',{expression:expr,awaitPromise:true,returnByValue:true},s); return r.exceptionDetails?{EXC:r.exceptionDetails.exception?.description}:r.result.value};
// cria aba de página sem título
const {targetId:tid}=await c.send('Target.createTarget',{url:'about:blank'});
const {sessionId:ps}=await c.send('Target.attachToTarget',{targetId:tid,flatten:true});
await c.send('Page.enable',{},ps);
// 1) sem <title>
await c.send('Page.navigate',{url:B+'/semtitulo.html'},ps); await sleep(1200);
out('1) página SEM <title>: chrome.tabs.query vs Target.getTargets vs document.title', {
  tabs: await ev(`(async()=>{const t=await chrome.tabs.query({});return t.map(x=>({id:x.id,title:x.title,url:x.url,status:x.status}))})()`),
  targets: (await c.send('Target.getTargets')).targetInfos.filter(t=>t.type==='page').map(t=>({title:t.title,url:t.url})),
  documentTitle: (await c.send('Runtime.evaluate',{expression:'JSON.stringify([document.title,location.href])',returnByValue:true},ps)).result.value,
  navHistory: (await c.send('Page.getNavigationHistory',{},ps)).entries.map(e=>({title:e.title,url:e.url}))
});
// 2) pagina com title + SPA
await c.send('Page.navigate',{url:B+'/index.html'},ps); await sleep(1500);
await c.send('Runtime.evaluate',{expression:"document.getElementById('spa').click()"},ps); await sleep(400);
out('2) após history.pushState + document.title novo', {
 tabs: await ev(`(async()=>{const t=await chrome.tabs.query({});return t.map(x=>({title:x.title,url:x.url}))})()`),
 navHistory: (await c.send('Page.getNavigationHistory',{},ps)).entries.map(e=>({title:e.title,url:e.url})),
});
out('3) eventos webNavigation/tabs.onUpdated (resumo)', (await ev('self.eventos.map(e=>e.join(" | "))')).slice(-30));
// 4) pagina de erro
await c.send('Page.navigate',{url:'http://127.0.0.1:19999/'},ps); await sleep(1500);
out('4) página de erro: tabs vs targets', {
 tabs: await ev(`(async()=>{const t=await chrome.tabs.query({});return t.map(x=>({title:x.title,url:x.url,pendingUrl:x.pendingUrl}))})()`),
 targets: (await c.send('Target.getTargets')).targetInfos.filter(t=>t.type==='page').map(t=>({title:t.title,url:t.url}))
});
// 5) pagina lenta: titulo/URL durante loading
await c.send('Page.navigate',{url:B+'/index.html'},ps);
const amostras=[]; for(let i=0;i<6;i++){ amostras.push(await ev(`(async()=>{const t=await chrome.tabs.query({url:'*://127.0.0.1/*'}).catch(()=>[]);const a=await chrome.tabs.query({});return a.filter(x=>x.url.includes('18765')||x.pendingUrl||x.title.includes('127')).map(x=>[x.status,x.title,x.url,x.pendingUrl||''])})()`)); await sleep(30);}
out('5) amostras de chrome.tabs durante a navegação (status,title,url,pendingUrl)',amostras);
// 6) frames
out('6) webNavigation.getAllFrames', await ev(`chrome.tabs.query({}).then(async ts=>{const t=ts.find(x=>x.url.includes('index.html'));return t? await chrome.webNavigation.getAllFrames({tabId:t.id}):'sem aba'})`));
// 7) closed shadow root from content script API
out('7) chrome.scripting em allFrames: título e URL por frame + shadow fechado via chrome.dom', await ev(`chrome.tabs.query({}).then(async ts=>{const t=ts.find(x=>x.url.includes('index.html'));const r=await chrome.scripting.executeScript({target:{tabId:t.id,allFrames:true},func:()=>{const h=document.getElementById('host-fechado');let sr=null;try{sr=chrome.dom.openOrClosedShadowRoot(h)}catch(e){sr='ERR '+e.message}return {href:location.href,title:document.title,top:window===top,shadowHostFechado:h?{viaElementShadowRoot:!!h.shadowRoot,viaChromeDom:sr&&sr.innerHTML?sr.innerHTML:String(sr)}:null}}});return r.map(x=>({frameId:x.frameId,documentId:x.documentId,...x.result}))})`));
await sleep(100);
}catch(e){console.log('ERRO',e.message)}
c.close(); proc.kill();
