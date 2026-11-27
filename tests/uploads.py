"""Real upload-pipeline tests; requires the isolated luma-test deployment."""
import hashlib,io,json,os,secrets,unittest,zipfile
from PIL import Image
from integration import Client,initialize,BASE

class Uploads(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if BASE!='http://localhost:18080':raise RuntimeError('Run only against the isolated test API on port 18080.')
        cls.admin,_=initialize()
    def setUp(self):
        self.creds={'name':'Upload tests','email':f'uploads-{secrets.token_hex(5)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
        status,result,_=self.admin.request('/api/v1/admin/users','POST',self.creds);self.assertEqual(status,200,result)
        self.user_id=result['id'];self.client=Client();self.assertEqual(self.client.request('/api/v1/auth/login','POST',self.creds)[0],200)
    def tearDown(self):
        self.call('/api/v1/account','DELETE',{'password':self.creds['password'],'confirmation':self.creds['email']})
    def call(self,path,method='GET',data=None,status=200,headers=None):
        s,r,h=self.client.request(path,method,data,headers);self.assertEqual(s,status,r);return r
    def image(self,noise=False):
        buf=io.BytesIO();Image.frombytes('RGB',(900,700),os.urandom(900*700*3)).save(buf,'PNG') if noise else Image.new('RGBA',(96,64),(140,80,190,120)).save(buf,'PNG');return buf.getvalue()
    def start(self,data,options=None):return self.call('/api/v1/uploads','POST',{'filename':'sample.png','size':len(data),'options':options,'fingerprint':hashlib.sha256(data).hexdigest()})['id']
    def append(self,id,data,offset,status=200):return self.call('/api/v1/uploads/'+id,'PATCH',data,status,{'Content-Type':'application/octet-stream','Upload-Offset':str(offset)})
    def finish(self,data,options=None):
        id=self.start(data,options)
        for offset in range(0,len(data),1024*1024):self.append(id,data[offset:offset+1024*1024],offset)
        return self.call('/api/v1/uploads/'+id+'/complete','POST'),id
    def test_01_resume_offsets_ownership_and_idempotent_completion(self):
        data=self.image(True);id=self.start(data,{'relative_path':'Imports/2026','tags':['resumed'],'filename_pattern':'{name}-{date}','format':'jpg','quality':75})
        self.append(id,data[:50000],0)
        self.append(id,data[:200],0,409)
        self.call('/api/v1/uploads/'+id+'/complete','POST',status=400)
        self.assertEqual(self.admin.request('/api/v1/uploads/'+id)[0],404)
        self.assertEqual(self.call('/api/v1/uploads/'+id)['offset'],50000)
        s,_,_=self.client.request('/api/v1/uploads/'+id,'PATCH',b'x',{'Upload-Offset':'50000','Content-Type':'application/octet-stream','Origin':'https://attacker.test'});self.assertEqual(s,403)
        for offset in range(50000,len(data),1024*1024):self.append(id,data[offset:offset+1024*1024],offset)
        result=self.call('/api/v1/uploads/'+id+'/complete','POST');again=self.call('/api/v1/uploads/'+id+'/complete','POST');self.assertEqual(result,again)
        metadata=self.call('/api/v1/images/'+result['id']);self.assertEqual(metadata['tags'],['resumed']);self.assertEqual(metadata['extension'],'jpg');self.assertTrue(metadata['filename'].startswith('sample-'))
        folders=self.call('/api/v1/folders');self.assertEqual(next(f['name'] for f in folders if f['id']==metadata['folder_id']),'2026')
        status,body,headers=self.client.request('/i/'+result['id']+'.jpg',raw=True);self.assertEqual(status,200);self.assertEqual(headers['Content-Type'],'image/jpeg');self.assertEqual(Image.open(io.BytesIO(body)).size,(900,700))
    def test_02_cancel_size_limits_and_reservations(self):
        data=self.image();id=self.start(data);self.call('/api/v1/uploads/'+id,'DELETE');self.append(id,data,0,404)
        self.call('/api/v1/uploads','POST',{'filename':'large.png','size':21*1024*1024},413)
        self.call('/api/v1/uploads','POST',{'filename':'empty.png','size':0},413)
        ids=[]
        try:
            for _ in range(10):ids.append(self.start(data))
            self.call('/api/v1/uploads','POST',{'filename':'overflow.png','size':len(data)},429)
        finally:
            for id in ids:self.call('/api/v1/uploads/'+id,'DELETE')
    def test_03_defaults_conversion_and_duplicate_modes(self):
        self.call('/api/v1/uploads/defaults','PUT',{'format':'webp','visibility':'unlisted','tags':['defaults'],'duplicates':'keep'})
        data=self.image();first,_=self.finish(data);im=self.call('/api/v1/images/'+first['id']);self.assertEqual(im['tags'],['defaults']);self.assertEqual(im['extension'],'webp')
        self.call('/api/v1/uploads/defaults','PUT',{'format':'webp','visibility':'private','tags':['changed'],'duplicates':'skip'})
        second,_=self.finish(data);self.assertEqual(first['id'],second['id']);self.assertTrue(second['duplicate']);self.assertEqual(self.call('/api/v1/images/'+first['id'])['visibility'],'unlisted')
        self.call('/api/v1/uploads/defaults','PUT',{'format':'webp','duplicates':'reject'})
        id=self.start(data);self.append(id,data,0);self.call('/api/v1/uploads/'+id+'/complete','POST',status=409);self.call('/api/v1/uploads/'+id,'DELETE')
        self.call('/api/v1/uploads/defaults','PUT',{})
    def test_04_url_import_blocks_private_and_invalid_destinations(self):
        for url in ['http://127.0.0.1/image.png','http://2130706433/image.png','http://[::1]/image.png','http://[::ffff:127.0.0.1]/image.png','http://169.254.169.254/latest/meta-data','file:///etc/passwd','https://example.com:8080/a','https://u:p@example.com/a']:
            self.call('/api/v1/uploads/remote','POST',{'url':url},400)
    def test_05_archive_structure_bounds_and_real_imports(self):
        def archive(entries):
            out=io.BytesIO()
            with zipfile.ZipFile(out,'w',compression=zipfile.ZIP_DEFLATED) as z:
                for name,data in entries:z.writestr(name,data)
            return out.getvalue()
        for entries in [[('../escape.png',self.image())],[('bomb.png',b'0'*1000000)]]:
            s,r,_=self.client.upload(name='unsafe.zip',data=archive(entries),endpoint='/api/v1/uploads/archive');self.assertEqual(s,400,r)
        data=archive([('Imported/one.png',self.image()),('Imported/Nested/two.png',self.image())])
        s,r,_=self.client.upload(name='photos.zip',data=data,endpoint='/api/v1/uploads/archive');self.assertEqual(s,200,r);self.assertEqual(len(r['results']),2);self.assertTrue(all(v['success'] for v in r['results']))
        self.assertNotEqual(self.call('/api/v1/images/'+r['results'][0]['image']['id'])['folder_id'],self.call('/api/v1/images/'+r['results'][1]['image']['id'])['folder_id'])
    def test_06_archive_rejects_non_images(self):
        out=io.BytesIO()
        with zipfile.ZipFile(out,'w') as z:z.writestr('notes.txt','Not an image')
        s,r,_=self.client.upload(name='notes.zip',data=out.getvalue(),endpoint='/api/v1/uploads/archive');self.assertEqual(s,400,r)
    def test_07_fingerprint_rejects_mixed_or_changed_file(self):
        data=self.image();id=self.call('/api/v1/uploads','POST',{'filename':'wrong.png','size':len(data),'fingerprint':'0'*64})['id']
        self.append(id,data,0);self.call('/api/v1/uploads/'+id+'/complete','POST',status=409);self.call('/api/v1/uploads/'+id,'DELETE')
    def test_08_trusted_device_management(self):
        session=next(s for s in self.call('/api/v1/auth/sessions') if s['current'])
        self.call('/api/v1/auth/sessions/'+session['id'],'PATCH',{'label':'My laptop','trusted':True,'password':self.creds['password']})
        updated=next(s for s in self.call('/api/v1/auth/sessions') if s['current']);self.assertEqual(updated['label'],'My laptop');self.assertTrue(updated['trusted']);self.assertIn('last_used_at',updated)
        self.assertEqual(self.admin.request('/api/v1/auth/sessions/'+session['id'],'PATCH',{'label':'Wrong owner','trusted':True,'password':'not-the-password'})[0],403)

    def test_09_upload_only_role_can_use_profile_scoped_tokens(self):
        role='upload-scope-'+secrets.token_hex(5)
        self.assertEqual(self.admin.request('/api/v1/admin/roles','POST',{'name':role,'permissions':['upload']})[0],200)
        try:
            self.assertEqual(self.admin.request('/api/v1/admin/users/'+self.user_id,'PATCH',{'role':role})[0],200)
            self.call('/api/v1/auth/login','POST',self.creds)
            token=self.call('/api/v1/account/tokens','POST',{'name':'Profiles only','scopes':['profiles:read'],'expires_days':1,'rate_limit':60,'password':self.creds['password']})['token']
            self.assertEqual(Client().request('/api/v1/profiles',headers={'Authorization':'Bearer '+token})[0],200)
            self.assertEqual(Client().request('/api/v1/images',headers={'Authorization':'Bearer '+token})[0],403)
        finally:
            self.admin.request('/api/v1/admin/users/'+self.user_id,'PATCH',{'role':'user'});self.call('/api/v1/auth/login','POST',self.creds);self.admin.request('/api/v1/admin/roles/'+role,'DELETE')
    def test_10_routed_folder_defaults_apply_at_the_final_destination(self):
        root=self.call('/api/v1/folders','POST',{'name':'Root','defaults':{'tags':['parent'],'format':'jpg'}})['id']
        child=self.call('/api/v1/folders','POST',{'name':'Child','parent_id':root,'defaults':{'tags':['child'],'format':'webp'}})['id']
        result,_=self.finish(self.image(),{'folder':root,'relative_path':'Child'});image=self.call('/api/v1/images/'+result['id']);self.assertEqual(image['folder_id'],child);self.assertEqual(image['tags'],['child']);self.assertEqual(image['extension'],'webp')


    def test_11_sharex_expiry_isolated_from_web_existing_duplicates_and_other_profiles(self):
        from datetime import datetime, timezone
        import subprocess, time
        from integration import ROOT
        folder = self.call('/api/v1/folders', 'POST', {
            'name': 'Mixed uploads', 'defaults': {'expires_hours': None, 'duplicates': 'skip'}
        })['id']
        data = self.image()
        original, _ = self.finish(data, {'folder': folder})
        payload = {'name': 'Expiring screenshots', 'folder_id': folder, 'visibility': 'unlisted',
                   'tags': [], 'date_routing': 'none', 'expires_hours': 168,
                   'options': {'upload': {'duplicates': 'skip'}}}
        profile = self.call('/api/v1/profiles', 'POST', payload)
        status, capture, _ = Client().upload(data=data, token=profile['token'])
        self.assertEqual(status, 200, capture)
        self.assertNotEqual(capture['id'], original['id'])
        screenshot = self.call('/api/v1/images/' + capture['id'])
        self.assertEqual(screenshot['source'], 'ShareX')
        remaining = (datetime.fromisoformat(screenshot['expires_at'].replace('Z', '+00:00')) - datetime.now(timezone.utc)).total_seconds()
        self.assertTrue(167 * 3600 < remaining <= 168 * 3600)
        self.assertIsNone(self.call('/api/v1/images/' + original['id'])['expires_at'])
        # Saving/clearing the profile is future-only; it must not change the old capture.
        self.call('/api/v1/profiles/' + profile['id'], 'PATCH', {**payload, 'expires_hours': None})
        self.assertEqual(self.call('/api/v1/images/' + capture['id'])['expires_at'], screenshot['expires_at'])
        other = self.call('/api/v1/profiles', 'POST', {**payload, 'name': 'Keep captures', 'expires_hours': None,
            'options': {'upload': {'duplicates': 'keep', 'use_folder_defaults': False}}})
        status, kept, _ = Client().upload(data=data, token=other['token'])
        self.assertEqual(status, 200, kept)
        self.assertIsNone(self.call('/api/v1/images/' + kept['id'])['expires_at'])
        web, _ = self.finish(data, {'folder': folder, 'use_folder_defaults': False})
        self.assertIsNone(self.call('/api/v1/images/' + web['id'])['expires_at'])
        self.assertEqual(self.call('/api/v1/images/' + web['id'])['source'], 'Web')
        # Age exactly this test-owned image; the worker must move only it to trash.
        image_id = capture['id']
        self.assertTrue(image_id.isalnum())
        def sql(query):
            return subprocess.run(['docker', 'compose', '-p', 'luma-test', '-f', 'compose.yaml', '-f', 'compose.test.yaml',
                'exec', '-T', 'postgres', 'psql', '-U', 'luma', '-d', 'luma', '-At', '-c', query],
                cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
        sql(f"UPDATE images SET expires_at=now()-interval '1 hour' WHERE id='{image_id}' AND owner_id='{self.user_id}'")
        self.assertEqual(self.client.request('/i/' + image_id + '.png', raw=True)[0], 404)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if self.call('/api/v1/images/' + image_id)['deleted_at'] is not None: break
            time.sleep(.5)
        self.assertIsNotNone(self.call('/api/v1/images/' + image_id)['deleted_at'])
        for survivor in [original, kept, web]:
            self.assertIsNone(self.call('/api/v1/images/' + survivor['id'])['deleted_at'])
        # Advance only the expired test image past every allowed cleanup grace period.
        sql(f"UPDATE images SET expires_at=now()-interval '366 days' WHERE id='{image_id}' AND owner_id='{self.user_id}'")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if sql(f"SELECT count(*) FROM images WHERE id='{image_id}'") == '0': break
            time.sleep(.5)
        self.assertEqual(sql(f"SELECT count(*) FROM images WHERE id='{image_id}'"), '0', 'Worker did not purge the expired test image')
        for survivor in [original, kept, web]:
            self.assertIsNone(self.call('/api/v1/images/' + survivor['id'])['expires_at'])
            self.assertEqual(self.client.request('/i/' + survivor['id'] + '.png', raw=True)[0], 200)

if __name__=='__main__':unittest.main(verbosity=2)
