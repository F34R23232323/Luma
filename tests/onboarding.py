"""Fresh installation, atomic setup, permanent closure and unattended bootstrap.

Only creates/removes luma-setup-* test projects. No main/test deployment changes.
"""
import concurrent.futures, json, os, pathlib, secrets, subprocess, sys, time, unittest
os.environ['TEST_API_URL']='http://localhost:18083'
os.environ['TEST_ORIGIN']='http://localhost:13004'
from integration import Client, ROOT

def environment(browser=False):
 return {**os.environ,'COMPOSE_FILE':'compose.yaml:compose.setup-test.yaml','COMPOSE_PROJECT_NAME':'luma-setup-browser' if browser else 'luma-setup-test','SETUP_API_PORT':'18084' if browser else '18083','SETUP_WEB_PORT':'13005' if browser else '13004'}
def compose(env,*args,**kwargs):
 assert env['COMPOSE_PROJECT_NAME'] in ('luma-setup-test','luma-setup-browser')
 return subprocess.run(['docker','compose',*args],env=env,cwd=ROOT,check=kwargs.pop('check',True),capture_output=True,text=True,**kwargs)
def wait(env):
 import urllib.request
 for _ in range(90):
  try:
   with urllib.request.urlopen('http://localhost:'+env['SETUP_API_PORT']+'/api/v1/health',timeout=2) as r:
    if r.status==200:return
  except Exception:pass
  time.sleep(1)
 raise RuntimeError('Setup test API did not become healthy.')
def start(env):
 compose(env,'up','-d','--no-build','postgres','redis','api','web');wait(env)
def stop(env):compose(env,'down','--volumes','--remove-orphans')
def key(env):return compose(env,'exec','-T','api','cat','/data/setup-key').stdout.strip()
def credentials():return {'name':'Setup fixture','email':'setup-'+secrets.token_hex(5)+'@example.test','password':secrets.token_urlsafe(30)}
def private_json(path,value):
 path.parent.mkdir(exist_ok=True,mode=0o700)
 fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_TRUNC,0o600)
 with os.fdopen(fd,'w') as f:json.dump(value,f)

class Setup(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.env=environment();cls.addClassCleanup(stop,cls.env);start(cls.env)
  cls.key=key(cls.env);cls.creds=credentials();cls.client=Client()
 def call(self,path,method='GET',data=None,status=200,client=None,headers=None):
  s,r,h=(client or self.client).request(path,method,data,headers);self.assertEqual(s,status,r);return r
 def test_01_checks_require_key_and_origin(self):
  self.call('/api/v1/auth/setup/check','POST',{'setup_token':'wrong'},403)
  self.call('/api/v1/auth/setup/check','POST',{'setup_token':self.key},403,headers={'Origin':'https://wrong.example'})
  checks=self.call('/api/v1/auth/setup/check','POST',{'setup_token':self.key})
  self.assertTrue(checks['checks']['ready']);self.assertEqual(checks['public_url'],'http://localhost:13004');self.assertNotIn('password',json.dumps(checks))
  self.assertFalse(self.call('/api/v1/auth/status')['initialized'])
 def test_02_invalid_options_leave_install_uninitialized(self):
  for choices in [{'public_url':'https://wrong.example'},{'storage_provider':'s3'},{'max_upload_bytes':999999999},{'registration':'public','email_verification':True},{'default_uploads':{'folder':'00000000-0000-0000-0000-000000000000'}},{'folder_name':'../escape'}]:
   self.call('/api/v1/auth/setup','POST',{**self.creds,'setup_token':self.key,'choices':choices},400)
   self.assertFalse(self.call('/api/v1/auth/status')['initialized'])
 def test_03_atomic_setup_and_real_sharex_upload(self):
  brand=self.call('/api/v1/branding');brand.update({'name':'Fresh workspace','accent':'#89b4aa','default_theme':'ocean'})
  choices={'branding':brand,'public_url':'http://localhost:13004','storage_provider':'local','max_upload_bytes':1048576,'registration':'disabled','email_verification':False,'default_uploads':{'visibility':'unlisted','format':'jpg','quality':75},'folder_name':'First screenshots','sharex':True,'sharex_visibility':'unlisted'}
  payload={**self.creds,'setup_token':self.key,'choices':choices}
  def attempt():return Client().request('/api/v1/auth/setup','POST',payload)
  with concurrent.futures.ThreadPoolExecutor(2) as pool:results=list(pool.map(lambda _:attempt(),range(2)))
  self.assertEqual(sorted(r[0]for r in results),[200,409]);sxcu=next(r[1]['sxcu']for r in results if r[0]==200)
  self.call('/api/v1/auth/login','POST',self.creds)
  self.assertEqual(self.call('/api/v1/branding')['name'],'Fresh workspace')
  defaults=self.call('/api/v1/uploads/defaults');self.assertEqual(defaults['format'],'jpg');self.assertIsNotNone(defaults['folder'])
  s,uploaded,_=Client().upload(token=sxcu['Headers']['Authorization'][7:],endpoint=sxcu['RequestURL']);self.assertEqual(s,200,uploaded)
  detail=self.call('/api/v1/images/'+uploaded['id']);self.assertEqual(detail['folder_id'],defaults['folder']);self.assertEqual(detail['visibility'],'unlisted');self.assertEqual(detail['extension'],'jpg')
  member={**credentials(),'role':'user'};self.call('/api/v1/admin/users','POST',member);other=Client();self.call('/api/v1/auth/login','POST',member,client=other)
  inherited=self.call('/api/v1/uploads/defaults',client=other);self.assertEqual(inherited['format'],'jpg');self.assertEqual(inherited['visibility'],'unlisted');self.assertIsNone(inherited['folder'])
  self.call('/api/v1/auth/setup/check','POST',{'setup_token':self.key},409)
 def test_04_setup_does_not_reopen_after_operator_deletes_users(self):
  compose(self.env,'exec','-T','postgres','psql','-U','luma','-d','luma','-c','DELETE FROM users')
  self.assertTrue(self.call('/api/v1/auth/status')['initialized'])
  self.call('/api/v1/auth/setup','POST',{**self.creds,'setup_token':self.key},409)
 def test_05_unattended_bootstrap_is_idempotent_and_receipt_private(self):
  stop(self.env)
  override=ROOT/'.data/setup-bootstrap.yaml';secret=secrets.token_urlsafe(30);creds=credentials();creds['password']=secret
  # JSON is valid YAML. This test-only file is private and removed in finally.
  config={'folder_name':'Automated','sharex':True,'sharex_visibility':'private','default_uploads':{'visibility':'private'}}
  private_json(override,{'services':{'api':{'environment':{'BOOTSTRAP_ADMIN_EMAIL':creds['email'],'BOOTSTRAP_ADMIN_NAME':creds['name'],'BOOTSTRAP_PASSWORD_FILE':'/data/bootstrap-password','BOOTSTRAP_CONFIG_FILE':'/data/bootstrap.json'}}}})
  try:
   compose(self.env,'up','-d','postgres','redis')
   compose(self.env,'run','--rm','--no-deps','-T','--entrypoint','sh','api','-ec','umask 077; cat > /data/bootstrap-password',input=secret)
   compose(self.env,'run','--rm','--no-deps','-T','--entrypoint','sh','api','-ec','umask 077; cat > /data/bootstrap.json',input=json.dumps(config))
   env={**self.env,'COMPOSE_FILE':self.env['COMPOSE_FILE']+':.data/setup-bootstrap.yaml'}
   start(env);client=Client();self.call('/api/v1/auth/login','POST',creds,client=client)
   receipt=compose(env,'exec','-T','api','cat','/data/bootstrap-sharex.sxcu').stdout
   self.assertEqual(compose(env,'exec','-T','api','stat','-c','%a','/data/bootstrap-sharex.sxcu').stdout.strip(),'600')
   sxcu=json.loads(receipt);s,uploaded,_=Client().upload(token=sxcu['Headers']['Authorization'][7:],endpoint=sxcu['RequestURL']);self.assertEqual(s,200,uploaded)
   compose(env,'restart','api');wait(env)
   self.assertEqual(compose(env,'exec','-T','api','cat','/data/bootstrap-sharex.sxcu').stdout,receipt)
   self.assertEqual(len(self.call('/api/v1/profiles',client=client)),1)
  finally:override.unlink(missing_ok=True)

if __name__=='__main__':
 if '--prepare-browser' in sys.argv:
  env=environment(True);stop(env);start(env)
  private_json(ROOT/'.data/setup-browser.json',{'setup_token':key(env),**credentials()})
 elif '--cleanup-browser' in sys.argv:stop(environment(True));(ROOT/'.data/setup-browser.json').unlink(missing_ok=True)
 else:unittest.main(verbosity=2)
