import {lancar,CDP,sleep} from './cdp.mjs';
const B='http://127.0.0.1:18765';
const {proc,ws,ver}=await lancar(9369,process.cwd()+'/ext',process.cwd()+'/perfil3');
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
const evs=await ev(`self.dbgev.filter(e=>e[1]==='Target.attachedToTarget').map(e=>e[0]+'|'+e[2])`);
out('n eventos attachedToTarget', evs.length);
const sid=await ev(`new Promise(r=>{const l=(s,m,p)=>{}; r(null)})`);
// pega sessionId do evento via listener temporário: reanexa auto-attach pra reemitir
await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Target.setAutoAttach',{autoAttach:false,waitForDebuggerOnStart:false,flatten:true})`);
await ev(`self.dbgev.length=0; self.sess=[]; chrome.debugger.onEvent.addListener((s,m,p)=>{ if(m==='Target.attachedToTarget') self.sess.push({sessionId:p.sessionId,type:p.targetInfo.type,url:p.targetInfo.url,title:p.targetInfo.title,parent:p.targetInfo.parentFrameId}) }); chrome.debugger.sendCommand({tabId:${tabId}},'Target.setAutoAttach',{autoAttach:true,waitForDebuggerOnStart:false,flatten:true})`);
await sleep(600);
const ss=await ev(`self.sess`);
out('sessões filhas (OOPIF)', ss);
for(const s of ss){
 out('AX do OOPIF '+s.url+' (sessionId do filho)', await ev(`chrome.debugger.sendCommand({tabId:${tabId},sessionId:'${s.sessionId}'},'Accessibility.getFullAXTree',{}).then(r=>r.nodes.filter(n=>!n.ignored&&['button','textbox','RootWebArea'].includes(n.role?.value)).map(n=>[n.role.value,n.name?.value])).catch(e=>'ERR '+e.message)`));
 out('Runtime.evaluate no OOPIF', await ev(`chrome.debugger.sendCommand({tabId:${tabId},sessionId:'${s.sessionId}'},'Runtime.evaluate',{expression:'JSON.stringify([location.href,document.title])',returnByValue:true}).then(r=>r.result.value).catch(e=>'ERR '+e.message)`));
}
out('Page.getFrameTree do principal (o OOPIF aparece como filho?)', await ev(`chrome.debugger.sendCommand({tabId:${tabId}},'Page.getFrameTree',{}).then(r=>(r.frameTree.childFrames||[]).map(f=>[f.frame.name,f.frame.url]))`));
}catch(e){console.log('ERRO',e.stack||e.message)}
c.close(); proc.kill();
