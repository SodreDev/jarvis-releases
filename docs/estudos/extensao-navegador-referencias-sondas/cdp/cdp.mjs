import {spawn} from 'child_process';
import fs from 'fs';
import net from 'net';
import os from 'os';
import path from 'path';
import {fileURLToPath} from 'url';

// A extensão de sonda fica ao lado deste arquivo, não no diretório de onde o comando foi chamado.
export const EXT_DIR = path.join(path.dirname(fileURLToPath(import.meta.url)), 'ext');

function portaLivre() {
  return new Promise((res, rej) => {
    const s = net.createServer();
    s.once('error', rej);
    s.listen(0, '127.0.0.1', () => { const {port} = s.address(); s.close(() => res(port)); });
  });
}

// CHROMIUM = caminho do executável (ex.: o chromium do Playwright). Sem ele a sonda não roda.
// O perfil é um diretório temporário novo (em $TMPDIR) e some no fim.
export async function lancar() {
  const chrome = process.env.CHROMIUM;
  if (!chrome || !fs.existsSync(chrome)) {
    throw new Error('defina CHROMIUM com o caminho do executável do Chromium (veja o §6 do estudo)');
  }
  const perfil = fs.mkdtempSync(path.join(os.tmpdir(), 'jarvis-sonda-'));
  const port = await portaLivre();
  const args = ['--headless=new', '--no-sandbox', '--remote-debugging-port=' + port,
    '--user-data-dir=' + perfil, '--disable-extensions-except=' + EXT_DIR, '--load-extension=' + EXT_DIR,
    '--no-first-run', 'about:blank'];
  const proc = spawn(chrome, args, {stdio: 'ignore'});
  const fechar = async () => {
    proc.kill();
    await new Promise(r => setTimeout(r, 300));
    fs.rmSync(perfil, {recursive: true, force: true});
  };
  for (let i = 0; i < 50; i++) {
    try {
      const j = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
      return {proc, ws: j.webSocketDebuggerUrl, ver: j.Browser, fechar};
    } catch { await new Promise(r => setTimeout(r, 200)); }
  }
  await fechar();
  throw new Error('chrome não subiu');
}

export class CDP{
  constructor(url){this.url=url;this.id=0;this.cb=new Map();this.ev=[];}
  async open(){ this.ws=new WebSocket(this.url); await new Promise((r,j)=>{this.ws.onopen=r;this.ws.onerror=j}); this.ws.onmessage=m=>{const d=JSON.parse(m.data); if(d.id&&this.cb.has(d.id)){const {res,rej}=this.cb.get(d.id);this.cb.delete(d.id); d.error?rej(new Error(JSON.stringify(d.error))):res(d.result)} else if(d.method){this.ev.push(d)}}; }
  send(method,params={},sessionId){ const id=++this.id; return new Promise((res,rej)=>{this.cb.set(id,{res,rej}); this.ws.send(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})}))}); }
  close(){this.ws.close()}
}
export const sleep=ms=>new Promise(r=>setTimeout(r,ms));
