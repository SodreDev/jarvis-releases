// sonda: cada frame reporta o próprio ambiente
chrome.runtime.sendMessage({url:location.href,top:window===top,title:document.title,origin:location.origin});
