self.eventos=[];
chrome.webNavigation.onCommitted.addListener(d=>self.eventos.push(['committed',d.frameId,d.url,d.transitionType]));
chrome.webNavigation.onHistoryStateUpdated.addListener(d=>self.eventos.push(['history',d.frameId,d.url]));
chrome.webNavigation.onCompleted.addListener(d=>self.eventos.push(['completed',d.frameId,d.url]));
chrome.tabs.onUpdated.addListener((id,ch,tab)=>self.eventos.push(['tabs.onUpdated',id,JSON.stringify(ch),'tab.title='+tab.title,'tab.url='+tab.url]));
self.dbgev=[];
chrome.debugger.onEvent.addListener((src,m,p)=>{ if(['Target.attachedToTarget','Page.frameNavigated','Page.navigatedWithinDocument','Page.javascriptDialogOpening'].includes(m)) self.dbgev.push([JSON.stringify(src),m,JSON.stringify(p).slice(0,300)])});
