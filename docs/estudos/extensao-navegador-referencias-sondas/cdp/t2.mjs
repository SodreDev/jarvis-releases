import {lancar,CDP,sleep} from './cdp.mjs';
const B='http://127.0.0.1:18765';
const {proc,ws,ver}=await lancar(9369,process.cwd()+'/ext',process.cwd()+'/perfil2');
const c=new CDP(ws); await c.open();
const out=(t,o)=>console.log('\n== '+t+'\n'+(typeof o==='string'?o:JSON.stringify(o,null,1)));
try{
await sleep(1500);
const {targetInfos}=await c.send('Target.getTargets');
const sw=targetInfos.find(t=>t.type==='service_worker'&&t.url.includes('bg.js'));
const {sessionId:sws}=await c.send('Target.attachToTarget',{targetId:sw.targetId,flatten:true});
const ev=async(expr)=>{const r=await c.send('Runtime.evaluate',{expression:expr,awaitPromise:true,returnByValue:true},sws); return r.exceptionDetails?{EXC:r.exceptionDetails.exception?.description||r.exceptionDetails.text}:r.result.value};
const {targetId:tid}=await c.send('Target.createTarget',{url:B+'/index2.html'});
await sleep(2000);
const tabId=await ev(`chrome.tabs.query({}).then(t=>t.find(x=>x.url.includes('index2')).id)`);
out('tabId',tabId);
// attach e autoattach
out('attach', await ev(`chrome.debugger.attach({tabId:${tabId}},'1.3').then(()=>'ok').catch(e=>'ERR '+e.message)`));
out('attach 2x (mesmo cliente)', await ev(`chrome.debugger.attach({tabId:${tabId}},'1.3').then(()=>'ok').catch(e=>'ERR '+e.message)`));
out('autoAttach flatten', await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Target.setAutoAttach',{autoAttach:true,waitForDebuggerOnStart:false,flatten:true}).then(()=> 'ok').catch(e=>'ERR '+e.message)`));
await sleep(500);
out('eventos Target.attachedToTarget', await ev(`self.dbgev.filter(e=>e[1]==='Target.attachedToTarget').map(e=>e[2].slice(0,260))`));
out('debugger.getTargets', await ev(`chrome.debugger.getTargets().then(t=>t.filter(x=>x.tabId===${tabId}||x.type==='iframe'||x.type==='page').map(x=>({type:x.type,title:x.title,url:x.url,tabId:x.tabId,attached:x.attached})))`));
// AX tree do frame principal: closed shadow? iframes?
const ax=await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Accessibility.getFullAXTree',{}).then(r=>r.nodes.filter(n=>!n.ignored&&['button','textbox','RootWebArea','Iframe','link'].includes(n.role?.value)).map(n=>[n.role.value,n.name?.value,n.frameId?.slice(0,6)||'' , n.backendDOMNodeId]))`);
out('getFullAXTree (frame principal) — papéis relevantes', ax);
// DOM pierce
const dom=await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'DOM.getDocument',{depth:-1,pierce:true}).then(r=>{const acha=[];(function w(n){ if(n.shadowRoots) for(const s of n.shadowRoots) acha.push(['shadowRoot',s.shadowRootType,n.nodeName+'#'+((n.attributes||[]).join('=')||'')]); if(n.contentDocument) acha.push(['contentDocument',n.contentDocument.documentURL, n.frameId?.slice(0,6)]); for(const k of (n.children||[])) w(k); if(n.contentDocument) w(n.contentDocument); for(const s of (n.shadowRoots||[])) w(s)})(r.root);return acha})`);
out('DOM.getDocument depth:-1 pierce:true — shadow roots e contentDocument', dom);
const fd=await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'DOM.getFlattenedDocument',{depth:-1,pierce:true}).then(r=>r.nodes.filter(n=>n.shadowRootType).map(n=>n.shadowRootType)).catch(e=>'ERR '+e.message)`);
out('DOM.getFlattenedDocument (deprecated) shadowRootType', fd);
// frame tree
out('Page.getFrameTree', await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.getFrameTree',{}).then(r=>JSON.stringify(r.frameTree,(k,v)=>k==='securityOrigin'||k==='mimeType'||k==='crossOriginIsolatedContextType'||k==='secureContextType'||k==='gatedAPIFeatures'||k==='adFrameStatus'||k==='loaderId'?undefined:v))`));
// AX por frameId de filho (sem sessão)
const filhos=await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.getFrameTree',{}).then(r=>(r.frameTree.childFrames||[]).map(f=>[f.frame.id,f.frame.url]))`);
for(const [fid,furl] of filhos){
  out('getFullAXTree{frameId} do filho '+furl, await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Accessibility.getFullAXTree',{frameId:'${fid}'}).then(r=>r.nodes.filter(n=>!n.ignored&&['button','textbox','RootWebArea'].includes(n.role?.value)).map(n=>[n.role.value,n.name?.value])).catch(e=>'ERR '+e.message)`));
}
// sessões filhas
const sessoes=await ev(`self.dbgev.filter(e=>e[1]==='Target.attachedToTarget').map(e=>JSON.parse(e[2]))`);
out('sessões filhas via autoattach', Array.isArray(sessoes)?sessoes.map(s=>({sessionId:s.sessionId,type:s.targetInfo?.type,url:s.targetInfo?.url,title:s.targetInfo?.title})):sessoes);
// dialog
await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.enable',{})`);
await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Runtime.evaluate',{expression:"setTimeout(()=>alert('dlg-teste'),50)"})`);
await sleep(600);
out('Page.javascriptDialogOpening visto no onEvent?', await ev(`self.dbgev.filter(e=>e[1]==='Page.javascriptDialogOpening').map(e=>e[2])`));
out('handleJavaScriptDialog', await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.handleJavaScriptDialog',{accept:true}).then(()=>'ok').catch(e=>'ERR '+e.message)`));
// screenshot fullPage da lista
out('screenshot clip/captureBeyondViewport (tam. base64)', await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.getLayoutMetrics',{}).then(async m=>{const w=m.cssContentSize.width,h=m.cssContentSize.height;const s=await chrome.debugger.sendCommand({tabId:${tabId}},'Page.captureScreenshot',{format:'jpeg',quality:40,captureBeyondViewport:true,clip:{x:0,y:0,width:w,height:h,scale:1}});return {content:[w,h],viewport:[m.cssVisualViewport.clientWidth,m.cssVisualViewport.clientHeight],b64len:s.data.length}})`));
// chrome:// attach
out('attach em chrome://version', await ev(`chrome.tabs.create({url:'chrome://version'}).then(async t=>{await new Promise(r=>setTimeout(r,500));return chrome.debugger.attach({tabId:t.id},'1.3').then(()=>'ok').catch(e=>'ERR '+e.message)})`));
// outro cliente CDP (DevTools) ja anexado?
const {sessionId:ps}=await c.send('Target.attachToTarget',{targetId:tid,flatten:true});
out('2º cliente CDP (browser WS) anexado enquanto a extensão está anexada', ps?'anexou (sessionId '+ps.slice(0,6)+')':'falhou');
out('detach', await ev(`chrome.debugger.detach({tabId:${tabId}}).then(()=>'ok')`));
}catch(e){console.log('ERRO',e.stack||e.message)}
c.close(); proc.kill();
