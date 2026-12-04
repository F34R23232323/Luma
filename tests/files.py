"""File API integration checks. ONLY run against a disposable test deployment.

Set TEST_FILES_DISPOSABLE=1, TEST_API_URL, TEST_ORIGIN, TEST_ADMIN_EMAIL and
TEST_ADMIN_PASSWORD. Creates test users and modifies their quotas and suspension.
Uses only the Python standard library; no production credentials are expected.
"""
import http.cookiejar, json, os, secrets, unittest, urllib.request, urllib.error
BASE=os.environ.get('TEST_API_URL','http://api:8080')
ORIGIN=os.environ.get('TEST_ORIGIN',BASE)
class Client:
    def __init__(self):
        self.opener=urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
    def call(self,path,method='GET',body=None,headers=None):
        h={'Origin':ORIGIN,**(headers or {})}
        if isinstance(body,dict):body=json.dumps(body).encode();h['Content-Type']='application/json'
        req=urllib.request.Request(BASE+path,method=method,data=body,headers=h)
        try:r=self.opener.open(req,timeout=30)
        except urllib.error.HTTPError as e:r=e
        data=r.read()
        return r.status, json.loads(data) if 'application/json' in r.headers.get('Content-Type','') else data, r.headers
    def upload(self,name,body,headers=None):
        boundary='files-test-'+secrets.token_hex(8)
        data=f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode()+body+f'\r\n--{boundary}--\r\n'.encode()
        return self.call('/api/v1/files','POST',data,{'Content-Type':'multipart/form-data; boundary='+boundary,**(headers or {})})
class Files(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if os.environ.get('TEST_FILES_DISPOSABLE')!='1':raise RuntimeError('Requires explicit disposable test deployment opt-in')
        cls.admin=Client();s,b,_=cls.admin.call('/api/v1/auth/login','POST',{'email':os.environ['TEST_ADMIN_EMAIL'],'password':os.environ['TEST_ADMIN_PASSWORD']});assert s==200,b
        cls.owner=Client();cls.other=Client();cls.anon=Client();cls.password=secrets.token_urlsafe(24)
        for who in ['owner','other']:
            email=who+'-'+secrets.token_hex(6)+'@example.test'
            s,b,_=cls.admin.call('/api/v1/admin/users','POST',{'name':'File test '+who,'email':email,'password':cls.password,'role':'user'});assert s==200,b
            setattr(cls,who+'_id',b['id']);setattr(cls,who+'_email',email)
            s,b,_=getattr(cls,who).call('/api/v1/auth/login','POST',{'email':email,'password':cls.password});assert s==200,b
    def save(self,name='sample.ts',data=b'const answer = 42;'):
        s,b,_=self.owner.upload(name,data);self.assertEqual(s,200,b);return b['id']
    def share(self,id):
        s,b,_=self.owner.call('/api/v1/files/'+id+'/share','POST',{'days':1});self.assertEqual(s,200,b);return b['url'].split('#')[1]
    def test_01_private_authorization_and_csrf(self):
        id=self.save()
        for client in [self.anon,self.other]:
            for suffix in ['', '/content']:
                self.assertEqual(client.call('/api/v1/files/'+id+suffix)[0],404)
        self.assertEqual(self.other.call('/api/v1/files/'+id,'DELETE')[0],404)
        self.assertEqual(self.owner.upload('csrf.ts',b'const a=1',{'Origin':'https://wrong.example'})[0],403)
        s,b,h=self.owner.call('/api/v1/files/'+id+'/content');self.assertEqual(b,b'const answer = 42;');self.assertEqual(h['Cache-Control'],'no-store');self.assertEqual(h['X-Content-Type-Options'],'nosniff')
    def test_02_rotation_revocation_and_delete(self):
        id=self.save();first=self.share(id);second=self.share(id)
        self.assertEqual(self.anon.call(f'/api/v1/files/{id}?token={first}')[0],404)
        self.assertEqual(self.anon.call(f'/api/v1/files/{id}/content?token={second}')[0],200)
        self.assertEqual(self.owner.call(f'/api/v1/files/{id}/share','DELETE')[0],200)
        self.assertEqual(self.anon.call(f'/api/v1/files/{id}/content?token={second}',headers={'If-None-Match':'anything'})[0],404)
        token=self.share(id);self.assertEqual(self.owner.call('/api/v1/files/'+id,'DELETE')[0],200)
        self.assertEqual(self.anon.call(f'/api/v1/files/{id}/content?token={token}')[0],404)
    def test_03_signatures_size_and_safe_download(self):
        for name,data in [('fake.mp4',b'not video'),('bad.txt',b'\xff\x00'),('bad.svg',b'<svg/>'),('huge.ts',b'a'*262145),('empty.txt',b'')]:
            self.assertEqual(self.owner.upload(name,data)[0],400,name)
        self.assertEqual(self.owner.upload('huge.pdf',b'%PDF-'+b'x'*(20*1024*1024))[0],413)
        for name,data in [('doc.pdf',b'%PDF-1.7\n'),('archive.zip',b'PK\x05\x06'+b'\x00'*18),('clip.mp4',b'\x00\x00\x00\x18ftypmp42'),('clip.webm',b'\x1a\x45\xdf\xa3abc'),('song.mp3',b'ID3abc'),('sound.wav',b'RIFFabcdWAVEabc'),('song.ogg',b'OggSabc'),('song.flac',b'fLaCabc')]:
            id=self.save(name,data);s,b,h=self.owner.call(f'/api/v1/files/{id}/content');self.assertEqual(b,data)
            if name.endswith(('.pdf','.zip')):self.assertTrue(h['Content-Disposition'].startswith('attachment'))
        id=self.save('page.html',b'<script>alert(1)</script>');s,b,h=self.owner.call(f'/api/v1/files/{id}/content');self.assertTrue(h['Content-Type'].startswith('text/plain'));self.assertIn('sandbox',h['Content-Security-Policy'])
    def test_04_media_byte_ranges(self):
        data=b'RIFFabcdWAVE0123456789';id=self.save('sample.wav',data);token=self.share(id)
        path=f'/api/v1/files/{id}/content?token={token}'
        s,b,h=self.anon.call(path,headers={'Range':'bytes=4-7'});self.assertEqual(s,206);self.assertEqual(b,data[4:8]);self.assertEqual(h['Content-Range'],f'bytes 4-7/{len(data)}')
        s,b,h=self.anon.call(path,'HEAD');self.assertEqual(s,200);self.assertEqual(b,b'');self.assertEqual(int(h['Content-Length']),len(data))
        self.assertEqual(self.anon.call(path,headers={'Range':'bytes=-3'})[1],data[-3:])
        self.assertEqual(self.anon.call(path,headers={'Range':'bytes=999-'})[0],416)
        self.assertEqual(self.anon.call(path.replace(token,'0'*64),headers={'Range':'bytes=0-1'})[0],404)
    def test_05_list_export_and_lifetime_validation(self):
        id=self.save('find-me.py');s,b,_=self.owner.call('/api/v1/files?q=find-me');self.assertEqual([f['id'] for f in b['files']],[id])
        self.assertEqual(self.owner.call(f'/api/v1/files/{id}/share','POST',{'days':0})[0],400)
        self.share(id);s,b,_=self.owner.call('/api/v1/account/export');self.assertEqual(s,200);self.assertNotIn('share_hash',json.dumps(b));self.assertIn('find-me.py',json.dumps(b))
    def test_06_scoped_tokens(self):
        s,b,_=self.owner.call('/api/v1/account/tokens','POST',{'name':'read files','scopes':['images:read'],'password':self.password,'expires_days':1,'rate_limit':100});self.assertEqual(s,200,b)
        token=b['token'];headers={'Authorization':'Bearer '+token};id=self.save()
        self.assertEqual(self.anon.call('/api/v1/files/'+id,headers=headers)[0],200)
        self.assertEqual(self.anon.upload('denied.ts',b'abc',headers)[0],403)
        self.assertEqual(self.anon.call('/api/v1/files/'+id+'/share','POST',{'days':1},headers)[0],403)
    def test_07_quota_and_disabled_owner(self):
        self.assertEqual(self.admin.call('/api/v1/admin/users/'+self.owner_id,'PATCH',{'quota':1048576})[0],200)
        self.save('quota.pdf',b'%PDF-'+b'a'*700000)
        self.assertEqual(self.owner.upload('quota2.pdf',b'%PDF-'+b'b'*700000)[0],413)
        id=self.save();token=self.share(id)
        self.assertEqual(self.admin.call('/api/v1/admin/users/'+self.owner_id,'PATCH',{'disabled':True})[0],200)
        self.assertEqual(self.anon.call(f'/api/v1/files/{id}/content?token={token}')[0],404)
        self.assertEqual(self.admin.call('/api/v1/admin/users/'+self.owner_id,'PATCH',{'disabled':False})[0],200)
        s,b,_=self.owner.call('/api/v1/auth/login','POST',{'email':self.owner_email,'password':self.password});self.assertEqual(s,200,b)
    def test_08_storage_totals(self):
        s,b,_=self.owner.call('/api/v1/files');self.assertEqual(s,200);expected=sum(f['size'] for f in b['files'])
        s,b,_=self.owner.call('/api/v1/stats');self.assertEqual(s,200);self.assertEqual(b['summary']['storage'],expected)
        s,b,_=self.admin.call('/api/v1/admin/system');self.assertEqual(s,200);self.assertGreaterEqual(b['totals']['storage'],expected)
if __name__=='__main__':unittest.main(verbosity=2)
