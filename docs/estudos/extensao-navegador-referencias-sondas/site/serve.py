import http.server, socketserver, sys, os
port=int(sys.argv[1]); os.chdir(sys.argv[2])
class H(http.server.SimpleHTTPRequestHandler):
    extensions_map={**http.server.SimpleHTTPRequestHandler.extensions_map,'.html':'text/html; charset=utf-8'}
    def do_GET(self):
        if self.path.startswith('/api/falha'):
            self.send_response(500); self.end_headers(); self.wfile.write(b'erro'); return
        super().do_GET()
socketserver.TCPServer.allow_reuse_address=True
with socketserver.TCPServer(('127.0.0.1',port),H) as s: s.serve_forever()
