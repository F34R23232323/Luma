"""Real DNS verification, trusted-host isolation and ShareX domain routing.
Only the isolated stack includes the controlled UDP/TCP TXT resolver.
"""
import secrets, unittest, urllib.parse
from integration import Client,initialize,BASE,ORIGIN
class Domains(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated deployment.')
  cls.admin,_=initialize();cls.ids=[];cls.profiles=[];cls.images=[]
  cls.creds={'name':'Domain fixture','email':f'domain-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.member=Client();assert cls.member.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):
  for id in cls.ids:cls.admin.request('/api/v1/admin/domains/'+id,'DELETE')
  assert cls.member.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']})[0]==200
 def call(self,path,method='GET',data=None,status=200,headers=None,client=None):
  s,r,_=(client or self.admin).request(path,method,data,headers);self.assertEqual(s,status,r);return r
 def domain(self,kind='image',prefix='/img/',tcp=False):
  hostname=('tcp.'if tcp else'')+secrets.token_hex(6)+'.delivery.example.test';d=self.call('/api/v1/admin/domains','POST',{'hostname':hostname,'kind':kind,'path_prefix':prefix});self.ids.append(d['id']);return d
 def verify(self,d,tcp=False):
  self.call('http://localhost:18054/records','POST',{'name':d['record'],'values':[d['value']],'tcp':tcp});self.call('/api/v1/admin/domains/'+d['id']+'/verify','POST')
 def profile(self,d,kind='direct',visibility='unlisted',status=200):
  return self.call('/api/v1/profiles','POST',{'name':'Domain routing','visibility':visibility,'tags':[],'date_routing':'none','options':{'domain_id':d['id'],'url_kind':kind}},status=status,client=self.member)
 def upload(self,profile):
  s,r,_=self.member.upload(token=profile['sxcu']['Headers']['Authorization'].removeprefix('Bearer '));self.assertEqual(s,200,r);return r
 def test_01_unverified_host_and_management_permissions(self):
  d=self.domain();self.call('/api/v1/admin/domains',client=self.member,status=403);self.profile(d,status=400)
  for host in [d['hostname'],'unknown.example.com','localhost.evil.example','images.example.com:443']:
   self.call('/api/v1/health',headers={'Host':host},status=421)
  self.call('/api/v1/admin/domains/'+d['id']+'/verify','POST',status=400)
  self.call('http://localhost:18054/records','POST',{'name':d['record'],'values':['wrong-proof']});self.call('/api/v1/admin/domains/'+d['id']+'/verify','POST',status=400)
  for host in ['localhost','127.0.0.1','https://img.example.com','img.example.com:443','bad..example.com','img.local']:
   self.call('/api/v1/admin/domains','POST',{'hostname':host,'kind':'image','path_prefix':'/i/'},status=400)
 def test_02_txt_verification_routes_actual_sxcu_and_blocks_cookies(self):
  d=self.domain();self.verify(d);p=self.profile(d);im=self.upload(p);self.assertEqual(im['url'],f'https://{d["hostname"]}/img/{im["id"]}.png');self.assertTrue(im['viewer_url'].startswith(ORIGIN));self.assertIn(d['id'],[x['id']for x in self.call('/api/v1/domains',client=self.member)])
  path=urllib.parse.urlparse(im['url']).path;s,b,h=Client().request(path,headers={'Host':d['hostname']},raw=True);self.assertEqual(s,200);self.assertTrue(b.startswith(b'\x89PNG'));self.assertNotIn('Set-Cookie',h)
  self.call('/api/v1/auth/me',headers={'Host':d['hostname']},status=421);self.call('/api/v1/upload','POST',headers={'Host':d['hostname']},status=421);self.call('/i/'+im['id']+'.png',headers={'Host':d['hostname']},status=421)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'visibility':'private'},client=self.member);self.assertEqual(self.member.request(path,headers={'Host':d['hostname']},raw=True)[0],404)
  share=self.call('/api/v1/shares','POST',{'image_id':im['id'],'label':'Domain capability'},client=self.member);cap=urllib.parse.parse_qs(urllib.parse.urlparse(share['url']).query)['share'][0];self.assertEqual(Client().request(path+'?share='+cap,headers={'Host':d['hostname']},raw=True)[0],200)
  private=self.upload(self.profile(d,visibility='private'));self.assertTrue(private['url'].startswith(ORIGIN))
  self.call('/api/v1/admin/domains/'+d['id'],'DELETE');self.assertEqual(Client().request(path,headers={'Host':d['hostname'],'If-None-Match':h['ETag']},raw=True)[0],421);self.assertTrue(self.upload(p)['url'].startswith(ORIGIN))
 def test_03_tcp_short_links_and_health_failures(self):
  d=self.domain('short','/r/',True);self.verify(d,True);self.profile(d,status=400);p=self.profile(d,kind='short');im=self.upload(p);self.assertEqual(im['url'],f'https://{d["hostname"]}/r/{im["id"]}');self.assertEqual(Client().request('/r/'+im['id'],headers={'Host':d['hostname']},raw=True)[0],200)
  s,b,h=Client().request('/.well-known/luma-domain',headers={'Host':d['hostname']},raw=True);self.assertEqual(s,200);self.assertEqual(b.decode(),d['id']);self.assertEqual(h['Cache-Control'],'no-store')
  health=self.call('/api/v1/admin/domains/'+d['id']+'/health','POST');self.assertFalse(health['healthy']);self.assertTrue(health['error']);self.assertEqual(self.call('/api/v1/domain-host?host='+d['hostname'])['kind'],'delivery')
 def test_04_lost_dns_verification_revokes_existing_host_access(self):
  d=self.domain();self.verify(d);im=self.upload(self.profile(d));self.call('http://localhost:18054/records','POST',{'name':d['record'],'values':[]});self.call('/api/v1/admin/domains/'+d['id']+'/verify','POST',status=400);self.assertEqual(Client().request('/img/'+im['id']+'.png',headers={'Host':d['hostname']},raw=True)[0],421)
 def test_05_frontend_preserves_host_and_rejects_unverified_html(self):
  d=self.domain();self.verify(d);im=self.upload(self.profile(d));self.assertEqual(Client().request(ORIGIN+'/img/'+im['id']+'.png',headers={'Host':d['hostname']},raw=True)[0],200)
  for host in [d['hostname'],'evil.example.test']:
   self.assertEqual(Client().request(ORIGIN+'/',headers={'Host':host},raw=True)[0],421)
   self.assertEqual(Client().request(ORIGIN+'/api/v1/health',headers={'Host':host},raw=True)[0],421)
   self.assertEqual(Client().request(ORIGIN+'/api/v1/health',headers={'Host':host,'Connection':'Host'},raw=True)[0],421)
  self.assertEqual(self.member.request(ORIGIN+'/api/v1/auth/me',headers={'Host':d['hostname']},raw=True)[0],421)
if __name__=='__main__':unittest.main(verbosity=2)
