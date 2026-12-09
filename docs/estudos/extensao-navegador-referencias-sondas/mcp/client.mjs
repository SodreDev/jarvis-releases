import {Client} from '@modelcontextprotocol/sdk/client/index.js';
import {StdioClientTransport} from '@modelcontextprotocol/sdk/client/stdio.js';
import fs from 'fs';
// uso: node client.mjs <saida-prefixo> <roteiro.json|-> <cmd> [args...]
const [,, out, roteiro, cmd, ...args] = process.argv;
const t = new StdioClientTransport({command: cmd, args, env: {...process.env, CHROME_DEVTOOLS_MCP_NO_USAGE_STATISTICS:'1', CHROME_DEVTOOLS_MCP_NO_UPDATE_CHECKS:'1'}});
const c = new Client({name:'estudo',version:'0'});
await c.connect(t);
const tools = await c.listTools();
fs.writeFileSync(out+'.tools.json', JSON.stringify(tools.tools,null,1));
console.log('ferramentas:', tools.tools.length);
if (roteiro !== '-') {
  const steps = JSON.parse(fs.readFileSync(roteiro,'utf8'));
  let log = '';
  for (const s of steps) {
    const t0=Date.now();
    let r;
    try { r = await c.callTool({name:s.tool, arguments:s.args||{}}, undefined, {timeout: 60000}); } catch(e) { r = {erro: String(e)}; }
    const txt = (r.content||[]).map(x=> x.type==='text'? x.text : `[${x.type} ${x.mimeType||''} ${(x.data||'').length}b]`).join('\n') || JSON.stringify(r);
    log += `\n##### ${s.tool} ${JSON.stringify(s.args||{})}  (${Date.now()-t0} ms)${r.isError?' [isError]':''}\n${txt}\n`;
    if (s.pause) await new Promise(r=>setTimeout(r,s.pause));
  }
  fs.writeFileSync(out+'.log.txt', log);
}
await c.close();
