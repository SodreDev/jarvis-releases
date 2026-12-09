import fs from 'fs';
const [,,file]=process.argv; const tools=JSON.parse(fs.readFileSync(file,'utf8'));
function ty(p){ if(!p) return '?'; if(p.enum) return p.enum.map(e=>JSON.stringify(e)).join('\|'); if(p.anyOf) return p.anyOf.map(ty).join(' \| '); if(p.type==='array') return 'array<'+ty(p.items)+'>'; if(p.type==='object'&&p.properties) return '{'+Object.entries(p.properties).map(([k,v])=>k+': '+ty(v)).join(', ')+'}'; return Array.isArray(p.type)?p.type.join('\|'):(p.type||'?'); }
for(const t of tools){
  console.log(`\n#### \`${t.name}\``);
  console.log((t.description||'').replace(/\s+/g,' ').trim().slice(0,400));
  const pr=t.inputSchema?.properties||{}; const req=new Set(t.inputSchema?.required||[]);
  const ks=Object.keys(pr);
  if(!ks.length){console.log('\nParâmetros: nenhum.');continue}
  console.log('\n| parâmetro | tipo | obrig. | descrição |\n|---|---|---|---|');
  for(const k of ks){const p=pr[k];console.log(`| \`${k}\` | ${ty(p)}${p.default!==undefined?' (padrão '+JSON.stringify(p.default)+')':''} | ${req.has(k)&&p.default===undefined?'sim':'não'} | ${(p.description||'').replace(/\s+/g,' ').replace(/\|/g,'/').slice(0,260)} |`)}
}
