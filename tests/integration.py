"""Real HTTP integration tests. Run against an isolated development deployment.

Requires Pillow and the matching frontend for the external ShareX upload check.
Creates a random initial administrator only when the server is uninitialized.
Credentials stay in the ignored .data directory with mode 0600.
"""
import io, json, os, pathlib, secrets, time, unittest, urllib.request, urllib.error, http.cookiejar
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASE = os.environ.get('TEST_API_URL', 'http://localhost:8080')
ORIGIN = os.environ.get('TEST_ORIGIN', 'http://localhost:3000')

class Client:
    def __init__(self):
        self.cookies = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.cookies))
    def request(self, path, method='GET', data=None, headers=None, raw=False):
        h={'Origin':ORIGIN}
        if headers: h.update(headers)
        if h.get('Origin') is None:h.pop('Origin',None)
        if data is not None and not isinstance(data,bytes):
            data=json.dumps(data).encode();h['Content-Type']='application/json'
        req=urllib.request.Request(path if path.startswith('http') else BASE+path,data=data,headers=h,method=method)
        try:r=self.opener.open(req,timeout=35)
        except urllib.error.HTTPError as e:r=e
        body=r.read()
        return r.status, body if raw else json.loads(body), r.headers
    def upload(self, name='test.png', visibility='private', data=None, token=None, folder=None, endpoint=None):
        if data is None:
            im=Image.new('RGB',(96,64),(50,110,180));b=io.BytesIO();im.save(b,'PNG');data=b.getvalue()
        boundary='luma-test-'+secrets.token_hex(12)
        body=(f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: image/png\r\n\r\n'.encode()+data+f'\r\n--{boundary}--\r\n'.encode())
        headers={'Content-Type':f'multipart/form-data; boundary={boundary}'}
        if token:headers.update({'Authorization':'Bearer '+token,'Origin':None})
        return self.request(endpoint or '/api/v1/upload?visibility='+visibility+('&folder='+folder if folder else ''),'POST',body,headers)

def credentials():
    path=ROOT/'.data/test-account.json'
    if path.exists():return json.loads(path.read_text())
    return {'email':'alex@luma.local','password':secrets.token_urlsafe(30),'name':'Alex Morgan'}

def initialize():
    client=Client();creds=credentials()
    status,data,_=client.request('/api/v1/auth/status')
    assert status==200,data
    if not data['initialized']:
        token=(ROOT/'.data/test-setup-key').read_text().strip()
        status,data,_=client.request('/api/v1/auth/setup','POST',{**creds,'setup_token':token})
        assert status==200,data
        path=ROOT/'.data/test-account.json';path.parent.mkdir(exist_ok=True,mode=0o700);path.write_text(json.dumps(creds));path.chmod(0o600)
    status,data,_=client.request('/api/v1/auth/login','POST',creds)
    assert status==200,data
    return client,creds

class Integration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.client,cls.creds=initialize();cls.anon=Client();cls.ids=[];cls.profile_ids=[];cls.folder_ids=[];cls.collection_ids=[]
    def upload(self,**kwargs):
        status,data,h=self.client.upload(**kwargs);self.assertEqual(status,200,data);self.ids.append(data['id']);return data
    def folder(self,name,parent=None):
        s,r,_=self.client.request('/api/v1/folders','POST',{'name':name+'-'+secrets.token_hex(3),'parent_id':parent});self.assertEqual(s,200,r);self.folder_ids.append(r['id']);return r['id']
    def test_01_authentication_and_csrf(self):
        self.assertEqual(self.anon.request('/api/v1/images')[0],401)
        self.assertEqual(self.client.request('/api/v1/folders','POST',{'name':'blocked'},{'Origin':'https://attacker.test'})[0],403)
        s,data,h=self.client.request('/api/v1/auth/login','POST',self.creds)
        self.assertEqual(s,200);self.assertIn('HttpOnly',h['Set-Cookie']);self.assertIn('SameSite=Lax',h['Set-Cookie'])
        self.assertEqual(self.client.request('/api/v1/auth/setup','POST',{**self.creds,'setup_token':(ROOT/'.data/test-setup-key').read_text().strip()})[0],409)
    def test_02_private_original_thumbnail_variants(self):
        data=self.upload()
        for path in [f'/i/{data["id"]}.png',f'/t/{data["id"]}.webp',f'/i/{data["id"]}.gif',f'/i/{data["id"]}.png?w=24']:
            self.assertEqual(self.anon.request(path)[0],404,path)
            s,body,h=self.client.request(path,raw=True);self.assertEqual(s,200,body);self.assertTrue(h['Content-Type'].startswith('image/'));self.assertIn('must-revalidate',h['Cache-Control'])
        self.assertEqual(self.anon.request('/api/v1/images/'+data['id'])[0],401)
    def test_03_direct_bytes_gif_and_nondestructive_transform(self):
        data=self.upload(visibility='unlisted');path=f'/i/{data["id"]}.png'
        s,original,h=self.anon.request(path,raw=True);self.assertEqual(s,200);self.assertTrue(original.startswith(b'\x89PNG'))
        s,out,h=self.anon.request(path+'?w=48&h=32&filter=noir&format=jpg',raw=True);self.assertEqual(s,200,out);self.assertEqual(h['Content-Type'],'image/jpeg');im=Image.open(io.BytesIO(out));self.assertEqual(im.size,(48,32));r,g,b=im.convert('RGB').getpixel((5,5));self.assertTrue(abs(r-g)<3 and abs(g-b)<3)
        s,gif,h=self.anon.request(f'/i/{data["id"]}.gif?discord=true',raw=True);self.assertEqual(s,200,gif);self.assertTrue(gif.startswith(b'GIF'));self.assertEqual(h['Content-Type'],'image/gif');im=Image.open(io.BytesIO(gif));self.assertEqual(im.size,(96,64));self.assertEqual(im.n_frames,2);im.seek(0);frame=im.convert('RGB').tobytes();im.seek(1);self.assertEqual(frame,im.convert('RGB').tobytes())
        self.assertEqual(self.anon.request(path,raw=True)[1],original)
        self.assertEqual(self.anon.request(path+'?w=99999')[0],400)
        self.assertEqual(self.anon.request(path+'?filter=evil')[0],400)
    def test_04_visibility_revalidation_etag_and_trash(self):
        data=self.upload(visibility='public');path=f'/i/{data["id"]}.png'
        s,_,h=self.anon.request(path,raw=True);etag=h['ETag'];self.assertEqual(self.anon.request(path,headers={'If-None-Match':etag},raw=True)[0],304)
        self.client.request('/api/v1/images/'+data['id'],'PATCH',{'visibility':'private'})
        self.assertEqual(self.anon.request(path,headers={'If-None-Match':etag},raw=True)[0],404)
        self.client.request('/api/v1/images/'+data['id'],'DELETE')
        self.assertEqual(self.client.request(path,raw=True)[0],404)
        self.client.request('/api/v1/images/'+data['id'],'PATCH',{'restore':True})
        self.assertEqual(self.client.request(path,raw=True)[0],200)
    def test_05_share_revocation_and_original_auth(self):
        data=self.upload();s,share,_=self.client.request('/api/v1/shares','POST',{'image_id':data['id'],'expires_hours':24});self.assertEqual(s,200,share)
        path=urllib.parse.urlsplit(share['url']);url=path.path+'?'+path.query
        self.assertEqual(self.anon.request(url,raw=True)[0],200)
        self.assertEqual(self.anon.request(url+'&w=20&format=webp',raw=True)[0],200)
        self.client.request('/api/v1/shares/'+share['id'],'DELETE')
        self.assertEqual(self.anon.request(url,raw=True)[0],404)
        self.assertEqual(self.anon.request(url+'&w=20&format=webp',raw=True)[0],404)
    def test_06_folders_collections_and_stable_urls(self):
        a=self.folder('test-parent');b=self.folder('test-child',a);data=self.upload(folder=b,visibility='unlisted');url=f'/i/{data["id"]}.png'
        s,r,_=self.client.request('/api/v1/folders/'+a,'PATCH',{'name':'cycle','parent_id':b});self.assertEqual(s,400,r)
        self.client.request('/api/v1/images/'+data['id'],'PATCH',{'folder_id':a,'favorite':True,'tags':['verified']})
        self.assertEqual(self.anon.request(url,raw=True)[0],200)
        s,r,_=self.client.request('/api/v1/images?folder='+a+'&favorite=true&q=verified');self.assertEqual(s,200,r);self.assertEqual(r['total'],1)
        s,c,_=self.client.request('/api/v1/collections','POST',{'name':'test-collection'});self.assertEqual(s,200,c);self.collection_ids.append(c['id'])
        self.client.request('/api/v1/collections/'+c['id']+'/images','POST',{'image_ids':[data['id']]})
        self.assertEqual(self.client.request('/api/v1/images?collection='+c['id'])[1]['total'],1)
    def test_07_sharex_config_routing_and_rotation(self):
        a=self.folder('test-sharex');b=self.folder('test-rerouted');payload={'name':'Integration test','folder_id':a,'visibility':'unlisted','tags':['sharex-test'],'date_routing':'day'}
        s,p,_=self.client.request('/api/v1/profiles','POST',payload);self.assertEqual(s,200,p);self.profile_ids.append(p['id']);cfg=p['sxcu']
        self.assertEqual(cfg['Body'],'MultipartFormData');self.assertEqual(cfg['FileFormName'],'file');self.assertEqual(cfg['URL'],'{json:url}');self.assertEqual(cfg['ThumbnailURL'],'{json:thumbnail_url}');self.assertEqual(cfg['ErrorMessage'],'{json:error}');self.assertNotIn('DeletionURL',cfg)
        s,r,_=self.anon.upload(token=p['token'],endpoint=cfg['RequestURL']);self.assertEqual(s,200,r);self.ids.append(r['id']);self.assertIsNone(r['deletion_url']);self.assertEqual(r['folder'],time.strftime('%d',time.gmtime()))
        image=self.client.request('/api/v1/images/'+r['id'])[1];self.assertEqual(image['source'],'ShareX');self.assertEqual(image['tags'],['sharex-test'])
        self.client.request('/api/v1/profiles/'+p['id'],'PATCH',{**payload,'folder_id':b,'date_routing':'none'})
        s,r,_=self.anon.upload(token=p['token']);self.assertEqual(s,200,r);self.ids.append(r['id']);self.assertEqual(self.client.request('/api/v1/images/'+r['id'])[1]['folder_id'],b)
        s,new,_=self.client.request('/api/v1/profiles/'+p['id']+'/rotate','POST');self.assertEqual(s,200,new);self.assertNotEqual(new['token'],p['token']);self.assertEqual(self.anon.upload(token=p['token'])[0],401)
        self.client.request('/api/v1/profiles/'+p['id'],'DELETE');self.assertEqual(self.anon.upload(token=new['token'])[0],401)
        listing=self.client.request('/api/v1/profiles')[1];self.assertNotIn('token',listing[0]);self.assertNotIn('token_hash',listing[0])
    def test_08_reject_unsafe_inputs(self):
        self.assertEqual(self.client.upload(name='test.svg',data=b'<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>')[0],415)
        self.assertEqual(self.client.upload(name='fake.png',data=b'not an image')[0],415)
        self.assertEqual(self.client.request('/api/v1/folders','POST',{'name':'../escape'})[0],400)
        s,r,h=self.client.request('/api/v1/images/not-a-real-id','DELETE');self.assertEqual(s,404);self.assertEqual(h['Content-Type'],'application/json')
        s,r,h=self.client.request('/api/v1/folders','POST',{'name':'test','parent_id':'invalid'});self.assertEqual(s,422);self.assertIn('error',r)
        s,r,h=self.client.request('/api/v1/upload','POST',b'x'*22*1024*1024,{'Content-Type':'multipart/form-data; boundary=a'});self.assertIn(s,[400,413])
    def test_09_statistics_are_live(self):
        s,r,_=self.client.request('/api/v1/stats');self.assertEqual(s,200,r);self.assertGreaterEqual(r['summary']['images'],len(self.ids));self.assertEqual(len(r['history']),30);self.assertGreater(r['summary']['storage'],0);self.assertGreaterEqual(r['summary']['requests'],1)
    def test_10_cookie_logout(self):
        other=Client();self.assertEqual(other.request('/api/v1/auth/login','POST',self.creds)[0],200);self.assertEqual(other.request('/api/v1/auth/logout','POST')[0],200);self.assertEqual(other.request('/api/v1/auth/me')[0],401)
    def test_11_account_isolation_suspension_password_and_sessions(self):
        creds={'name':'Isolated test member','email':secrets.token_hex(8)+'@example.test','password':secrets.token_urlsafe(24),'role':'user'}
        s,u,_=self.client.request('/api/v1/admin/users','POST',creds);self.assertEqual(s,200,u)
        member=Client();second=Client()
        self.assertEqual(member.request('/api/v1/auth/login','POST',creds)[0],200)
        self.assertEqual(second.request('/api/v1/auth/login','POST',creds)[0],200)
        mine=self.upload()
        self.assertEqual(member.request('/api/v1/images/'+mine['id'])[0],404)
        self.assertEqual(member.request('/api/v1/images/'+mine['id'],'PATCH',{'visibility':'public'})[0],404)
        self.assertEqual(member.request('/i/'+mine['id']+'.gif',raw=True)[0],404)
        self.assertEqual(member.request('/api/v1/admin')[0],404)
        # Role-protected mutations now return an explicit 403 permission response.
        self.assertEqual(member.request('/api/v1/admin/users','POST',creds)[0],403)
        s,sessions,_=member.request('/api/v1/auth/sessions');self.assertEqual(s,200);self.assertGreaterEqual(len(sessions),2)
        other=next(v for v in sessions if not v['current'])
        self.assertEqual(member.request('/api/v1/auth/sessions/'+other['id'],'DELETE')[0],200)
        self.assertEqual(second.request('/api/v1/auth/me')[0],401)
        new=secrets.token_urlsafe(30)
        self.assertEqual(member.request('/api/v1/auth/password','POST',{'current_password':creds['password'],'new_password':new})[0],200)
        self.assertEqual(second.request('/api/v1/auth/login','POST',creds)[0],401)
        creds['password']=new;self.assertEqual(second.request('/api/v1/auth/login','POST',creds)[0],200)
        s,uploaded,_=member.upload(visibility='public');self.assertEqual(s,200,uploaded)
        path='/i/'+uploaded['id']+'.png';self.assertEqual(self.anon.request(path,raw=True)[0],200)
        self.assertEqual(self.client.request('/api/v1/admin/users/'+u['id'],'PATCH',{'disabled':True})[0],200)
        self.assertEqual(self.anon.request(path,raw=True)[0],404)
        self.assertEqual(member.request('/api/v1/auth/me')[0],401)
        self.assertEqual(member.request('/api/v1/auth/login','POST',creds)[0],401)
    @classmethod
    def tearDownClass(cls):
        for id in cls.ids:cls.client.request('/api/v1/images/'+id,'DELETE')
        # Cleanup is limited to the fixtures created by this run; no account-wide purge.
        for id in cls.collection_ids:cls.client.request('/api/v1/collections/'+id,'DELETE')

if __name__=='__main__':unittest.main(verbosity=2)
