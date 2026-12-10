"""Advanced ShareX contracts tested using the exported uploader configuration."""
import io,json,secrets,unittest,pathlib
from PIL import Image
from integration import Client,initialize,BASE
class Profiles(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated test API.')
        cls.admin,_=initialize()
    def setUp(self):
        self.creds={'name':'Profile fixture','email':f'profile-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
        s,r,_=self.admin.request('/api/v1/admin/users','POST',self.creds);self.assertEqual(s,200,r);self.owner=r['id'];self.client=Client();self.assertEqual(self.client.request('/api/v1/auth/login','POST',self.creds)[0],200)
    def tearDown(self):self.client.request('/api/v1/account','DELETE',{'password':self.creds['password'],'confirmation':self.creds['email']})
    def call(self,path,method='GET',data=None,status=200):
        s,r,_=self.client.request(path,method,data);self.assertEqual(s,status,r);return r
    def folder(self,name):return self.call('/api/v1/folders','POST',{'name':name})['id']
    def image(self,fmt='PNG'):
        out=io.BytesIO();Image.new('RGB',(32,24),(67,160,120)).save(out,fmt);return out.getvalue()
    def upload(self,config,name='image.png',data=None,status=200,arguments=None):
        boundary='----'+secrets.token_hex(10);body=b''
        for k,v in (config.get('Arguments',{}) if arguments is None else arguments).items():body+=f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
        body+=f'--{boundary}\r\nContent-Disposition: form-data; name="{config["FileFormName"]}"; filename="{name}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode()+(self.image() if data is None else data)+f'\r\n--{boundary}--\r\n'.encode()
        # Exercise the exported endpoint through the frontend exactly as an external uploader does.
        s,r,_=Client().request(config['RequestURL'],'POST',body,{**config['Headers'],'Origin':None,'Content-Type':f'multipart/form-data; boundary={boundary}'});self.assertEqual(s,status,r);return r
    def profile(self,**values):return self.call('/api/v1/profiles','POST',{'name':'Advanced profile','visibility':'unlisted','tags':['sharex'],'date_routing':'none',**values})
    def test_01_mime_routes_detected_bytes_and_viewer_preference(self):
        base=self.folder('Default');gifs=self.folder('GIFs')
        profile=self.profile(folder_id=base,date_routing='monthname',options={'url_kind':'viewer','upload':{'filename_pattern':'Capture-{date}-{id}'},'rules':[{'kind':'mime','pattern':'image/gif','folder_id':gifs}]})
        result=self.upload(profile['sxcu'],'disguised.png',self.image('GIF'));self.assertIn('/view/',result['url']);self.assertIn('/i/',result['direct_url']);im=self.call('/api/v1/images/'+result['id']);self.assertEqual(im['extension'],'gif');self.assertTrue(im['filename'].startswith('Capture-'))
        folders={f['id']:f for f in self.call('/api/v1/folders')};parent=folders[im['folder_id']]['parent_id'];self.assertEqual(folders[parent]['parent_id'],gifs)
        self.assertEqual(Client().request(result['direct_url'],raw=True)[2]['Content-Type'],'image/gif')
        png=self.upload(profile['sxcu']);im=self.call('/api/v1/images/'+png['id']);folders={f['id']:f for f in self.call('/api/v1/folders')};self.assertEqual(folders[folders[im['folder_id']]['parent_id']]['parent_id'],base)
    def test_02_filename_priority_and_explicit_metadata(self):
        named=self.folder('Screenshots');work=self.folder('Work')
        rules=[{'kind':'filename','pattern':'Screenshot-*.png','folder_id':named},{'kind':'metadata','key':'project','pattern':'work','folder_id':work,'subpath':'{year}'}]
        profile=self.profile(options={'metadata':{'project':'work'},'rules':rules});config=profile['sxcu'];self.assertEqual(json.loads(config['Arguments']['metadata']),{'project':'work'})
        image=self.upload(config,'Screenshot-123.png');self.assertEqual(self.call('/api/v1/images/'+image['id'])['folder_id'],named)
        image=self.upload(config);im=self.call('/api/v1/images/'+image['id']);folders={f['id']:f for f in self.call('/api/v1/folders')};self.assertEqual(folders[im['folder_id']]['parent_id'],work)
        image=self.upload(config,arguments={});self.assertIsNone(self.call('/api/v1/images/'+image['id'])['folder_id'])
        rotated=self.call('/api/v1/profiles/'+profile['id']+'/rotate','POST');self.assertEqual(rotated['sxcu']['Arguments'],config['Arguments']);self.upload(config,status=401)
    def test_unfiled_listing_keeps_sharex_captures_in_their_folder(self):
        folder=self.folder('Captures');profile=self.profile(folder_id=folder)
        capture=self.upload(profile['sxcu']);capture_id=capture['id']
        loose=self.upload(self.profile()['sxcu'],'unfiled.png');loose_id=loose['id']
        self.assertEqual(self.call('/api/v1/images/'+capture_id)['folder_id'],folder)
        root=self.call('/api/v1/images?unfiled=true&limit=1');self.assertEqual(root['total'],1);self.assertEqual([i['id'] for i in root['images']],[loose_id])
        self.assertEqual(self.call('/api/v1/images?unfiled=true&limit=1&page=1')['images'],[])
        inside=self.call('/api/v1/images?folder='+folder);self.assertEqual(inside['total'],1);self.assertEqual(inside['images'][0]['id'],capture_id)
        self.assertEqual(self.call('/api/v1/images')['total'],2)
        self.call('/api/v1/images/'+capture_id,'PATCH',{'favorite':True})
        self.assertEqual(self.call('/api/v1/images?favorite=true')['images'][0]['id'],capture_id)
        self.assertEqual(self.call('/api/v1/images?unfiled=true&favorite=true')['total'],0)
        self.call('/api/v1/images/'+capture_id,'PATCH',{'clear_folder':True})
        self.assertEqual(self.call('/api/v1/images?unfiled=true')['total'],2)
        self.assertEqual(self.call('/api/v1/images?folder='+folder)['total'],0)
        self.call('/api/v1/images/'+capture_id,'DELETE')
        self.assertEqual(self.call('/api/v1/images?unfiled=true')['total'],1)
        self.assertEqual(self.call('/api/v1/images?trash=true')['images'][0]['id'],capture_id)
    def test_03_limits_format_duplicate_and_live_updates(self):
        p=self.profile(max_size=1024,options={'upload':{'format':'jpg','quality':65,'duplicates':'skip'}});r=self.upload(p['sxcu']);self.assertTrue(r['url'].endswith('.jpg'));self.assertEqual(self.upload(p['sxcu'])['id'],r['id']);self.upload(p['sxcu'],data=self.image()+b'0'*2048,status=413)
        folder=self.folder('Changed');self.call('/api/v1/profiles/'+p['id'],'PATCH',{'name':'Updated','folder_id':folder,'visibility':'private','tags':[],'date_routing':'none','options':{'upload':{'format':'webp'}}})
        image=self.upload(p['sxcu']);im=self.call('/api/v1/images/'+image['id']);self.assertEqual(im['folder_id'],folder);self.assertEqual(im['extension'],'webp');self.assertEqual(Client().request(image['url'])[0],404)
    def test_recording_conversion_routes_real_mp4_and_returns_ready_gif(self):
        clip=(pathlib.Path(__file__).resolve().parents[1]/'web/tests/fixtures/video-test.mp4').read_bytes()
        folder=self.folder('Recordings')
        self.call('/api/v1/folders/'+folder,'PATCH',{'name':'Recordings','defaults':{'format':'jpg','expires_hours':48}})
        p=self.profile(expires_hours=24,options={'video_gif':'fast','rules':[{'kind':'mime','pattern':'video/mp4','folder_id':folder}]})
        self.assertIn('FileUploader',p['sxcu']['DestinationType'])
        result=self.upload(p['sxcu'],'capture.mp4',clip)
        self.assertTrue(result['url'].endswith('.gif'),result)
        self.assertGreater(result['timings']['conversion_ms'],0)
        im=self.call('/api/v1/images/'+result['id'])
        self.assertEqual(im['folder_id'],folder)
        self.assertEqual(im['source'],'ShareX')
        self.assertEqual(im['original_filename'],'capture.mp4')
        self.assertIsNotNone(im['expires_at'])
        from datetime import datetime
        lifetime=(datetime.fromisoformat(im['expires_at'].replace('Z','+00:00'))-datetime.fromisoformat(im['created_at'].replace('Z','+00:00'))).total_seconds()
        self.assertAlmostEqual(lifetime,24*3600,delta=2)
        status,data,headers=Client().request(result['url'],raw=True)
        self.assertEqual(status,200)
        self.assertEqual(headers['Content-Type'],'image/gif')
        gif=Image.open(io.BytesIO(data))
        self.assertGreater(gif.n_frames,1)
        self.assertEqual(gif.size,(160,90))
        self.assertEqual(self.call('/api/v1/files')['files'],[])
        self.assertEqual(self.call('/api/v1/images?format=gif')['total'],1)

    def test_recording_private_disable_size_and_invalid_container(self):
        clip=(pathlib.Path(__file__).resolve().parents[1]/'web/tests/fixtures/video-test.mp4').read_bytes()
        p=self.profile(visibility='private',options={'video_gif':'balanced'})
        result=self.upload(p['sxcu'],'private.mp4',clip)
        self.assertEqual(Client().request(result['url'],raw=True)[0],404)
        self.assertEqual(self.client.request(result['url'],raw=True)[0],200)
        disabled=self.profile(options={'video_gif':'disabled'})
        self.upload(disabled['sxcu'],'disabled.mp4',clip,status=400)
        self.upload(p['sxcu'],'invalid.mp4',b'\0\0\0\x18ftypmp42not-a-video',status=400)
        small=self.profile(max_size=1024)
        self.upload(small['sxcu'],'large.mp4',clip,status=413)
        self.call('/api/v1/profiles/'+p['id'],'DELETE')
        self.upload(p['sxcu'],'revoked.mp4',clip,status=401)

if __name__=='__main__':unittest.main(verbosity=2)
