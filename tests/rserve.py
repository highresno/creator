import http.server,os,re,sys
class H(http.server.SimpleHTTPRequestHandler):
    def send_head(self):
        p=self.translate_path(self.path);r=self.headers.get('Range')
        if not r or not os.path.isfile(p):return super().send_head()
        m=re.match(r'bytes=(\d*)-(\d*)',r);size=os.path.getsize(p);a=int(m.group(1) or 0);b=int(m.group(2)) if m.group(2) else size-1
        f=open(p,'rb');f.seek(a);self.send_response(206);self.send_header('Content-Type',self.guess_type(p));self.send_header('Content-Range',f'bytes {a}-{b}/{size}');self.send_header('Content-Length',str(b-a+1));self.send_header('Accept-Ranges','bytes');self.end_headers()
        self._len=b-a+1;return f
    def copyfile(self,src,dst):
        n=getattr(self,'_len',None)
        if n is None:return super().copyfile(src,dst)
        while n>0:
            c=src.read(min(65536,n))
            if not c:break
            dst.write(c);n-=len(c)
    def log_message(self,*a):pass
os.chdir(sys.argv[1]);http.server.ThreadingHTTPServer(('',int(sys.argv[2])),H).serve_forever()
