"""Protected capabilities: passwords, selected users, aliases, quotas and cached revocation."""
import io,secrets,unittest,urllib.parse,concurrent.futures
from PIL import Image
from integration import Client,initialize,BASE

class Sharing(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated test deployment.')
  cls.admin,_=initialize();cls.accounts=[]
  for name in ['Share owner','Share recipient']:
   creds={'name':name,'email':f'sharing-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};s,r,_=cls.admin.request('/api/v1/admin/users','POST',creds);assert s==200,r;client=Client();assert client.request('/api/v1/auth/login','POST',creds)[0]==200;cls.accounts.append((client,creds))
  cls.client,cls.creds=cls.accounts[0];cls.recipient,cls.recipient_creds=cls.accounts[1]
 @classmethod
 def tearDownClass(cls):
  for client,creds in cls.accounts:assert client.request('/api/v1/account','DELETE',{'confirmation':creds['email'],'password':creds['password']})[0]==200
 def call(self,path,method='GET',data=None,status=200):
  s,r,_=self.client.request(path,method,data);self.assertEqual(s,status,r);return r
 def image(self,visibility='private'):
  s,r,_=self.client.upload(visibility=visibility);self.assertEqual(s,200,r);return r
 def share(self,im,**rules):return self.call('/api/v1/shares','POST',{'image_id':im['id'],**rules})
 def path(self,link):
  p=urllib.parse.urlsplit(link);return p.path+('?' + p.query if p.query else '')
 def token(self,link):return urllib.parse.parse_qs(urllib.parse.urlsplit(link).query)['share'][0]
 def test_01_password_gate_cookies_etag_and_revocation(self):
  im=self.image();share=self.share(im,password='correct share password',alias='protected-'+secrets.token_hex(5));raw=self.token(share['url']);path=self.path(share['url']);anon=Client()
  self.assertEqual(anon.request(path)[0],401);challenge=anon.request('/api/v1/public/share?share='+raw)[1];self.assertTrue(challenge['password_required']);self.assertNotIn('title',challenge)
  self.assertEqual(anon.request('/api/v1/public/share/unlock','POST',{'share':raw,'password':'wrong'})[0],403)
  s,r,h=anon.request('/api/v1/public/share/unlock','POST',{'share':raw,'password':'correct share password'});self.assertEqual(s,200,r);self.assertIn('HttpOnly',h['Set-Cookie']);self.assertNotIn('Domain=',h['Set-Cookie'])
  s,b,h=anon.request(path+'&w=30',raw=True);self.assertEqual(s,200);etag=h['ETag'];self.assertEqual(anon.request(path+'&w=30',headers={'If-None-Match':etag},raw=True)[0],304)
  self.assertEqual(anon.request(self.path(share['short_url']),raw=True)[0],200)
  self.call('/api/v1/shares/'+share['id'],'DELETE')
  for url in [path+'&w=30',self.path(share['short_url'])]:self.assertIn(anon.request(url,headers={'If-None-Match':etag},raw=True)[0],[404,410])
 def test_02_selected_accounts_cannot_be_replaced_by_password_or_public_status(self):
  im=self.image();share=self.share(im,users=[self.recipient_creds['email']],password='selected account password');url=self.path(share['url']);raw=self.token(share['url'])
  anon=Client();self.assertEqual(anon.request('/api/v1/public/share/unlock','POST',{'share':raw,'password':'selected account password'})[0],200);self.assertEqual(anon.request(url)[0],401)
  self.assertEqual(self.admin.request(url)[0],403)
  self.assertEqual(self.recipient.request(url)[0],401);self.assertEqual(self.recipient.request('/api/v1/public/share/unlock','POST',{'share':raw,'password':'selected account password'})[0],200);self.assertEqual(self.recipient.request(url,raw=True)[0],200)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'visibility':'public'});self.assertEqual(Client().request('/i/'+im['id']+'.png',raw=True)[0],200);self.assertEqual(Client().request(url)[0],401)
 def test_03_limits_are_atomic_and_thumbnails_and_owner_previews_do_not_consume_them(self):
  im=self.image();share=self.share(im,max_views=3);url=self.path(share['url']);raw=self.token(share['url']);self.assertEqual(Client().request('/t/'+im['id']+'.webp?share='+raw,raw=True)[0],200)
  self.assertEqual(self.client.request(url,raw=True)[0],200)
  with concurrent.futures.ThreadPoolExecutor(max_workers=8)as pool:statuses=list(pool.map(lambda _:Client().request(url,raw=True)[0],range(8)))
  self.assertEqual(statuses.count(200),3,statuses);self.assertEqual(statuses.count(410),5,statuses);row=next(s for s in self.call('/api/v1/shares')if s['id']==share['id']);self.assertEqual(row['views'],3)
  share=self.share(im,max_downloads=1);url=self.path(share['url']);anon=Client();self.assertEqual(anon.request(url+'&download=true',raw=True)[0],200);self.assertEqual(anon.request(url+'&download=true',raw=True)[0],410);self.assertEqual(anon.request(url,raw=True)[0],200)
 def test_04_original_transform_description_and_metadata_permissions(self):
  im=self.image();self.call('/api/v1/images/'+im['id'],'PATCH',{'description':'Visible only when permitted'})
  share=self.share(im,allow_original=False,allow_transform=False);url=self.path(share['url']);anon=Client();s,b,h=anon.request(url,raw=True);self.assertEqual(s,200,b[:200]);self.assertEqual(h['Content-Type'],'image/webp');self.assertLessEqual(max(Image.open(io.BytesIO(b)).size),1280)
  self.assertEqual(anon.request(url+'&download=true')[0],403);self.assertEqual(anon.request(url+'&w=30')[0],403);self.assertEqual(anon.request('/t/'+im['id']+'.webp?share='+self.token(share['url']),raw=True)[0],200)
  info=anon.request('/api/v1/public/'+im['id']+'?share='+self.token(share['url']))[1];self.assertFalse(info['allow_download']);self.assertNotIn('description',info);self.assertNotIn('metadata',info)
  share=self.share(im,show_description=True,show_metadata=True);info=anon.request('/api/v1/public/'+im['id']+'?share='+self.token(share['url']))[1];self.assertEqual(info['description'],'Visible only when permitted');self.assertIn('metadata',info)
 def test_05_alias_bytes_validation_owner_isolation_and_version_rules(self):
  im=self.image();alias='alias-'+secrets.token_hex(5);share=self.share(im,alias=alias);anon=Client();s,b,h=anon.request('/s/'+alias,raw=True);self.assertEqual(s,200);self.assertTrue(b.startswith(b'\x89PNG'))
  self.call('/api/v1/shares','POST',{'image_id':im['id'],'alias':alias},status=400);self.call('/api/v1/shares','POST',{'image_id':im['id'],'alias':'../unsafe'},status=400)
  self.call('/api/v1/shares','POST',{'image_id':im['id'],'max_views':0},status=400)
  self.assertEqual(self.recipient.request('/api/v1/shares','POST',{'image_id':im['id']})[0],404)
  self.assertFalse(any(s['id']==share['id']for s in self.recipient.request('/api/v1/shares')[1]))
  s,qr,h=self.client.request('/api/v1/shares/'+share['id']+'/qr',raw=True);self.assertEqual(s,200,qr[:100]);self.assertEqual(h['Content-Type'],'image/svg+xml');self.assertIn(b'<svg',qr);self.assertNotIn(b'<script',qr);self.assertEqual(self.recipient.request('/api/v1/shares/'+share['id']+'/qr')[0],404)
  for row in self.call('/api/v1/shares'):
   for field in ['password_hash','token_hash','token_cipher']:self.assertNotIn(field,row)
  s,v,_=self.client.upload(endpoint='/api/v1/images/'+im['id']+'/versions');self.assertEqual(s,200,v)
  protected=self.share(im,password='version secret password');self.assertEqual(anon.request(self.path(protected['url'])+'&version='+v['id'])[0],401)
  self.call('/api/v1/images/'+im['id'],'DELETE');self.assertEqual(anon.request('/s/'+alias)[0],404)

if __name__=='__main__':unittest.main(verbosity=2)
