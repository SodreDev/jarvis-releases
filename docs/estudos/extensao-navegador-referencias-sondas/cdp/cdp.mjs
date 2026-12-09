import {spawn} from 'child_process'; import fs from 'fs';
export async function lancar(port, extDir, profile){
  const chrome=process.env.HOME+'/.cache/ms-playwright/chromium-1254/chrome-linux64/chrome';
  const args=['--headless=new','--no-sandbox','--remote-debugging-port='+port,'--user-data-dir='+profile,'--disable-extensions-except='+extDir,'--load-extension='+extDir,'--no-first-run','about:blank'];
  const p=spawn(chrome,args,{stdio:'ignore'});
  for(let i=0;i<50;i++){ try{ const r=await fetch(`http://127.0.0.1:${port}/json/version`); const j=await r.json(); return {proc:p, ws:j.webSocketDebuggerUrl, ver:j.Browser}; }catch{ await new Promise(r=>setTimeout(r,200)); } }
  throw new Error('chrome não subiu');
}
export class CDP{
  constructor(url){this.url=url;this.id=0;this.cb=new Map();this.ev=[];}
  async open(){ this.ws=new WebSocket(this.url); await new Promise((r,j)=>{this.ws.onopen=r;this.ws.onerror=j}); this.ws.onmessage=m=>{const d=JSON.parse(m.data); if(d.id&&this.cb.has(d.id)){const {res,rej}=this.cb.get(d.id);this.cb.delete(d.id); d.error?rej(new Error(JSON.stringify(d.error))):res(d.result)} else if(d.method){this.ev.push(d)}}; }
  send(method,params={},sessionId){ const id=++this.id; return new Promise((res,rej)=>{this.cb.set(id,{res,rej}); this.ws.send(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})}))}); }
  close(){this.ws.close()}
}
export const sleep=ms=>new Promise(r=>setTimeout(r,ms));
